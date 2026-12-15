//! Клавиша меню: сочетание срабатывает один раз в момент, когда собрано целиком.
//!
//! В отличие от [`super::Recognizer`] без удержания и ожидания: нажал — меню открылось.

use super::{Hotkey, Input, InputEvent, is_modifier, opens_menu, remove};

#[derive(Debug, Clone, Copy, Default, PartialEq, Eq)]
pub struct ComboVerdict {
    /// Открыть (или закрыть) меню.
    pub fire: bool,
    /// Скрыть событие от программ.
    pub swallow: bool,
    /// В сочетании Win или Alt: их отпускание без других клавиш откроет «Пуск» или меню окна.
    pub mask: bool,
}

#[derive(Debug)]
pub struct ComboTrigger {
    parts: Vec<Input>,
    held: Vec<Input>,
    /// Нажатия, скрытые от программ: их отпускания тоже скрываются.
    swallowed: Vec<Input>,
    muted: bool,
}

/// Одно и то же сочетание (порядок частей не важен). Пустое ни с чем не совпадает.
pub fn conflicts(a: &Hotkey, b: &Hotkey) -> bool {
    !a.0.is_empty()
        && a.0.iter().all(|part| b.0.contains(part))
        && b.0.iter().all(|part| a.0.contains(part))
}

impl ComboTrigger {
    pub fn new(hotkey: Hotkey) -> Self {
        let mut parts = Vec::new();
        for part in hotkey.0 {
            if !parts.contains(&part) {
                parts.push(part);
            }
        }
        ComboTrigger {
            parts,
            held: Vec::new(),
            swallowed: Vec::new(),
            muted: false,
        }
    }

    /// Во время записи диктовки и захвата клавиши сочетание не срабатывает и ничего не глотает.
    pub fn set_muted(&mut self, muted: bool) {
        self.muted = muted;
    }

    pub fn on_input(&mut self, event: InputEvent) -> ComboVerdict {
        let InputEvent { input, down, .. } = event;
        if !down {
            remove(&mut self.held, input);
            return ComboVerdict {
                swallow: remove(&mut self.swallowed, input),
                ..ComboVerdict::default()
            };
        }
        if self.held.contains(&input) {
            // автоповтор: второй раз не срабатывает
            return ComboVerdict {
                swallow: self.swallowed.contains(&input),
                ..ComboVerdict::default()
            };
        }
        // у щелчка колеса нет отпускания
        if !matches!(input, Input::WheelUp | Input::WheelDown) {
            self.held.push(input);
        }
        if self.muted || !self.completes(input) {
            return ComboVerdict::default();
        }
        let swallow = !is_modifier(input);
        if swallow && !matches!(input, Input::WheelUp | Input::WheelDown) {
            self.swallowed.push(input);
        }
        ComboVerdict {
            fire: true,
            swallow,
            mask: self.parts.iter().any(|&p| opens_menu(p)),
        }
    }

    /// Нажатие собрало всё сочетание, и лишних модификаторов не зажато.
    fn completes(&self, input: Input) -> bool {
        let held = |p: &Input| *p == input || self.held.contains(p);
        self.parts.contains(&input)
            && self.parts.iter().all(held)
            && self
                .held
                .iter()
                .all(|&i| !is_modifier(i) || self.parts.contains(&i))
    }

    /// Зажатые сейчас клавиши (для проверки потерянных отпусканий).
    pub fn held(&self) -> &[Input] {
        &self.held
    }

    /// Сверка с системой перед нажатием `input`: видимые клавиши, которых система не держит,
    /// отпущены. Скрытые (проглоченные) система не видит — их не трогаем, иначе зажатая M
    /// в Ctrl+M «отпустилась» бы, а её отпускание дошло бы до программы.
    pub fn sync(&mut self, input: Input, is_down: impl Fn(Input) -> bool) {
        let lost: Vec<Input> = self
            .held
            .iter()
            .copied()
            .filter(|held| *held != input && !self.swallowed.contains(held) && !is_down(*held))
            .collect();
        for held in lost {
            self.forget(held);
        }
    }

    /// Отпускание не дошло до хука: считать клавишу отпущенной.
    pub fn forget(&mut self, input: Input) {
        remove(&mut self.held, input);
        remove(&mut self.swallowed, input);
    }

    /// Забыть всё зажатое.
    pub fn reset(&mut self) {
        self.held.clear();
        self.swallowed.clear();
    }
}
