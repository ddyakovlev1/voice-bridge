//! Назначение новой горячей клавиши: всё, что было зажато к первому отпусканию.

use std::time::Duration;

use super::{Hotkey, Input, InputEvent, VK_DELETE, VK_ESCAPE, is_wheel, remove};

pub const CAPTURE_TIMEOUT: Duration = Duration::from_secs(10);

#[derive(Debug, Clone, PartialEq, Eq)]
pub enum CaptureOutcome {
    Assigned(Hotkey),
    Cancelled,
    /// Назначение снято (Delete при захвате клавиши меню).
    Cleared,
}

#[derive(Debug)]
pub struct CaptureVerdict {
    pub swallow: bool,
    pub outcome: Option<CaptureOutcome>,
}

#[derive(Debug)]
pub struct Capture {
    /// Время последнего события (или начала): от него считаются 10 с.
    last_event: Duration,
    /// Нажатия, скрытые от приложения и ещё не отпущенные.
    held: Vec<Input>,
    done: bool,
    /// Зажатое ещё до захвата (Enter или Пробел, которыми выбрали пункт): его автоповторы
    /// не назначаются, а отпускание проходит мимо.
    ignored: Vec<Input>,
    /// Только клавиатура (клавиша меню): мышь проходит мимо, одиночный Delete снимает клавишу.
    keyboard_only: bool,
}

impl Capture {
    pub fn new(at: Duration) -> Self {
        Capture {
            last_event: at,
            held: Vec::new(),
            done: false,
            ignored: Vec::new(),
            keyboard_only: false,
        }
    }

    /// Клавиши, зажатые к началу захвата: пока их не отпустят, они не в счёт.
    pub fn ignoring(mut self, held: impl IntoIterator<Item = Input>) -> Self {
        self.ignored.extend(held);
        self
    }

    /// Захват клавиши меню: кнопки мыши и колесо не принимаются, Delete снимает назначение.
    pub fn keyboard_only(at: Duration) -> Self {
        Capture {
            keyboard_only: true,
            ..Capture::new(at)
        }
    }

    pub fn on_input(&mut self, event: InputEvent) -> CaptureVerdict {
        let InputEvent { input, down, at } = event;
        let mut swallow = true;
        let mut outcome = None;
        if self.keyboard_only && !matches!(input, Input::Key(_)) {
            return CaptureVerdict {
                swallow: false,
                outcome: None,
            };
        }
        if self.ignored.contains(&input) {
            if !down {
                remove(&mut self.ignored, input);
            }
            return CaptureVerdict {
                swallow: false,
                outcome: None,
            };
        }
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
                } else if !self.done
                    && self.keyboard_only
                    && input == Input::Key(VK_DELETE)
                    && self.held.len() == 1
                {
                    outcome = Some(CaptureOutcome::Cleared);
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
        // после результата срок не продлевается: потерянное отпускание не должно
        // держать захват, глотающий ввод, бесконечно
        if swallow && !self.done {
            self.last_event = at;
        }
        self.done |= outcome.is_some();
        CaptureVerdict { swallow, outcome }
    }

    pub fn on_tick(&mut self, at: Duration) -> Option<CaptureOutcome> {
        let deadline = self.deadline()?;
        if at < deadline {
            return None;
        }
        // отпускание потерялось (Ctrl+Alt+Del, Win+L, окно UAC): всё забываем
        self.held.clear();
        if self.done {
            return None;
        }
        self.done = true;
        Some(CaptureOutcome::Cancelled)
    }

    /// Когда позвать [`Capture::on_tick`]: 10 с после последнего события, пока захват
    /// не закончен или хоть что-то считается зажатым.
    pub fn deadline(&self) -> Option<Duration> {
        (!self.is_finished()).then(|| self.last_event + CAPTURE_TIMEOUT)
    }

    /// Что сейчас зажато (и скрыто от приложения), в порядке нажатия.
    pub fn held(&self) -> &[Input] {
        &self.held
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
