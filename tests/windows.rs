//! Настоящие окна меню и индикатора: управляем только своими окнами (сообщения самим себе).

use std::ptr::null_mut;
use std::sync::{Arc, Mutex, MutexGuard, PoisonError};
use std::thread;
use std::time::{Duration, Instant};

use voice_bridge::config::MemoryMode;
use voice_bridge::inject::has_text_target;
use voice_bridge::overlay::{Overlay, OverlayState};
use voice_bridge::tray::{MenuOrigin, MenuOutcome, MenuState, TrayCommand, show_menu};
use windows_sys::Win32::Foundation::{POINT, RECT};
use windows_sys::Win32::System::Threading::GetCurrentProcessId;
use windows_sys::Win32::UI::Input::KeyboardAndMouse::{
    GetAsyncKeyState, SetFocus, VK_CONTROL, VK_DOWN, VK_ESCAPE, VK_LEFT, VK_LWIN, VK_MENU,
    VK_NUMPAD1, VK_RETURN, VK_RIGHT, VK_RWIN, VK_SHIFT,
};
use windows_sys::Win32::UI::WindowsAndMessaging::*;

/// Окна, которые берут передний план, по очереди: меню закрывается, потеряв его.
static FOREGROUND: Mutex<()> = Mutex::new(());

fn foreground() -> MutexGuard<'static, ()> {
    FOREGROUND.lock().unwrap_or_else(PoisonError::into_inner)
}

/// Удерживает курсор у левого верхнего угла меню: реальные WM_MOUSEMOVE не сбивают клавиши.
struct CursorRestore(Option<POINT>);

impl CursorRestore {
    fn at_safe_menu_origin() -> CursorRestore {
        CursorRestore::at(100, 100)
    }

    fn at(x: i32, y: i32) -> CursorRestore {
        let mut previous = POINT { x: 0, y: 0 };
        // SAFETY: указатель возвращается в прежнюю точку при уничтожении guard.
        let read = unsafe { GetCursorPos(&mut previous) };
        // прежняя точка неизвестна — при уничтожении курсор не трогаем
        let restore = CursorRestore((read != 0).then_some(previous));
        // курсор — удобство, а не условие: на заблокированном экране его не сдвинуть, и это
        // не повод ронять тест
        if read == 0 || unsafe { SetCursorPos(x, y) } == 0 {
            eprintln!("курсор не перемещён: меню открывается там, где он стоит");
        }
        restore
    }
}

