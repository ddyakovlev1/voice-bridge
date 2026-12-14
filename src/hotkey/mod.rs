//! Жест горячей клавиши: чистая логика без Win32.
//!
//! Время (`at`) — монотонное, от любой точки отсчёта, общей для всех вызовов.

mod capture;
mod combo;
mod names;

use std::time::Duration;

pub use capture::{CAPTURE_TIMEOUT, Capture, CaptureOutcome, CaptureVerdict};
pub use combo::{ComboTrigger, ComboVerdict, conflicts};

pub use crate::config::{Hotkey, Input, MouseButton};

#[derive(Debug, Clone, Copy)]
pub struct InputEvent {
    pub input: Input,
    pub down: bool,
    pub at: Duration,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Action {
    Start,
    Stop,
    Cancel,
    Replay(Input),
    Press(Input),
    Mask,
}

#[derive(Debug, Default)]
pub struct Verdict {
    pub swallow: bool,
    pub actions: Vec<Action>,
}

/// Одиночная кнопка мыши или печатающая клавиша начинает запись после такого удержания.
pub const HOLD_THRESHOLD: Duration = Duration::from_millis(350);
/// Щелчки колеса, идущие чаще этого, — один прокрут.
const WHEEL_QUIET: Duration = Duration::from_millis(300);
/// Смещение с зажатой левой или правой кнопкой, с которого это перетаскивание.
const DRAG_THRESHOLD: i32 = 4;

pub const VK_ESCAPE: u16 = 0x1B;
pub const VK_DELETE: u16 = 0x2E;

pub fn is_modifier(input: Input) -> bool {
    matches!(input, Input::Key(0x10..=0x12 | 0x5B | 0x5C | 0xA0..=0xA5))
}

/// Win и Alt: их отпускание без других клавиш открывает «Пуск» или меню окна.
fn opens_menu(input: Input) -> bool {
    matches!(input, Input::Key(0x12 | 0x5B | 0x5C | 0xA4 | 0xA5))
}

fn is_wheel(input: Input) -> bool {
    matches!(input, Input::WheelUp | Input::WheelDown)
}

/// Что при коротком нажатии должно работать как обычно.
fn is_deferrable(input: Input) -> bool {
    match input {
        // левая, правая и средняя кнопки остаются обычными для кликов, прокрутки
        // и перетаскивания; боковые кнопки — отдельные горячие клавиши, им задержка не нужна
        Input::Mouse(MouseButton::Left | MouseButton::Right | MouseButton::Middle) => true,
        Input::Mouse(_) => false,
        // буквы, цифры, пробел, Enter, Tab, Backspace, стрелки, знаки, цифровой блок
        Input::Key(vk) => matches!(
            vk,
            0x08 | 0x09
                | 0x0D
                | 0x20
                | 0x25..=0x28
                | 0x30..=0x39
                | 0x41..=0x5A
                | 0x60..=0x6F
                | 0xBA..=0xC0
                | 0xDB..=0xDF
                | 0xE2
        ),
        Input::WheelUp | Input::WheelDown => false,
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum State {
    Idle,
    /// Одиночная клавиша нажата, ждём, удержат ли её.
    Pending {
        since: Duration,
    },
    /// Запись идёт, пока удерживаются все части.
    Recording,
    /// Запись включена колесом и ждёт второго прокрута.
    Toggled,
}

#[derive(Debug)]
pub struct Recognizer {
    parts: Vec<Input>,
    held: Vec<Input>,
    /// Нажатия, не дошедшие до приложения: их отпускания тоже не должны дойти.
    swallowed: Vec<Input>,
    state: State,
    last_wheel: Option<Duration>,
}

fn remove(list: &mut Vec<Input>, input: Input) -> bool {
    let before = list.len();
    list.retain(|&i| i != input);
    list.len() != before
}

fn verdict(swallow: bool, actions: &[Action]) -> Verdict {
    Verdict {
        swallow,
        actions: actions.to_vec(),
    }
}

impl Recognizer {
    pub fn new(hotkey: Hotkey) -> Self {
        let mut parts = Vec::new();
        for part in hotkey.0 {
            if !parts.contains(&part) {
                parts.push(part);
            }
        }
        Recognizer {
            parts,
            held: Vec::new(),
            swallowed: Vec::new(),
            state: State::Idle,
            last_wheel: None,
        }
    }

    /// Нажатые сейчас клавиши и кнопки, не скрытые от приложения.
    pub fn visible_held(&self) -> Vec<Input> {
        self.held
            .iter()
            .copied()
            .filter(|i| !self.swallowed.contains(i))
            .collect()
    }

    pub fn on_input(&mut self, event: InputEvent) -> Verdict {
        let InputEvent { input, down, at } = event;
        if is_wheel(input) {
            return if down {
                self.on_wheel(input, at)
            } else {
                Verdict::default()
            };
        }
        if down {
            self.on_down(input, at)
        } else {
            self.on_up(input)
        }
    }

    fn on_down(&mut self, input: Input, at: Duration) -> Verdict {
        if self.held.contains(&input) {
            // автоповтор
            let hidden = self.swallowed.contains(&input)
                || (self.state == State::Recording
                    && self.parts.contains(&input)
                    && !is_modifier(input));
            return verdict(hidden, &[]);
        }
        self.held.push(input);

        let recording = matches!(self.state, State::Recording | State::Toggled);
        if recording && input == Input::Key(VK_ESCAPE) {
            self.state = State::Idle;
            self.swallowed.push(input);
            return verdict(true, &[Action::Cancel]);
        }

        match self.state {
            State::Pending { .. } => {
                // печатают поверх: отдаём приложению оба нажатия в прежнем порядке
                self.state = State::Idle;
                let first = self.parts[0];
                remove(&mut self.swallowed, first);
                verdict(true, &[Action::Press(first), Action::Press(input)])
            }
            State::Recording => {
                let other_chord =
                    self.parts.iter().all(|&p| is_modifier(p)) && !self.parts.contains(&input);
                if other_chord {
                    self.state = State::Idle;
                    verdict(false, &[Action::Cancel])
                } else {
                    Verdict::default()
                }
            }
            State::Idle if self.completes(input) => self.engage(input, at),
            State::Idle | State::Toggled => Verdict::default(),
        }
    }

    /// Это нажатие собрало всё сочетание.
    fn completes(&self, input: Input) -> bool {
        self.parts.contains(&input) && self.parts.iter().all(|p| self.held.contains(p))
    }

    fn modifier_held_besides(&self, input: Input) -> bool {
        self.held.iter().any(|&i| i != input && is_modifier(i))
    }

    fn engage(&mut self, input: Input, at: Duration) -> Verdict {
        let single = self.parts.len() == 1;
        // Ctrl+C при горячей клавише C — обычное сочетание
        if single && !is_modifier(input) && self.modifier_held_besides(input) {
            return Verdict::default();
        }
        if self.parts.iter().all(|&p| is_modifier(p))
            && self.held.iter().any(|i| !self.parts.contains(i))
        {
            return Verdict::default();
        }
        if single && is_deferrable(input) {
            self.state = State::Pending { since: at };
            self.swallowed.push(input);
            return verdict(true, &[]);
        }
        self.state = State::Recording;
        let swallow = !is_modifier(input);
        if swallow {
            self.swallowed.push(input);
        }
        Verdict {
            swallow,
            actions: self.start_actions(),
        }
    }

    fn start_actions(&self) -> Vec<Action> {
        if self.parts.iter().any(|&p| opens_menu(p)) {
            vec![Action::Start, Action::Mask]
        } else {
            vec![Action::Start]
        }
    }

    fn on_up(&mut self, input: Input) -> Verdict {
        let was_held = remove(&mut self.held, input);
        let swallow = remove(&mut self.swallowed, input);
        let part = was_held && self.parts.contains(&input);
        let actions = match self.state {
            State::Pending { .. } if part => {
                self.state = State::Idle;
                vec![Action::Replay(input)]
            }
            State::Recording if part => {
                self.state = State::Idle;
                vec![Action::Stop]
            }
            _ => Vec::new(),
        };
        Verdict { swallow, actions }
    }

    fn on_wheel(&mut self, input: Input, at: Duration) -> Verdict {
        let others_held = self
            .parts
            .iter()
            .all(|&p| p == input || self.held.contains(&p));
        let shortcut = self.parts.len() == 1 && self.held.iter().any(|&i| is_modifier(i));
        if !self.parts.contains(&input) || !others_held || shortcut {
            let modifier_only = self.parts.iter().all(|&p| is_modifier(p));
            if self.state == State::Recording && modifier_only {
                self.state = State::Idle;
                return verdict(false, &[Action::Cancel]);
            }
            return Verdict::default();
        }
        let same_scroll = self
            .last_wheel
            .is_some_and(|last| at.saturating_sub(last) < WHEEL_QUIET);
        self.last_wheel = Some(at);
        if same_scroll {
            return verdict(true, &[]);
        }
        if self.state == State::Toggled {
            self.state = State::Idle;
            verdict(true, &[Action::Stop])
        } else {
            self.state = State::Toggled;
            Verdict {
                swallow: true,
                actions: self.start_actions(),
            }
        }
    }

    pub fn on_tick(&mut self, at: Duration) -> Verdict {
        match self.deadline() {
            Some(deadline) if at >= deadline => {
                self.state = State::Recording;
                Verdict {
                    swallow: false,
                    actions: self.start_actions(),
                }
            }
            _ => Verdict::default(),
        }
    }

    /// Смещение мыши от точки, где нажали кнопку.
    pub fn on_move(&mut self, dx: i32, dy: i32, _at: Duration) -> Verdict {
        if !self.watches_movement() || (dx.abs() <= DRAG_THRESHOLD && dy.abs() <= DRAG_THRESHOLD) {
            return Verdict::default();
        }
        let button = self.parts[0];
        self.state = State::Idle;
        remove(&mut self.swallowed, button);
        verdict(false, &[Action::Press(button)])
    }

    /// Ждёт ли распознаватель смещений мыши.
    pub fn watches_movement(&self) -> bool {
        matches!(self.state, State::Pending { .. })
            && matches!(
                self.parts[0],
                Input::Mouse(MouseButton::Left | MouseButton::Right)
            )
    }

    /// Когда позвать [`Recognizer::on_tick`].
    pub fn deadline(&self) -> Option<Duration> {
        match self.state {
            State::Pending { since } => Some(since + HOLD_THRESHOLD),
            _ => None,
        }
    }

    /// Ничего не записывается и не ждёт удержания: клавиша меню может сработать.
    pub fn is_idle(&self) -> bool {
        self.state == State::Idle
    }

    /// Приложение само закончило запись (предел длины, нет микрофона).
    pub fn reset(&mut self) {
        self.state = State::Idle;
    }

    /// Отпускание не дошло до хука: считать клавишу отпущенной.
    pub fn forget(&mut self, input: Input) -> Verdict {
        let mut verdict = self.on_up(input);
        // повторять нажатие, отпускание которого потеряно, поздно
        verdict.actions.retain(|a| !matches!(a, Action::Replay(_)));
        verdict
    }
}
