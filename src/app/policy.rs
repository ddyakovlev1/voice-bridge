//! Решения приложения без Win32: что показывать, чего ждать, о чём не повторять.

use std::any::Any;
use std::panic::{AssertUnwindSafe, catch_unwind};
use std::time::Duration;

use crate::config::Input;

/// Дольше этого отпускания клавиш не ждём — текст уходит в буфер.
pub const RELEASE_TIMEOUT: Duration = Duration::from_secs(30);

/// Модификаторы: пока они зажаты, буквы станут командами.
const MODIFIERS: [u16; 5] = [0x10, 0x11, 0x12, 0x5B, 0x5C];

/// Что ждать перед печатью текста. Модификаторы ждём всегда, в том числе входящие в клавишу
/// диктовки: пока Ctrl зажат, перевод строки уйдёт как Ctrl+Enter, а буквы станут командами.
/// Если пользователь уже начал следующую запись, не ждём лишь остальных частей клавиши
/// (не модификаторов): они зажаты законно.
pub fn watched_inputs(hotkey: &[Input], new_recording: bool) -> Vec<Input> {
    let mut watched: Vec<Input> = MODIFIERS.map(Input::Key).to_vec();
    for &part in hotkey {
        let is_modifier = watched
            .iter()
            .any(|&modifier| same_modifier(part, modifier));
        if (!new_recording || is_modifier) && !watched.contains(&part) {
            watched.push(part);
        }
    }
    watched
}

/// Вход принадлежит клавише диктовки (сама часть или общий VK её модификатора).
pub fn is_hotkey_part(hotkey: &[Input], input: Input) -> bool {
    hotkey
        .iter()
        .any(|&part| part == input || same_modifier(part, input) || same_modifier(input, part))
}

/// Сбрасывать ли таймер ухода в буфер: только пока вторая запись идёт сейчас и зажато лишь то,
/// что принадлежит её клавише. Общий VK (Ctrl) засчитывается, если он в клавише сам или в ней
/// есть его сторона и противоположная не зажата: чужой правый Ctrl таймер не продлевает.
pub fn extends_timeout(
    hotkey: &[Input],
    held: &[Input],
    recording_now: bool,
    is_down: impl Fn(Input) -> bool,
) -> bool {
    recording_now
        && held.iter().all(|&input| {
            let Input::Key(vk) = input else {
                return hotkey.contains(&input);
            };
            let sides: &[u16] = match vk {
                0x10 => &[0xA0, 0xA1],
                0x11 => &[0xA2, 0xA3],
                0x12 => &[0xA4, 0xA5],
                _ => return hotkey.contains(&input),
            };
            hotkey.contains(&input)
                || sides.iter().any(|&side| {
                    hotkey.contains(&Input::Key(side))
                        && sides
                            .iter()
                            .filter(|&&other| other != side)
                            .all(|&other| !is_down(Input::Key(other)))
                })
        })
}

/// Общий VK модификатора (Ctrl) и его левая или правая половина — одна и та же клавиша.
fn same_modifier(part: Input, generic: Input) -> bool {
    let (Input::Key(part), Input::Key(generic)) = (part, generic) else {
        return false;
    };
    part == generic
        || matches!(
            (generic, part),
            (0x10, 0xA0 | 0xA1) | (0x11, 0xA2 | 0xA3) | (0x12, 0xA4 | 0xA5)
        )
}

/// Что делать печатающей нити дальше.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Wait {
    /// Можно печатать.
    Type,
    /// Подождать ещё.
    Again,
    /// Не дождались: текст в буфер обмена.
    GiveUp,
}

pub fn release_wait(anything_down: bool, waited: Duration) -> Wait {
    if !anything_down {
        Wait::Type
    } else if waited > RELEASE_TIMEOUT {
        Wait::GiveUp
    } else {
        Wait::Again
    }
}

/// Одна и та же ошибка (нет модели, нет dll) показывается один раз, пока не появится другая
/// или всё не наладится.
#[derive(Debug, Default)]
pub struct RepeatedError(Option<String>);

impl RepeatedError {
    /// `true` — об этой ошибке ещё не сообщали.
    pub fn is_new(&mut self, error: &str) -> bool {
        if self.0.as_deref() == Some(error) {
            return false;
        }
        self.0 = Some(error.to_string());
        true
    }

    pub fn clear(&mut self) {
        self.0 = None;
    }
}

/// Сообщение, пришедшее посреди новой записи: индикатор записи не вытесняется,
/// сообщение показывается, когда запись кончится.
#[derive(Debug, Default)]
pub struct Deferred(Option<String>);

impl Deferred {
    /// Что показать сейчас; `None` — сообщение отложено.
    pub fn offer(&mut self, message: String, recording: bool) -> Option<String> {
        if recording {
            self.0 = Some(message);
            None
        } else {
            Some(message)
        }
    }

    pub fn take(&mut self) -> Option<String> {
        self.0.take()
    }
}

/// Паника внутри `f` — ошибка с текстом паники, нить остаётся жить.
pub fn catch_panic<T>(f: impl FnOnce() -> T) -> Result<T, String> {
    catch_unwind(AssertUnwindSafe(f)).map_err(|payload| panic_text(payload.as_ref()))
}

fn panic_text(payload: &(dyn Any + Send)) -> String {
    payload
        .downcast_ref::<&str>()
        .map(|s| s.to_string())
        .or_else(|| payload.downcast_ref::<String>().cloned())
        .unwrap_or_else(|| "panic".to_string())
}
