//! Запись с микрофона. Поток открыт только на время записи и живёт в своей нити.

use std::cell::Cell;
use std::fmt;
use std::sync::atomic::{AtomicBool, AtomicU32, Ordering};
use std::sync::mpsc::{self, Sender};
use std::sync::{Arc, Mutex, PoisonError};
use std::thread::{self, JoinHandle};

use cpal::traits::{DeviceTrait, HostTrait, StreamTrait};
use cpal::{FromSample, SampleFormat, SizedSample};

use crate::asr::{SAMPLE_RATE, wav};
use crate::lang::tr;

/// Предел длины одной записи.
pub const MAX_SECONDS: u64 = 300;
/// Тише этого в самом громком отрезке — тишина (около -54 дБ).
const SILENCE_RMS: f32 = 0.002;

/// Нижняя граница шкалы, дБ относительно полной шкалы: тихая речь комнатного микрофона
/// лежит около -50...-40 дБ.
pub const LEVEL_FLOOR_DB: f32 = -70.0;
/// Верхняя граница шкалы, дБ.
pub const LEVEL_CEIL_DB: f32 = -10.0;
/// Доля пути к новому значению за один шаг шкалы: рост быстрый, спад медленный.
const LEVEL_ATTACK: f32 = 0.7;
const LEVEL_RELEASE: f32 = 0.18;

/// Громкость для индикатора, 0..1, по среднеквадратичному значению отсчётов.
pub fn level_of(rms: f32) -> f32 {
    let db = 20.0 * rms.max(1e-6).log10();
    ((db - LEVEL_FLOOR_DB) / (LEVEL_CEIL_DB - LEVEL_FLOOR_DB)).clamp(0.0, 1.0)
}

/// Один шаг сглаживания шкалы: быстрая атака, медленный спад.
pub fn smooth_level(previous: f32, target: f32) -> f32 {
    let rate = if target > previous {
        LEVEL_ATTACK
    } else {
        LEVEL_RELEASE
    };
    previous + (target - previous) * rate
}

/// Сообщение об ошибке, готовое для показа пользователю.
#[derive(Debug, Clone)]
pub struct Error(String);

pub type Result<T> = std::result::Result<T, Error>;

impl fmt::Display for Error {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.write_str(&self.0)
    }
}

impl std::error::Error for Error {}

fn describe(error: impl fmt::Display) -> Error {
    let text = error.to_string();
    // E_ACCESSDENIED: доступ запрещён в параметрах конфиденциальности
    if text.contains("0x80070005") || text.contains("-2147024891") {
        Error(
            tr(
                "Доступ к микрофону запрещён в параметрах Windows",
                "Microphone access is denied in Windows settings",
            )
            .into(),
        )
    } else {
        Error(format!(
            "{}: {text}",
            tr("Микрофон не открывается", "Cannot open the microphone")
        ))
    }
}

/// Имена подключённых микрофонов.
pub fn list_devices() -> Vec<String> {
    cpal::default_host()
        .input_devices()
        .map(|devices| devices.filter_map(|d| d.name().ok()).collect())
        .unwrap_or_default()
}

#[derive(Default)]
struct Shared {
    samples: Mutex<Vec<f32>>,
    /// Самый громкий отрезок с прошлого чтения (биты `f32`: у неотрицательных порядок тот же).
    level: AtomicU32,
    /// Поток микрофона сообщил об ошибке (устройство отключили).
    failed: AtomicBool,
}

pub struct Recorder {
    shared: Arc<Shared>,
    stop: Sender<()>,
    thread: JoinHandle<()>,
    rate: u32,
    fell_back: bool,
    /// Сглаженная шкала: помнит прошлое значение между опросами.
    shown: Cell<f32>,
}

fn rms(samples: &[f32]) -> f32 {
    if samples.is_empty() {
        return 0.0;
    }
    (samples.iter().map(|s| s * s).sum::<f32>() / samples.len() as f32).sqrt()
}

/// Есть ли в записи 16 кГц хоть что-то кроме тишины.
pub fn has_sound(samples_16k: &[f32]) -> bool {
    samples_16k
        .chunks(SAMPLE_RATE as usize / 20)
        .any(|window| rms(window) >= SILENCE_RMS)
}

