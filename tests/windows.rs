//! Настоящие окна меню и индикатора: управляем только своими окнами (сообщения самим себе).

use std::ptr::null_mut;
use std::sync::{Arc, Mutex, MutexGuard, PoisonError};
use std::thread;
use std::time::{Duration, Instant};

use voice_bridge::config::MemoryMode;
use voice_bridge::inject::has_text_target;
use voice_bridge::overlay::{Overlay, OverlayState};
use voice_bridge::tray::{MenuOrigin, MenuOutcome, MenuState, TrayCommand, show_menu};
use windows_sys::Win32::Foundation::POINT;
use windows_sys::Win32::UI::Input::KeyboardAndMouse::{
    SetFocus, VK_DOWN, VK_ESCAPE, VK_NUMPAD1, VK_RETURN, VK_RIGHT,
};
use windows_sys::Win32::UI::WindowsAndMessaging::*;

/// Окна, которые берут передний план, по очереди: меню закрывается, потеряв его.
static FOREGROUND: Mutex<()> = Mutex::new(());

fn foreground() -> MutexGuard<'static, ()> {
    FOREGROUND.lock().unwrap_or_else(PoisonError::into_inner)
}

/// Удерживает курсор у левого верхнего угла меню: реальные WM_MOUSEMOVE не сбивают клавиши.
struct CursorRestore(POINT);

impl CursorRestore {
    fn at_safe_menu_origin() -> CursorRestore {
        let mut previous = POINT { x: 0, y: 0 };
        // SAFETY: указатель возвращается в прежнюю точку при уничтожении guard.
        assert_ne!(
            unsafe { GetCursorPos(&mut previous) },
            0,
            "позиция курсора прочитана"
        );
        let restore = CursorRestore(previous);
        assert_ne!(unsafe { SetCursorPos(100, 100) }, 0, "курсор перемещён");
        restore
    }
}

impl Drop for CursorRestore {
    fn drop(&mut self) {
        // SAFETY: восстанавливаем экранную позицию, сохранённую при создании guard.
        unsafe { SetCursorPos(self.0.x, self.0.y) };
    }
}

/// Ждёт видимое окно класса опросом, а не паузой наугад.
fn wait_for(class: &str) -> isize {
    let end = Instant::now() + Duration::from_secs(5);
    loop {
        let window = find(class);
        if window != 0 || Instant::now() > end {
            return window;
        }
        thread::sleep(Duration::from_millis(10));
    }
}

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
    let _turn = foreground();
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
        menu_hotkey: None,
        autostart: false,
        memory_mode: MemoryMode::KeepLoaded,
        microphone: None,
        devices: vec!["Гарнитура".into(), "Встроенный".into()],
        language: voice_bridge::lang::Language::Ru,
    }
}

const KEY_1: u16 = 0x31;
const KEY_2: u16 = 0x32;
const KEY_3: u16 = 0x33;
const KEY_5: u16 = 0x35;

/// Чем кончился прогон меню.
struct Run {
    outcome: MenuOutcome,
    /// Что меню применило, не закрываясь.
    applied: Vec<TrayCommand>,
    /// Было ли меню открыто после `keys` и применения `applied` настроек.
    open_after_keys: bool,
}

/// Шлёт клавиши окну меню (своему): `keys`, ждёт, пока применится `settings` настроек,
/// смотрит, открыто ли меню, и шлёт `closing`. Настройки применяет своё `apply` — без реестра
/// и `settings.json`.
fn drive(keys: &'static [u16], settings: usize, closing: &'static [u16]) -> Run {
    drive_opened(false, keys, settings, closing)
}

/// То же, что [`drive`], но меню открыто с клавиатуры (`from_keyboard`).
fn drive_opened(
    from_keyboard: bool,
    keys: &'static [u16],
    settings: usize,
    closing: &'static [u16],
) -> Run {
    let _turn = foreground();
    let _cursor = CursorRestore::at_safe_menu_origin();
    let applied = Arc::new(Mutex::new(Vec::new()));
    let seen = applied.clone();
    let sender = thread::spawn(move || {
        let window = wait_for("VoiceBridgeMenu");
        assert_ne!(window, 0, "окно меню не появилось");
        let post = |keys: &[u16]| {
            for &key in keys {
                // SAFETY: сообщение окну меню своего процесса.
                unsafe { PostMessageW(window as *mut _, WM_KEYDOWN, key as usize, 0) };
                thread::sleep(Duration::from_millis(60));
            }
        };
        post(keys);
        let end = Instant::now() + Duration::from_secs(5);
        while seen.lock().unwrap().len() < settings && Instant::now() < end {
            thread::sleep(Duration::from_millis(10));
        }
        // SAFETY: проверка своего окна; уничтоженное даёт 0.
        let open = unsafe { IsWindowVisible(window as *mut _) } != 0;
        post(closing);
        open
    });
    let mut current = state();
    let log = applied.clone();
    let mut apply = |command: TrayCommand| {
        log.lock().unwrap().push(command.clone());
        match command {
            TrayCommand::ToggleAutostart => current.autostart = !current.autostart,
            TrayCommand::SetMicrophone(name) => current.microphone = name,
            TrayCommand::SetMemoryMode(mode) => current.memory_mode = mode,
            TrayCommand::SetLanguage(language) => current.language = language,
            _ => {}
        }
        current.clone()
    };
    let outcome = show_menu(
        null_mut(),
        &state(),
        MenuOrigin::Pointer,
        from_keyboard,
        &mut apply,
    );
    let open_after_keys = sender.join().unwrap();
    let applied = applied.lock().unwrap().clone();
    Run {
        outcome,
        applied,
        open_after_keys,
    }
}

