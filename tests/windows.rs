//! Настоящие окна меню и индикатора: управляем только своими окнами (сообщения самим себе).

use std::ptr::null_mut;
use std::thread;
use std::time::{Duration, Instant};

use voice_bridge::config::MemoryMode;
use voice_bridge::overlay::{Overlay, OverlayState};
use voice_bridge::tray::{MenuState, TrayCommand, show_menu};
use windows_sys::Win32::UI::Input::KeyboardAndMouse::{VK_DOWN, VK_RETURN, VK_RIGHT};
use windows_sys::Win32::UI::WindowsAndMessaging::*;

fn wide(text: &str) -> Vec<u16> {
    text.encode_utf16().chain([0]).collect()
}

fn pump(duration: Duration) {
    let end = Instant::now() + duration;
    while Instant::now() < end {
        // SAFETY: обычный цикл сообщений своего потока.
        unsafe {
            let mut msg: MSG = std::mem::zeroed();
            while PeekMessageW(&mut msg, null_mut(), 0, 0, PM_REMOVE) != 0 {
                TranslateMessage(&msg);
                DispatchMessageW(&msg);
            }
        }
        thread::sleep(Duration::from_millis(4));
    }
}

fn find(class: &str) -> isize {
    let class = wide(class);
    // SAFETY: строка с нулём на конце; перебираем окна, пока не найдём видимое.
    unsafe {
        let mut window = FindWindowW(class.as_ptr(), null_mut());
        while !window.is_null() {
            if IsWindowVisible(window) != 0 {
                return window as isize;
            }
            window = FindWindowExW(null_mut(), window, class.as_ptr(), null_mut());
        }
    }
    0
}

#[test]
fn overlay_window_fades_in_and_out() {
    let overlay = Overlay::new().unwrap();
    overlay.show(OverlayState::Recording { level: 0.3 });
    pump(Duration::from_millis(80));
    let window = find("VoiceBridgeOverlay") as windows_sys::Win32::Foundation::HWND;
    assert!(!window.is_null());
    // SAFETY: окно найдено только что.
    assert_eq!(unsafe { IsWindowVisible(window) }, 1, "пилюля показана");
    // через время появления она на месте
    pump(Duration::from_millis(400));
    overlay.show(OverlayState::Processing);
    pump(Duration::from_millis(50));
    // SAFETY: окно живо.
    assert_eq!(unsafe { IsWindowVisible(window) }, 1);

    overlay.show(OverlayState::Hidden);
    pump(Duration::from_millis(60));
    // SAFETY: окно живо.
    assert_eq!(
        unsafe { IsWindowVisible(window) },
        1,
        "уходит плавно, а не рывком"
    );
    pump(Duration::from_millis(500));
    // SAFETY: окно живо.
    assert_eq!(
        unsafe { IsWindowVisible(window) },
        0,
        "после ухода окно скрыто"
    );
}

fn state() -> MenuState {
    MenuState {
        hotkey: "Правый Ctrl".into(),
        autostart: false,
        memory_mode: MemoryMode::KeepLoaded,
        microphone: None,
        devices: vec!["Гарнитура".into(), "Встроенный".into()],
    }
}

/// Шлёт клавиши окну меню (своему) с паузами и возвращает выбор.
fn drive(keys: &'static [u16]) -> Option<TrayCommand> {
    let sender = thread::spawn(move || {
        thread::sleep(Duration::from_millis(250));
        let window = find("VoiceBridgeMenu");
        for &key in keys {
            // SAFETY: сообщение окну меню своего процесса.
            unsafe { PostMessageW(window as *mut _, WM_KEYDOWN, key as usize, 0) };
            thread::sleep(Duration::from_millis(80));
        }
    });
    let chosen = show_menu(null_mut(), &state());
    sender.join().unwrap();
    chosen
}

#[test]
fn menu_is_driven_by_keyboard_and_returns_command() {
    assert_eq!(
        drive(&[VK_DOWN, VK_RETURN]),
        Some(TrayCommand::ChangeHotkey)
    );
    // вниз к «Микрофон», вправо — подменю, вниз — второй пункт (первый микрофон), Enter
    assert_eq!(
        drive(&[VK_DOWN, VK_DOWN, VK_RIGHT, VK_DOWN, VK_RETURN]),
        Some(TrayCommand::SetMicrophone(Some("Гарнитура".into())))
    );
    // Esc закрывает без выбора
    assert_eq!(drive(&[VK_DOWN, 0x1B]), None);
    assert_eq!(find("VoiceBridgeMenu"), 0, "окна меню уничтожены");
}
