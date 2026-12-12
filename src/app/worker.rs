//! Нить распознавания: владеет моделью, выгружает её в простое и печатает тексты по порядку.

use std::path::PathBuf;
use std::sync::Arc;
use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::mpsc::{Receiver, RecvTimeoutError};
use std::thread;
use std::time::{Duration, Instant};

use crate::asr::{self, Engine};
use crate::cleanup;
use crate::config::{Input, MemoryMode};
use crate::inject::{self, InjectError};
use crate::lang::tr;

const IDLE_UNLOAD: Duration = Duration::from_secs(600);
/// Дольше этого отпускания клавиш не ждём — текст уходит в буфер.
const RELEASE_TIMEOUT: Duration = Duration::from_secs(30);

pub(super) enum Job {
    /// Загрузить модель, если выгружена: пока пользователь говорит.
    Load,
    Transcribe {
        samples: Vec<f32>,
        hotkey: Vec<Input>,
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
                Job::Transcribe { samples, hotkey } => {
                    let message = match self.load(&mut engine, &report) {
                        Err(error) => Some(error.to_string()),
                        Ok(()) => engine
                            .as_mut()
                            .and_then(|engine| deliver(engine, &samples, &hotkey)),
                    };
                    report(Report::Done(message));
                }
            }
        }
    }
}

/// Ждёт, пока отпустят клавиши сочетания и модификаторы: иначе буквы станут командами.
fn wait_release(hotkey: &[Input]) -> bool {
    let modifiers = [0x10, 0x11, 0x12, 0x5B, 0x5C].map(Input::Key);
    let started = Instant::now();
    while hotkey.iter().chain(&modifiers).any(|&i| inject::is_down(i)) {
        if started.elapsed() > RELEASE_TIMEOUT {
            return false;
        }
        thread::sleep(Duration::from_millis(15));
    }
    true
}

/// Распознаёт и печатает; возвращает сообщение для полоски.
fn deliver(engine: &mut Engine, samples: &[f32], hotkey: &[Input]) -> Option<String> {
    let text = match engine.transcribe(samples) {
        Ok(text) => cleanup::for_insertion(&cleanup::clean(&text)),
        Err(error) => return Some(error.to_string()),
    };
    if text.is_empty() {
        return None;
    }
    let typed = if !wait_release(hotkey) {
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