#[test]
fn menu_is_driven_by_keyboard_and_returns_command() {
    // «Настройки» (5) → Enter → «Клавиша диктовки…» (1) → Enter: захват закрывает меню
    let run = drive(&[KEY_5, VK_RETURN, KEY_1, VK_RETURN], 0, &[]);
    assert_eq!(run.outcome.command, Some(TrayCommand::ChangeHotkey));
    let run = drive(&[KEY_5, VK_RETURN, KEY_2, VK_RETURN], 0, &[]);
    assert_eq!(run.outcome.command, Some(TrayCommand::ChangeMenuHotkey));
    // стрелками: вниз к «Микрофон», вправо — подменю, вниз — первый микрофон, Enter
    let run = drive(
        &[VK_DOWN, VK_RIGHT, VK_DOWN, VK_RETURN],
        1,
        &[VK_ESCAPE, VK_ESCAPE],
    );
    assert_eq!(
        run.applied,
        [TrayCommand::SetMicrophone(Some("Гарнитура".into()))]
    );
    assert!(run.open_after_keys, "выбор микрофона меню не закрывает");
    assert_eq!(run.outcome.command, None);
    // Esc закрывает без выбора
    let run = drive(&[VK_DOWN, VK_ESCAPE], 0, &[]);
    assert_eq!(run.outcome.command, None);
    assert_eq!(find("VoiceBridgeMenu"), 0, "окна меню уничтожены");
}

#[test]
fn digit_and_enter_apply_setting_and_menu_stays_open() {
    // «3» — «Запускать вместе с Windows»
    let run = drive(&[KEY_3, VK_RETURN], 1, &[VK_ESCAPE]);
    assert_eq!(run.applied, [TrayCommand::ToggleAutostart]);
    assert!(run.open_after_keys, "меню осталось открытым");
    assert_eq!(run.outcome.command, None);

    // в подменю так же: NumPad 1 — «Микрофон», Enter, «2» — первый микрофон, Enter
    let run = drive(
        &[VK_NUMPAD1, VK_RETURN, KEY_2, VK_RETURN],
        1,
        &[VK_ESCAPE, VK_ESCAPE],
    );
    assert_eq!(
        run.applied,
        [TrayCommand::SetMicrophone(Some("Гарнитура".into()))]
    );
    assert!(run.open_after_keys);
    assert_eq!(run.outcome.command, None);
    assert_eq!(find("VoiceBridgeMenu"), 0, "окна меню уничтожены");
}

#[test]
fn menu_opened_from_keyboard_at_the_pointer_highlights_item_one() {
    // значок без прямоугольника (скрытая область, ошибка) — меню у курсора, но пункт 1
    // подсвечен: два раза вниз — пункт 3 «Запускать вместе с Windows»
    let run = drive_opened(true, &[VK_DOWN, VK_DOWN, VK_RETURN], 1, &[VK_ESCAPE]);
    assert_eq!(run.applied, [TrayCommand::ToggleAutostart]);
    assert!(run.open_after_keys);
    assert_eq!(run.outcome.command, None);
    assert_eq!(find("VoiceBridgeMenu"), 0, "окна меню уничтожены");
}

#[test]
fn escape_in_submenu_goes_back_and_in_root_closes() {
    let run = drive(&[KEY_1, VK_RETURN, VK_ESCAPE], 0, &[VK_ESCAPE]);
    assert!(run.open_after_keys, "Esc в подменю меню не закрывает");
    assert!(run.applied.is_empty());
    assert_eq!(run.outcome.command, None);
    assert_eq!(find("VoiceBridgeMenu"), 0, "второй Esc закрыл меню");
}

/// Настоящий запрос к системе на своих же полях. Если Windows не отдаёт
/// тестовому окну передний план, проверять нечего.
#[test]
fn focused_control_of_own_window_is_recognised() {
    let _turn = foreground();
    let (class, edit, button) = (wide("STATIC"), wide("EDIT"), wide("BUTTON"));
    // SAFETY: системные классы, строки с нулём; окна свои и уничтожаются в конце.
    unsafe {
        let make = |class: &[u16], style: u32, parent| {
            CreateWindowExW(
                0,
                class.as_ptr(),
                null_mut(),
                style | WS_VISIBLE,
                10,
                10,
                200,
                100,
                parent,
                null_mut(),
                null_mut(),
                null_mut(),
            )
        };
        let top = make(&class, WS_POPUP, null_mut());
        SetForegroundWindow(top);
        for (name, child_class, style, expected) in [
            ("поле", &edit, 0, true),
            ("поле только для чтения", &edit, 0x0800, false),
            ("кнопка", &button, 0, false),
        ] {
            let child = make(child_class, WS_CHILD | style, top);
            SetFocus(child);
            pump(Duration::from_millis(100));
            if GetForegroundWindow() != top {
                eprintln!("тестовое окно не на переднем плане — пропуск");
                break;
            }
            let query = thread::spawn(has_text_target);
            while !query.is_finished() {
                pump(Duration::from_millis(10));
            }
            assert_eq!(query.join().unwrap(), expected, "{name}");
            DestroyWindow(child);
        }
        DestroyWindow(top);
    }
}
