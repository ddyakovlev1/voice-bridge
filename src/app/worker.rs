//! Нить распознавания: владеет моделью, выгружает её в простое и печатает тексты по порядку.

use std::path::PathBuf;
use std::sync::Arc;
use std::sync::atomic::{AtomicBool, AtomicUsize, Ordering};
use std::sync::mpsc::{Receiver, RecvTimeoutError};
use std::thread;
use std::time::{Duration, Instant};

use crate::asr::{self, Engine};
use crate::cleanup;
use crate::config::{Input, MemoryMode};
use crate::inject::{self, InjectError};
use crate::lang::tr;

use super::policy::{self, Wait};

const IDLE_UNLOAD: Duration = Duration::from_secs(600);

pub(super) enum Job {
    /// Загрузить модель, если выгружена: пока пользователь говорит.
    Load,
    Transcribe {
        samples: Vec<f32>,
        hotkey: Vec<Input>,
        /// Сколько записей было начато к концу этой: больше — пользователь уже говорит дальше.
        recordings: usize,
    },
    SetMemoryMode(MemoryMode),
}

pub(super) enum Report {
    /// Модель загрузилась.
    Loaded,
    LoadFailed(String),
    /// Одна запись обработана; текст сообщения, если есть что сказать.
    Done(Option<String>),
}

pub(super) struct Worker {
    pub home: PathBuf,
    pub mode: MemoryMode,
    pub ready: Arc<AtomicBool>,
    /// Сколько записей начато с запуска.
    pub recordings: Arc<AtomicUsize>,
    /// Идёт ли запись прямо сейчас.
    pub recording_now: Arc<AtomicBool>,
}

impl Worker {
    fn load(&self, engine: &mut Option<Engine>, report: &impl Fn(Report)) -> asr::Result<()> {
        if engine.is_none() {
            asr::init_runtime(&self.home.join("onnxruntime.dll"))?;
            *engine = Some(Engine::load(&self.home.join("model"))?);
            self.ready.store(true, Ordering::Relaxed);
            report(Report::Loaded);
        }
        Ok(())
    }

    pub fn run(mut self, jobs: Receiver<Job>, report: impl Fn(Report)) {
        let mut engine: Option<Engine> = None;
        loop {
            // без выгрузки и без модели ждём задание без таймера
            let job = if self.mode == MemoryMode::UnloadIdle && engine.is_some() {
                match jobs.recv_timeout(IDLE_UNLOAD) {
                    Ok(job) => job,
                    Err(RecvTimeoutError::Timeout) => {
                        engine = None;
                        self.ready.store(false, Ordering::Relaxed);
                        continue;
                    }
                    Err(RecvTimeoutError::Disconnected) => return,
                }
            } else {
                match jobs.recv() {
                    Ok(job) => job,
                    Err(_) => return,
                }
            };
            match job {
                Job::Load => {
                    if let Err(error) = self.load(&mut engine, &report) {
                        report(Report::LoadFailed(error.to_string()));
                    }
                }
                Job::SetMemoryMode(mode) => {
                    self.mode = mode;
                    if mode == MemoryMode::KeepLoaded
                        && let Err(error) = self.load(&mut engine, &report)
                    {
                        report(Report::LoadFailed(error.to_string()));
                    }
                }
                Job::Transcribe {
                    samples,
                    hotkey,
                    recordings,
                } => {
                    // паника в распознавании не должна убивать нить: «Распознаю…» повисло бы
                    let outcome = policy::catch_panic(|| match self.load(&mut engine, &report) {
                        Err(error) => Some(error.to_string()),
                        Ok(()) => engine.as_mut().and_then(|engine| {
                            deliver(
                                engine,
                                &samples,
                                &hotkey,
                                (&self.recordings, &self.recording_now),
                                recordings,
                            )
                        }),
                    });
                    let message = outcome.unwrap_or_else(|_| {
                        // состояние модели после паники неизвестно: загрузим заново
                        engine = None;
                        self.ready.store(false, Ordering::Relaxed);
                        Some(tr("Сбой распознавания", "Recognition failed").to_string())
                    });
                    report(Report::Done(message));
                }
            }
        }
    }
}

/// Ждёт, пока отпустят клавиши сочетания и модификаторы: иначе буквы станут командами.
fn wait_release(
    hotkey: &[Input],
    (recordings, recording_now): (&AtomicUsize, &AtomicBool),
    at_stop: usize,
) -> bool {
    let mut started = Instant::now();
    loop {
        // каждый раз заново: вторую запись могли начать, пока ждём
        let new_recording = recordings.load(Ordering::Relaxed) != at_stop;
        let held: Vec<Input> = policy::watched_inputs(hotkey, new_recording)
            .into_iter()
            .filter(|&input| inject::is_down(input))
            .collect();
        // вторая запись идёт сейчас и зажата только её клавиша: ждём без ухода в буфер;
        // кончилась запись или залип посторонний модификатор — отсчёт 30 с как обычно
        let second_recording_now = new_recording && recording_now.load(Ordering::Relaxed);
        if policy::extends_timeout(hotkey, &held, second_recording_now, inject::is_down) {
            started = Instant::now();
        }
        match policy::release_wait(!held.is_empty(), started.elapsed()) {
            Wait::Type => return true,
            Wait::GiveUp => return false,
            Wait::Again => thread::sleep(Duration::from_millis(15)),
        }
    }
}

/// Распознаёт и печатает; возвращает сообщение для полоски.
fn deliver(
    engine: &mut Engine,
    samples: &[f32],
    hotkey: &[Input],
    recordings: (&AtomicUsize, &AtomicBool),
    at_stop: usize,
) -> Option<String> {
    let text = match engine.transcribe(samples) {
        Ok(text) => cleanup::for_insertion(&cleanup::clean(&text)),
        Err(error) => return Some(error.to_string()),
    };
    if text.is_empty() {
        return None;
    }
    let typed = if !wait_release(hotkey, recordings, at_stop) {
        Err(InjectError::Blocked)
    } else if !inject::has_text_target() {
        Err(InjectError::NoTarget)
    } else {
        inject::type_text(&text)
    };
    typed.err().map(|_| match inject::copy_to_clipboard(&text) {
        Ok(()) => tr("Скопировано, Ctrl+V", "Copied, Ctrl+V").to_string(),
        Err(_) => tr(
            "Не удалось ни напечатать, ни скопировать текст",
            "Could not type or copy the text",
        )
        .to_string(),
    })
}
