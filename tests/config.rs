use std::fs;
use std::path::PathBuf;

use voice_bridge::config::{Hotkey, Input, MemoryMode, MouseButton, Settings};
use voice_bridge::lang::Language;

fn temp_file(name: &str) -> PathBuf {
    let dir = PathBuf::from(env!("CARGO_TARGET_TMPDIR")).join(format!("config-{name}"));
    let _ = fs::remove_dir_all(&dir);
    fs::create_dir_all(&dir).unwrap();
    dir.join("settings.json")
}

fn defaults() -> Settings {
    Settings {
        // VK_RCONTROL
        hotkey: Hotkey(vec![Input::Key(0xA3)]),
        memory_mode: MemoryMode::KeepLoaded,
        microphone: None,
        language: Language::Ru,
        menu_hotkey: None,
    }
}

#[test]
fn missing_file_gives_defaults() {
    assert_eq!(Settings::load(&temp_file("missing")), defaults());
}

#[test]
fn saved_settings_are_loaded_back() {
    let path = temp_file("roundtrip");
    let settings = Settings {
        hotkey: Hotkey(vec![
            Input::Key(0xA2),
            Input::Mouse(MouseButton::X1),
            Input::WheelDown,
        ]),
        memory_mode: MemoryMode::UnloadIdle,
        microphone: Some("Микрофон (USB \"Audio\")".to_string()),
        language: Language::En,
        // Ctrl + M
        menu_hotkey: Some(Hotkey(vec![Input::Key(0xA2), Input::Key(0x4D)])),
    };
    settings.save(&path).unwrap();
    assert_eq!(Settings::load(&path), settings);

    // повторная запись поверх существующего файла
    defaults().save(&path).unwrap();
    assert_eq!(Settings::load(&path), defaults());
}

#[test]
fn broken_file_gives_defaults() {
    let path = temp_file("broken");
    for text in [
        "",
        "{",
        "не json",
        "[1,2]",
        r#"{"memory_mode":"sometimes"}"#,
        r#"{"hotkey":"ctrl"}"#,
    ] {
        fs::write(&path, text).unwrap();
        assert_eq!(Settings::load(&path), defaults(), "содержимое: {text:?}");
    }
    fs::write(&path, [0xff, 0xfe, 0x00]).unwrap();
    assert_eq!(Settings::load(&path), defaults());
}

#[test]
fn missing_fields_and_empty_hotkey_fall_back_to_defaults() {
    let path = temp_file("partial");
    // BOM оставляет «Блокнот»
    fs::write(
        &path,
        "\u{feff}{\"memory_mode\":\"unload_idle\",\"hotkey\":[]}",
    )
    .unwrap();
    assert_eq!(
        Settings::load(&path),
        Settings {
            memory_mode: MemoryMode::UnloadIdle,
            ..defaults()
        }
    );
}

#[test]
fn old_settings_without_menu_key_read_as_not_set() {
    let path = temp_file("old");
    // settings.json версии 1.0.x: поля клавиши меню ещё нет
    fs::write(
        &path,
        r#"{"hotkey":[{"key":163}],"memory_mode":"keep_loaded","microphone":null,"language":"en"}"#,
    )
    .unwrap();
    let settings = Settings::load(&path);
    assert_eq!(settings.menu_hotkey, None);
    assert_eq!(settings.language, Language::En);

    // пустое сочетание — тоже «не задана»
    fs::write(&path, r#"{"menu_hotkey":[]}"#).unwrap();
    assert_eq!(Settings::load(&path).menu_hotkey, None);
}

#[test]
fn one_bad_field_does_not_reset_the_others() {
    let path = temp_file("one-bad-field");
    fs::write(
        &path,
        r#"{"hotkey":[{"key":163}],"memory_mode":"nonsense","microphone":"Mic","language":"en"}"#,
    )
    .unwrap();
    let loaded = Settings::load(&path);
    assert_eq!(loaded.memory_mode, MemoryMode::KeepLoaded);
    assert_eq!(loaded.microphone.as_deref(), Some("Mic"));
    assert_eq!(loaded.language, Language::En);
}
