//! Английский интерфейс. Отдельный файл: язык общий на весь процесс,
//! поэтому все тесты здесь работают по-английски и русским не мешают.

mod common;

use common::save;
use voice_bridge::config::{Hotkey, Input, MemoryMode, MouseButton, Settings};
use voice_bridge::ignore::Program;
use voice_bridge::lang::{self, Language};
use voice_bridge::overlay::{self, BARS, Frame, OverlayState, Tone};
use voice_bridge::theme;
use voice_bridge::tray::{self, MenuState};

#[test]
fn key_names_and_messages_are_english() {
    lang::set(Language::En);
    let hotkey = Hotkey(vec![
        Input::Key(0xA3),
        Input::Mouse(MouseButton::X1),
        Input::WheelUp,
    ]);
    assert_eq!(
        hotkey.to_string(),
        "Right Ctrl + Mouse Side Button 1 + Wheel Up"
    );
    assert!(overlay::key_names(&[Input::Key(0xFF)]).is_empty());
    for calm in [
        "Hotkey: Right Ctrl",
        "Copied, Ctrl+V",
        "The selected microphone is disconnected — using the system one",
    ] {
        assert_eq!(overlay::tone_of(calm), Tone::Notice, "{calm}");
    }
    assert_eq!(overlay::tone_of("Microphone not found"), Tone::Error);
}

#[test]
fn language_is_saved_in_settings() {
    let path = std::env::temp_dir().join(format!("vb-lang-{}.json", std::process::id()));
    let settings = Settings {
        language: Language::En,
        ..Settings::default()
    };
    settings.save(&path).unwrap();
    assert_eq!(Settings::load(&path).language, Language::En);
    // настройки прошлой версии без языка остаются русскими
    std::fs::write(&path, r#"{"memory_mode":"unload_idle"}"#).unwrap();
    let old = Settings::load(&path);
    assert_eq!(old.language, Language::Ru);
    assert_eq!(old.memory_mode, MemoryMode::UnloadIdle);
    std::fs::remove_file(&path).unwrap();
}

/// Картинки для английского README.
#[test]
fn english_screens() {
    lang::set(Language::En);
    let state = MenuState {
        hotkey: "Right Ctrl".to_string(),
        menu_hotkey: None,
        autostart: true,
        memory_mode: MemoryMode::KeepLoaded,
        microphone: Some("Microphone (Realtek High Definition Audio)".to_string()),
        devices: vec![
            "Microphone (Realtek High Definition Audio)".to_string(),
            "Headset (USB Audio Device)".to_string(),
        ],
        language: Language::En,
        ignore_until_reboot: false,
        ignored_apps: 0,
    };
    let menu = tray::menu_preview(&state, Some(0), Some(0), 192);
    save("en-menu.png", &menu, theme::SURFACE_3, 1);
    // «Settings»: клавиша меню не задана
    let settings = tray::menu_preview(&state, Some(4), Some(4), 192);
    save("en-menu-settings.png", &settings, theme::SURFACE_3, 1);
    let programs = [
        Program {
            name: "Notepad".into(),
            key: r"c:\windows\notepad.exe".into(),
        },
        Program {
            name: "Voice Bridge".into(),
            key: r"c:\apps\voice-bridge.exe".into(),
        },
    ];
    let ignored = [r"c:\apps\voice-bridge.exe".into()];
    save(
        "en-ignore-apps.png",
        &tray::ignore_apps_preview(&programs, &ignored, Some(0), 0, 192),
        theme::SURFACE_3,
        1,
    );
    let levels = [0.0; BARS];
    for (name, state) in [
        ("en-processing", OverlayState::Processing),
        ("en-loading", OverlayState::Loading),
        ("en-capture", OverlayState::Capture),
        ("en-copied", OverlayState::Message("Copied, Ctrl+V".into())),
    ] {
        let frame = Frame {
            state: &state,
            levels: &levels,
            keys: &[],
            spin: 0.0,
            dpi: 96,
            max_width: 1200,
        };
        save(
            &format!("{name}.png"),
            &overlay::render(&frame),
            theme::SURFACE_3,
            3,
        );
    }
}
