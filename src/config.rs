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
    /// Нормализованные пути программ, в которых горячая клавиша диктовки игнорируется.
    pub ignored_apps: Vec<String>,
}

impl Default for Settings {
    fn default() -> Self {
        Settings {
            hotkey: Hotkey(vec![Input::Key(VK_RCONTROL)]),
            memory_mode: MemoryMode::default(),
            microphone: None,
            language: Language::default(),
            menu_hotkey: None,
            ignored_apps: Vec::new(),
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
        let mut settings = Settings::parse(text);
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

    /// Поля разбираются по одному: неверное остаётся по умолчанию, остальные читаются.
    fn parse(text: &str) -> Settings {
        let mut settings = Settings::default();
        let Ok(serde_json::Value::Object(fields)) = serde_json::from_str(text) else {
            return settings;
        };
        fn field<T: serde::de::DeserializeOwned>(
            fields: &serde_json::Map<String, serde_json::Value>,
            name: &str,
            target: &mut T,
        ) {
            if let Some(value) = fields
                .get(name)
                .and_then(|v| serde_json::from_value(v.clone()).ok())
            {
                *target = value;
            }
        }
        field(&fields, "hotkey", &mut settings.hotkey);
        field(&fields, "memory_mode", &mut settings.memory_mode);
        field(&fields, "microphone", &mut settings.microphone);
        field(&fields, "language", &mut settings.language);
        field(&fields, "menu_hotkey", &mut settings.menu_hotkey);
        field(&fields, "ignored_apps", &mut settings.ignored_apps);
        settings
    }

    /// Пишет через временный файл, чтобы сбой не оставил половину настроек.
    pub fn save(&self, path: &Path) -> io::Result<()> {
        let temp = path.with_extension("json.tmp");
        fs::write(&temp, serde_json::to_string_pretty(self)?)?;
        fs::rename(&temp, path)
    }
}