impl Drop for CursorRestore {
    fn drop(&mut self) {
        // SAFETY: восстанавливаем экранную позицию, сохранённую при создании guard.
        if let Some(point) = self.0 {
            unsafe { SetCursorPos(point.x, point.y) };
        }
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

/// Принадлежит ли окно этому процессу: окно запущенного `voice-bridge.exe` того же класса
/// за своё приниматься не должно.
fn is_own(window: windows_sys::Win32::Foundation::HWND) -> bool {
    let mut process = 0;
    // SAFETY: запрос к живому или уже исчезнувшему окну безопасен.
    unsafe { GetWindowThreadProcessId(window, &mut process) };
    process == unsafe { GetCurrentProcessId() }
}

/// Видимое окно класса из этого процесса, иначе 0.
fn find(class: &str) -> isize {
    let class = wide(class);
    // SAFETY: строка с нулём на конце; перебираем окна, пока не найдём своё видимое.
    unsafe {
        let mut window = FindWindowW(class.as_ptr(), null_mut());
        while !window.is_null() {
            if is_own(window) && IsWindowVisible(window) != 0 {
                return window as isize;
            }
            window = FindWindowExW(null_mut(), window, class.as_ptr(), null_mut());
        }
    }
    0
}

/// Ждёт, пока выполнится условие, но не дольше `limit`; возвращает, выполнилось ли оно.
fn wait_until(limit: Duration, mut condition: impl FnMut() -> bool) -> bool {
    let end = Instant::now() + limit;
    loop {
        if condition() {
            return true;
        }
        if Instant::now() > end {
            return false;
        }
        thread::sleep(Duration::from_millis(5));
    }
}

/// Зажат ли сейчас Ctrl, Alt, Win или Shift.
fn modifier_held() -> bool {
    [VK_CONTROL, VK_MENU, VK_LWIN, VK_RWIN, VK_SHIFT]
        .into_iter()
        // SAFETY: простой запрос состояния клавиши.
        // младший бит — «нажималась с прошлого запроса»: короткое касание между опросами
        // не проскакивает
        .any(|key| unsafe { GetAsyncKeyState(key as i32) } as u16 & 0x8001 != 0)
}

/// Меню читает Ctrl/Alt/Win/Shift у системы и с ними цифры не выбирает: зажатый модификатор
/// (пользователь за машиной) ждём недолго, иначе тест честно говорит о причине.
fn require_no_modifiers() {
    assert!(
        wait_until(Duration::from_secs(5), || !modifier_held()),
        "зажат Ctrl, Alt, Win или Shift: отпустите его на время теста меню"
    );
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
        ignore_until_reboot: false,
        ignored_apps: 0,
    }
}

const KEY_1: u16 = 0x31;
const KEY_2: u16 = 0x32;
const KEY_3: u16 = 0x33;
const KEY_5: u16 = 0x35;

/// Чем кончился прогон меню.
struct Run {
    outcome: MenuOutcome,
    /// Меню само не закрылось за срок: отправитель закрыл его Esc, чтобы тест не завис.
    forced_close: bool,
    /// Пока шли клавиши, пользователь зажимал Ctrl, Alt, Win или Shift: меню читает их у системы
    /// и цифры с ними не выбирает, так что прогон ничего не доказывает.
    disturbed: bool,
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

/// Сколько меню может оставаться открытым после всех клавиш, прежде чем его закроют силой.
const CLOSE_LIMIT: Duration = Duration::from_secs(3);

/// То же, что [`drive`], но меню открыто с клавиатуры (`from_keyboard`).
fn drive_opened(
    from_keyboard: bool,
    keys: &'static [u16],
    settings: usize,
    closing: &'static [u16],
) -> Run {
    // Модификатор, зажатый пользователем посреди прогона, меню видит у системы: прогон не
    // считается. Повторяем и говорим об этом вслух; проверки не ослаблены.
    const ATTEMPTS: usize = 5;
    for attempt in 1..=ATTEMPTS {
        let run = drive_once(from_keyboard, keys, settings, closing);
        if !run.disturbed {
            assert!(
                !run.forced_close,
                "меню не закрылось само за {} с после клавиш {keys:?} и закрыто Esc",
                CLOSE_LIMIT.as_secs()
            );
            return run;
        }
        eprintln!(
            "прогон {attempt}/{ATTEMPTS}: во время клавиш был зажат Ctrl, Alt, Win или Shift, повтор"
        );
    }
    panic!(
        "за {ATTEMPTS} прогонов Ctrl, Alt, Win или Shift был зажат во время клавиш: отпустите их на время теста меню"
    );
}

fn drive_once(
    from_keyboard: bool,
    keys: &'static [u16],
    settings: usize,
    closing: &'static [u16],
) -> Run {
    let _turn = foreground();
    require_no_modifiers();
    let _cursor = CursorRestore::at_safe_menu_origin();
    let applied = Arc::new(Mutex::new(Vec::new()));
    let seen = applied.clone();
    let sender = thread::spawn(move || {
        let window = wait_for("VoiceBridgeMenu");
        assert_ne!(window, 0, "окно меню не появилось");
        // `take_foreground` может послать синтетический Alt; даём его отпусканию
        // попасть в очередь, прежде чем адресно отправлять WM_KEYDOWN теста.
        thread::sleep(Duration::from_millis(100));
        let post = |keys: &[u16]| {
            // очередь сообщений сохраняет порядок: пауз между клавишами не нужно
            for &key in keys {
                post_key(window, key, 0);
            }
        };
        let mut disturbed = modifier_held();
        post(keys);
        wait_until(Duration::from_secs(5), || {
            disturbed |= modifier_held();
            seen.lock().unwrap().len() >= settings
        });
        // После применения настройки меню перестраивается в том же проходе цикла; отправленное
        // (не отложенное) сообщение окно разбирает, только вернувшись к ожиданию, то есть
        // когда перестройка уже закончилась.
        // SAFETY: сообщение без указателей своему окну; уничтоженное не отвечает.
        unsafe { SendMessageW(window as *mut _, WM_NULL, 0, 0) };
        // Закрывшие меню клавиши исчезают окном быстро; открытым оно остаётся весь срок.
        let open = !wait_until(Duration::from_millis(300), || {
            disturbed |= modifier_held();
            // SAFETY: проверка своего окна; уничтоженное даёт 0.
            let visible = unsafe { IsWindowVisible(window as *mut _) };
            visible == 0
        });
        post(closing);
        // Меню, которое клавиши не закрыли (цифры с зажатым модификатором ничего не выбирают),
        // закрывается Esc: цикл меню не ждёт без срока. Esc модификатор не мешает.
        let mut forced_close = false;
        let end = Instant::now() + CLOSE_LIMIT;
        let hidden = |window: isize| unsafe { IsWindowVisible(window as *mut _) } == 0;
        while !wait_until(Duration::from_millis(100), || {
            disturbed |= modifier_held();
            hidden(window)
        }) {
            if Instant::now() > end + CLOSE_LIMIT {
                break;
            }
            if Instant::now() > end {
                forced_close = true;
                post_key(window, VK_ESCAPE, 0);
                post_key(window, VK_ESCAPE, 0);
            }
        }
        (open, disturbed, forced_close)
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
    let (open_after_keys, disturbed, forced_close) = sender.join().unwrap();
    let applied = applied.lock().unwrap().clone();
    Run {
        outcome,
        forced_close,
        disturbed,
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
fn repeated_digit_works_as_enter_in_both_levels_and_menu_stays_open() {
    // «3», «3» — «Запускать вместе с Windows»; «1», «1» — открыть «Микрофон»,
    // в подменю «2», «2» — второй пункт, первый из них только подсвечивает
    let run = drive(
        &[KEY_3, KEY_3, KEY_1, KEY_1, KEY_2, KEY_2],
        2,
        &[VK_ESCAPE, VK_ESCAPE],
    );
    assert_eq!(
        run.applied,
        [
            TrayCommand::ToggleAutostart,
            TrayCommand::SetMicrophone(Some("Гарнитура".into()))
        ]
    );
    assert!(run.open_after_keys, "меню осталось открытым");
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

/// Видимые окна меню: корень и, если открыто, подменю (у него `WS_EX_NOACTIVATE`).
fn menu_windows() -> (Option<RECT>, Option<RECT>) {
    let class = wide("VoiceBridgeMenu");
    let (mut root, mut sub) = (None, None);
    // SAFETY: строка с нулём на конце; перебор окон своего процесса.
    unsafe {
        let mut window = FindWindowW(class.as_ptr(), null_mut());
        while !window.is_null() {
            if is_own(window) && IsWindowVisible(window) != 0 {
                let mut rect: RECT = std::mem::zeroed();
                GetWindowRect(window, &mut rect);
                if GetWindowLongW(window, GWL_EXSTYLE) as u32 & WS_EX_NOACTIVATE != 0 {
                    sub = Some(rect);
                } else {
                    root = Some(rect);
                }
            }
            window = FindWindowExW(null_mut(), window, class.as_ptr(), null_mut());
        }
    }
    (root, sub)
}

/// Ждёт, пока видимость подменю станет `want`, и возвращает окна в этот момент.
fn wait_sub(want: bool) -> (Option<RECT>, Option<RECT>) {
    let end = Instant::now() + Duration::from_secs(3);
    loop {
        let windows = menu_windows();
        if windows.1.is_some() == want || Instant::now() > end {
            return windows;
        }
        thread::sleep(Duration::from_millis(10));
    }
}

fn post_key(window: isize, key: u16, lparam: isize) {
    // SAFETY: сообщение окну меню своего процесса.
    unsafe { PostMessageW(window as *mut _, WM_KEYDOWN, key as usize, lparam) };
}

/// Меню у правого края экрана (влево от курсора), подменю — слева от корня.
struct LeftMenu {
    opened: (Option<RECT>, Option<RECT>),
    after_right: Option<RECT>,
    outcome: MenuOutcome,
    applied: Vec<TrayCommand>,
}

/// Открывает меню у правого края, нажимает `keys` (после каждой — `pause`) и снимает окна;
/// затем → и снова снимает окна. `widen`: выбор микрофона возвращает состояние с очень длинным
/// именем устройства — подменю шире.
fn drive_at_right_edge(keys: &'static [u16], widen: bool) -> Option<LeftMenu> {
    let _turn = foreground();
    require_no_modifiers();
    // SAFETY: простой запрос размера экрана.
    let screen = unsafe { GetSystemMetrics(SM_CXSCREEN) };
    if screen < 1000 {
        eprintln!("экран уже 1000 px — подменю слева не поместится, пропуск");
        return None;
    }
    let _cursor = CursorRestore::at(screen - 60, 200);
    let applied = Arc::new(Mutex::new(Vec::new()));
    let seen = applied.clone();
    let sender = thread::spawn(move || {
        let window = wait_for("VoiceBridgeMenu");
        assert_ne!(window, 0, "окно меню не появилось");
        for &key in keys {
            post_key(window, key, 0);
        }
        let opened = wait_sub(true);
        if widen {
            // применение настройки и перестройка: ждём применения, затем барьер — окно
            // вернулось к ожиданию сообщений
            wait_until(Duration::from_secs(5), || !seen.lock().unwrap().is_empty());
            // SAFETY: сообщение без указателей своему окну.
            unsafe { SendMessageW(window as *mut _, WM_NULL, 0, 0) };
        }
        let opened = if widen { menu_windows() } else { opened };
        post_key(window, VK_RIGHT, 0);
        let after_right = wait_sub(false).1;
        post_key(window, VK_ESCAPE, 0);
        post_key(window, VK_ESCAPE, 0);
        (opened, after_right)
    });
    let log = applied.clone();
    let mut apply = |command: TrayCommand| {
        log.lock().unwrap().push(command.clone());
        let mut next = state();
        if widen {
            next.devices =
                vec!["Очень длинное название микрофона для проверки ширины подменю".into()];
        }
        if let TrayCommand::SetMicrophone(name) = command {
            next.microphone = name;
        }
        next
    };
    let outcome = show_menu(null_mut(), &state(), MenuOrigin::Pointer, false, &mut apply);
    let (opened, after_right) = sender.join().unwrap();
    let applied = applied.lock().unwrap().clone();
    Some(LeftMenu {
        opened,
        after_right,
        outcome,
        applied,
    })
}

#[test]
fn submenu_opens_left_of_root_with_left_arrow_and_right_arrow_closes_it() {
    // вниз — «Микрофон», ← — подменю
    let Some(run) = drive_at_right_edge(&[VK_DOWN, VK_LEFT], false) else {
        return;
    };
    let (root, sub) = run.opened;
    let (root, sub) = (
        root.expect("корень открыт"),
        sub.expect("подменю открыто ←"),
    );
    assert!(
        sub.left < root.left,
        "подменю левее корня: {} против {}",
        sub.left,
        root.left
    );
    assert!(
        sub.right <= root.right,
        "подменю не уходит вправо: {} против {}",
        sub.right,
        root.right
    );
    assert!(run.after_right.is_none(), "→ закрыло подменю");
    assert_eq!(run.outcome.command, None);
    assert_eq!(find("VoiceBridgeMenu"), 0, "окна меню уничтожены");
}

#[test]
fn submenu_side_survives_a_rebuild_that_changes_its_width() {
    // ← открывает «Микрофон», вниз — «Гарнитура», Enter применяет выбор
    let Some(run) = drive_at_right_edge(&[VK_DOWN, VK_LEFT, VK_DOWN, VK_RETURN], true) else {
        return;
    };
    assert_eq!(
        run.applied,
        [TrayCommand::SetMicrophone(Some("Гарнитура".into()))]
    );
    let (root, sub) = run.opened;
    let (root, sub) = (root.unwrap(), sub.expect("подменю осталось открытым"));
    assert!(
        sub.left < root.left,
        "после перестройки подменю слева: {} против {}",
        sub.left,
        root.left
    );
    assert!(sub.right <= root.right);
}

#[test]
fn held_enter_does_not_toggle_the_item_again() {
    let _turn = foreground();
    require_no_modifiers();
    let _cursor = CursorRestore::at_safe_menu_origin();
    let sender = thread::spawn(|| {
        let window = wait_for("VoiceBridgeMenu");
        assert_ne!(window, 0, "окно меню не появилось");
        post_key(window, KEY_3, 0);
        // бит 30 lParam — автоповтор зажатой клавиши
        post_key(window, VK_RETURN, 1 << 30);
        post_key(window, VK_RETURN, 1 << 30);
        post_key(window, VK_ESCAPE, 0);
    });
    let mut applied = Vec::new();
    let mut apply = |command: TrayCommand| {
        applied.push(command);
        state()
    };
    let outcome = show_menu(null_mut(), &state(), MenuOrigin::Pointer, false, &mut apply);
    sender.join().unwrap();
    assert!(
        applied.is_empty(),
        "автоповтор переключил пункт: {applied:?}"
    );
    assert_eq!(outcome.command, None);
}
