//! Назначение новой горячей клавиши: всё, что было зажато к первому отпусканию.

use std::time::Duration;

use super::{Hotkey, Input, InputEvent, VK_ESCAPE, is_wheel, remove};

pub const CAPTURE_TIMEOUT: Duration = Duration::from_secs(10);

#[derive(Debug, Clone, PartialEq, Eq)]
pub enum CaptureOutcome {
    Assigned(Hotkey),
    Cancelled,
}

#[derive(Debug)]
pub struct CaptureVerdict {
    pub swallow: bool,
    pub outcome: Option<CaptureOutcome>,
}

#[derive(Debug)]
pub struct Capture {
    started: Duration,
    /// Нажатия, скрытые от приложения и ещё не отпущенные.
    held: Vec<Input>,
    done: bool,
}

impl Capture {
    pub fn new(at: Duration) -> Self {
        Capture {
            started: at,
            held: Vec::new(),
            done: false,
        }
    }

    pub fn on_input(&mut self, event: InputEvent) -> CaptureVerdict {
        let InputEvent { input, down, .. } = event;
        let mut swallow = true;
        let mut outcome = None;
        if is_wheel(input) {
            if down && !self.done {
                // у щелчка колеса нет отпускания
                let mut parts = self.held.clone();
                parts.push(input);
                outcome = Some(CaptureOutcome::Assigned(Hotkey(parts)));
            }
        } else if down {
            if !self.held.contains(&input) {
                self.held.push(input);
                if !self.done && input == Input::Key(VK_ESCAPE) {
                    outcome = Some(CaptureOutcome::Cancelled);
                }
            }
        } else if self.held.contains(&input) {
            if !self.done {
                outcome = Some(CaptureOutcome::Assigned(Hotkey(self.held.clone())));
            }
            remove(&mut self.held, input);
        } else {
            // нажали ещё до начала захвата
            swallow = false;
        }
        self.done |= outcome.is_some();
        CaptureVerdict { swallow, outcome }
    }

    pub fn on_tick(&mut self, at: Duration) -> Option<CaptureOutcome> {
        let deadline = self.deadline()?;
        (at >= deadline).then(|| {
            self.done = true;
            CaptureOutcome::Cancelled
        })
    }

    /// Когда позвать [`Capture::on_tick`].
    pub fn deadline(&self) -> Option<Duration> {
        (!self.done && self.held.is_empty()).then(|| self.started + CAPTURE_TIMEOUT)
    }

    /// Результат отдан и все скрытые нажатия отпущены: захват можно убирать.
    pub fn is_finished(&self) -> bool {
        self.done && self.held.is_empty()
    }

    /// Скрытые нажатия, чьё отпускание не дошло до хука.
    pub fn forget(&mut self, input: Input) {
        remove(&mut self.held, input);
    }
}
