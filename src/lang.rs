//! Язык интерфейса: один на всю программу, переключается в меню трея.
//! Тексты пишутся на месте парой `tr(русский, английский)`.

use std::sync::atomic::{AtomicBool, Ordering};

use serde::{Deserialize, Serialize};

#[derive(Debug, Clone, Copy, Default, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum Language {
    #[default]
    Ru,
    En,
}

static ENGLISH: AtomicBool = AtomicBool::new(false);

pub fn set(language: Language) {
    ENGLISH.store(language == Language::En, Ordering::Relaxed);
}

/// Вариант на выбранном языке.
pub fn tr<T>(ru: T, en: T) -> T {
    if ENGLISH.load(Ordering::Relaxed) {
        en
    } else {
        ru
    }
}