fn build<T>(
    device: &cpal::Device,
    config: &cpal::StreamConfig,
    shared: Arc<Shared>,
) -> Result<cpal::Stream>
where
    T: SizedSample,
    f32: FromSample<T>,
{
    let channels = usize::from(config.channels.max(1));
    let limit = config.sample_rate.0 as usize * MAX_SECONDS as usize;
    let on_error = shared.clone();
    device
        .build_input_stream(
            config,
            move |data: &[T], _: &cpal::InputCallbackInfo| {
                let mono: Vec<f32> = data
                    .chunks_exact(channels)
                    .map(|frame| {
                        frame
                            .iter()
                            .map(|&s| <f32 as FromSample<T>>::from_sample_(s))
                            .sum::<f32>()
                            / channels as f32
                    })
                    .collect();
                shared
                    .level
                    .fetch_max(rms(&mono).to_bits(), Ordering::Relaxed);
                let mut samples = shared
                    .samples
                    .lock()
                    .unwrap_or_else(PoisonError::into_inner);
                let room = limit.saturating_sub(samples.len()).min(mono.len());
                samples.extend_from_slice(&mono[..room]);
            },
            // отключили во время записи: приложение увидит флаг и закончит запись
            move |_| on_error.failed.store(true, Ordering::Relaxed),
            None,
        )
        .map_err(describe)
}

/// Открывает поток; вызывается в нити записи, поток её не покидает.
fn open(name: Option<&str>, shared: Arc<Shared>) -> Result<(cpal::Stream, u32, bool)> {
    let host = cpal::default_host();
    let chosen = name.and_then(|name| {
        host.input_devices()
            .ok()?
            .find(|d| d.name().is_ok_and(|n| n == name))
    });
    let fell_back = name.is_some() && chosen.is_none();
    let device = chosen
        .or_else(|| host.default_input_device())
        .ok_or_else(|| Error(tr("Микрофон не найден", "Microphone not found").into()))?;
    let supported = device.default_input_config().map_err(describe)?;
    let config = supported.config();
    let stream = match supported.sample_format() {
        SampleFormat::F32 => build::<f32>(&device, &config, shared),
        SampleFormat::I16 => build::<i16>(&device, &config, shared),
        SampleFormat::U16 => build::<u16>(&device, &config, shared),
        SampleFormat::I32 => build::<i32>(&device, &config, shared),
        other => Err(Error(format!(
            "{}: {other}",
            tr(
                "Формат микрофона не поддерживается",
                "Unsupported microphone format"
            )
        ))),
    }?;
    stream.play().map_err(describe)?;
    Ok((stream, config.sample_rate.0, fell_back))
}

impl Recorder {
    /// `None` — системный микрофон. Выбранный, но отключённый заменяется системным.
    pub fn start(device: Option<&str>) -> Result<Recorder> {
        let shared = Arc::new(Shared::default());
        let (stop, stopped) = mpsc::channel::<()>();
        let (ready, opened) = mpsc::channel();
        let name = device.map(str::to_owned);
        let for_thread = shared.clone();
        let thread = thread::spawn(move || match open(name.as_deref(), for_thread) {
            Ok((stream, rate, fell_back)) => {
                let _ = ready.send(Ok((rate, fell_back)));
                // конец канала — и команда остановиться, и отмена
                let _ = stopped.recv();
                drop(stream);
            }
            Err(error) => {
                let _ = ready.send(Err(error));
            }
        });
        let (rate, fell_back) = opened.recv().map_err(|_| {
            Error(tr("Микрофон не открывается", "Cannot open the microphone").into())
        })??;
        Ok(Recorder {
            shared,
            stop,
            thread,
            rate,
            fell_back,
            shown: Cell::new(0.0),
        })
    }

    pub fn fell_back(&self) -> bool {
        self.fell_back
    }

    /// Громкость для индикатора, 0..1; вызывается через равные промежутки.
    pub fn level(&self) -> f32 {
        let rms = f32::from_bits(self.shared.level.swap(0, Ordering::Relaxed));
        let level = smooth_level(self.shown.get(), level_of(rms));
        self.shown.set(level);
        level
    }

    /// Поток микрофона оборвался (устройство отключили): запись больше не пополняется.
    pub fn failed(&self) -> bool {
        self.shared.failed.load(Ordering::Relaxed)
    }

    /// Останавливает запись и отдаёт звук: 16 кГц моно.
    pub fn finish(self) -> Vec<f32> {
        drop(self.stop);
        let _ = self.thread.join();
        let samples = std::mem::take(
            &mut *self
                .shared
                .samples
                .lock()
                .unwrap_or_else(PoisonError::into_inner),
        );
        wav::resample_to_16k(&samples, self.rate).unwrap_or_default()
    }
}
