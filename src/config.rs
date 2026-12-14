//! Настройки в `settings.json` рядом с exe.

use std::fs;
use std::io;
use std::path::Path;

use serde::{Deserialize, Serialize};

use crate::lang::Language;

/// VK-код правого Ctrl — горячая клавиша по умолчанию.
const VK_RCONTROL: u16 = 0xA3;

#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum MouseButton {
    Left,
    Right,
    Middle,
    X1,
    X2,
}

/// Одна часть сочетания: клавиша (по VK), кнопка мыши или щелчок колеса.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum Input {
    Key(u16),
    Mouse(MouseButton),
    WheelUp,
    WheelDown,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct Hotkey(pub Vec<Input>);

#[derive(Debug, Clone, Copy, Default, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum MemoryMode {
    #[default]
    KeepLoaded,
    UnloadIdle,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(default)]
pub struct Settings {
    pub hotkey: Hotkey,
    pub memory_mode: MemoryMode,
    /// `None` — системный микрофон по умолчанию.
    pub microphone: Option<String>,
    /// Язык интерфейса.
    pub language: Language,
    /// Клавиша или сочетание, открывающее меню трея; `None` — не задана.
    pub menu_hotkey: Option<Hotkey>,
}

impl Default for Settings {
    fn default() -> Self {
        Settings {
            hotkey: Hotkey(vec![Input::Key(VK_RCONTROL)]),
            memory_mode: MemoryMode::default(),
            microphone: None,
            language: Language::default(),
            menu_hotkey: None,
        }
    }
}

impl Settings {
    /// Никогда не падает: нет файла или он испорчен — значения по умолчанию.
    pub fn load(path: &Path) -> Settings {
        let Ok(text) = fs::read_to_string(path) else {
            return Settings::default();
        };
        let text = text.trim_start_matches('\u{feff}');
        let mut settings: Settings = serde_json::from_str(text).unwrap_or_default();
        if settings.hotkey.0.is_empty() {
            settings.hotkey = Settings::default().hotkey;
        }
        if settings
            .menu_hotkey
            .as_ref()
            .is_some_and(|h| h.0.is_empty())
        {
            settings.menu_hotkey = None;
        }
        settings
    }

    /// Пишет через временный файл, чтобы сбой не оставил половину настроек.
    pub fn save(&self, path: &Path) -> io::Result<()> {
        let temp = path.with_extension("json.tmp");
        fs::write(&temp, serde_json::to_string_pretty(self)?)?;
        fs::rename(&temp, path)
    }
}
