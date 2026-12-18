//! Оркестровка: окно приложения, значок, полоска, запись и нить распознавания.

pub mod policy;
mod worker;

use std::cell::{Cell, RefCell};
use std::env;
use std::path::PathBuf;
use std::process::ExitCode;
use std::ptr::{null, null_mut};
use std::sync::atomic::{AtomicBool, AtomicUsize, Ordering};
use std::sync::mpsc::{self, Receiver, Sender};
use std::sync::{Arc, Mutex, PoisonError};
use std::thread;
use std::time::{Duration, Instant};

use windows_sys::Win32::Foundation::{
    ERROR_ALREADY_EXISTS, GetLastError, HWND, LPARAM, LRESULT, WPARAM,
};
use windows_sys::Win32::System::LibraryLoader::GetModuleHandleW;
use windows_sys::Win32::System::Threading::CreateMutexW;
use windows_sys::Win32::UI::HiDpi::{
    DPI_AWARENESS_CONTEXT_PER_MONITOR_AWARE_V2, SetProcessDpiAwarenessContext,
};
use windows_sys::Win32::UI::WindowsAndMessaging::*;

use crate::audio::{self, Recorder};
use crate::autostart;
use crate::config::{Hotkey, Settings};
use crate::hook::{Hook, HookEvent};
use crate::hotkey::{CaptureOutcome, conflicts};
use crate::ignore::{self, Rules};
use crate::lang::{self, tr};
use crate::overlay::{Overlay, OverlayState};
use crate::tray::{self, IconEvent, IconEvents, MenuOrigin, MenuState, Tray, TrayCommand, WM_TRAY};
use worker::{Job, Report, Worker};

const TITLE: &str = "Voice Bridge";
const CLASS: &str = "VoiceBridgeApp";
const MUTEX: &str = "VoiceBridge.SingleInstance";

/// В очереди приложения появилось событие от хука или нити распознавания.
const WM_EVENT: u32 = WM_APP + 2;
/// Нажата клавиша меню: открыть меню вне заимствования приложения или закрыть открытое.
const WM_MENU_KEY: u32 = WM_APP + 3;

const TIMER_LEVEL: usize = 1;
const TIMER_MESSAGE: usize = 2;
const TIMER_LIMIT: usize = 3;

const LEVEL_PERIOD: u32 = 50;
const MESSAGE_TIME: u32 = 3000;
const SHORT_MESSAGE_TIME: u32 = 1800;
/// Запись короче этого не распознаётся.
const MIN_RECORDING: Duration = Duration::from_millis(300);

enum Event {
    Hook(HookEvent),
    Worker(Report),
}

/// Какую клавишу сейчас назначают.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum Capturing {
    Dictation,
    Menu,
}

struct Recording {
    recorder: Recorder,
    started: Instant,
    /// Индикатор показан: для сочетания из одних модификаторов он ждёт порога удержания.
    shown: bool,
    /// Выбранный микрофон заменён системным: сказать об этом, когда покажем индикатор.
    fell_back: bool,
}

struct App {
    window: HWND,
    settings: Settings,
    settings_path: PathBuf,
    /// Временное игнорирование, сохранённое в volatile-ключе Windows.
    ignore_until_reboot: bool,
    /// Список микрофонов, обновляется в фоне: меню не должно ждать перечисления.
    devices: Arc<Mutex<Vec<String>>>,
    tray: Tray,
    overlay: Overlay,
    hook: Hook,
    jobs: Sender<Job>,
    events: Receiver<Event>,
    model_ready: Arc<AtomicBool>,
    /// Сколько записей начато: печатающая нить по нему узнаёт, что говорят дальше.
    recordings: Arc<AtomicUsize>,
    /// Идёт ли запись прямо сейчас (для печатающей нити).
    recording_now: Arc<AtomicBool>,
    recording: Option<Recording>,
    /// Записи, отданные на распознавание и ещё не обработанные.
    pending: usize,
    capturing: Option<Capturing>,
    message: Option<String>,
    /// Сообщение, пришедшее посреди записи: ждёт её конца.
    deferred: policy::Deferred,
    /// Ошибка загрузки модели, о которой уже сообщили.
    load_error: policy::RepeatedError,
    /// Где и когда меню закрыли щелчком мимо: если щелчок пришёлся на значок, оболочка
    /// тут же сообщит о нём, и меню не должно открыться снова.
    closed_by_click: Option<((i32, i32), Instant)>,
}

thread_local! {
    static APP: RefCell<Option<App>> = const { RefCell::new(None) };
}

fn wide(text: &str) -> Vec<u16> {
    text.encode_utf16().chain([0]).collect()
}

fn with_app<R>(f: impl FnOnce(&mut App) -> R) -> Option<R> {
    APP.with(|cell| cell.try_borrow_mut().ok()?.as_mut().map(f))
}

impl App {
    fn ignore_rules(&self) -> Rules {
        Rules {
            until_reboot: self.ignore_until_reboot,
            apps: self.settings.ignored_apps.clone(),
        }
    }

    fn timer(&self, id: usize, milliseconds: u32) {
        // SAFETY: таймер своего окна без процедуры.
        unsafe { SetTimer(self.window, id, milliseconds, None) };
    }

    fn kill_timer(&self, id: usize) {
        // SAFETY: отсутствующий таймер — не ошибка.
        unsafe { KillTimer(self.window, id) };
    }

    fn say(&mut self, text: impl Into<String>, milliseconds: u32) {
        self.message = Some(text.into());
        self.timer(TIMER_MESSAGE, milliseconds);
        self.refresh();
    }

    /// Полоска показывает самое важное из происходящего.
    fn refresh(&self) {
        let state = if let Some(target) = self.capturing {
            match target {
                Capturing::Dictation => OverlayState::Capture,
                Capturing::Menu => OverlayState::CaptureMenu,
            }
        } else if let Some(message) = &self.message {
            OverlayState::Message(message.clone())
        } else if let Some(recording) = self.recording.as_ref().filter(|r| r.shown) {
            OverlayState::Recording {
                level: recording.recorder.level(),
            }
        } else if self.pending == 0 {
            OverlayState::Hidden
        } else if self.model_ready.load(Ordering::Relaxed) {
            OverlayState::Processing
        } else {
            OverlayState::Loading
        };
        self.overlay.show(state);
    }

    /// `show` — сразу показать индикатор; иначе запись идёт тихо до [`App::reveal`].
    fn start_recording(&mut self, show: bool) {
        if self.recording.is_some() {
            return;
        }
        match Recorder::start(self.settings.microphone.as_deref()) {
            Ok(recorder) => {
                let fell_back = recorder.fell_back();
                self.recordings.fetch_add(1, Ordering::Relaxed);
                self.recording_now.store(true, Ordering::Relaxed);
                self.recording = Some(Recording {
                    recorder,
                    started: Instant::now(),
                    shown: false,
                    fell_back,
                });
                self.timer(TIMER_LEVEL, LEVEL_PERIOD);
                self.timer(TIMER_LIMIT, audio::MAX_SECONDS as u32 * 1000);
                if show {
                    self.reveal();
                }
            }
            Err(error) => {
                self.hook.reset();
                self.say(error.to_string(), MESSAGE_TIME);
            }
        }
    }

    /// Запись удержана: индикатор и загрузка модели, пока пользователь говорит.
    fn reveal(&mut self) {
        let Some(recording) = self.recording.as_mut() else {
            return;
        };
        if recording.shown {
            return;
        }
        recording.shown = true;
        let fell_back = recording.fell_back;
        self.message = None;
        let _ = self.jobs.send(Job::Load);
        if fell_back {
            self.say(
                tr(
                    "Выбранный микрофон отключён — пишу с системного",
                    "The selected microphone is disconnected — using the system one",
                ),
                SHORT_MESSAGE_TIME,
            );
        } else {
            self.refresh();
        }
    }

    fn end_recording(&mut self) -> Option<Recording> {
        self.kill_timer(TIMER_LEVEL);
        self.kill_timer(TIMER_LIMIT);
        self.recording_now.store(false, Ordering::Relaxed);
        self.recording.take()
    }

    fn stop_recording(&mut self) {
        let Some(recording) = self.end_recording() else {
            return;
        };
        let long_enough = recording.started.elapsed() >= MIN_RECORDING;
        let samples = recording.recorder.finish();
        if long_enough && audio::has_sound(&samples) {
            let job = Job::Transcribe {
                samples,
                hotkey: self.settings.hotkey.0.clone(),
                recordings: self.recordings.load(Ordering::Relaxed),
            };
            if self.jobs.send(job).is_ok() {
                self.pending += 1;
            } else {
                self.say(
                    tr("Распознавание недоступно", "Recognition is unavailable"),
                    MESSAGE_TIME,
                );
                return;
            }
        }
        self.refresh();
        self.show_deferred();
    }

    /// Сообщение, дожидавшееся конца записи.
    fn show_deferred(&mut self) {
        if let Some(message) = self.deferred.take() {
            self.say(message, MESSAGE_TIME);
        }
    }

    fn cancel_recording(&mut self) {
        // удаление записи закрывает микрофон
        if let Some(recording) = self.end_recording() {
            // тихая отмена (RCtrl+C) не трогает сообщение, которого никто и не вытеснял
            if recording.shown {
                self.message = None;
            }
            self.refresh();
            self.show_deferred();
        }
    }

    fn on_hook(&mut self, event: HookEvent) {
        match event {
            HookEvent::Start => self.start_recording(true),
            HookEvent::Record => self.start_recording(false),
            HookEvent::Reveal => self.reveal(),
            HookEvent::Stop => self.stop_recording(),
            HookEvent::Cancel => self.cancel_recording(),
            HookEvent::CaptureHeld(held) => {
                if self.capturing.is_some() {
                    self.overlay.set_held(&held);
                }
            }
            HookEvent::Captured(outcome) => {
                let target = self.capturing.take();
                match (target, outcome) {
                    (Some(Capturing::Dictation), CaptureOutcome::Assigned(hotkey)) => {
                        self.assign_hotkey(hotkey)
                    }
                    (Some(Capturing::Menu), CaptureOutcome::Assigned(hotkey)) => {
                        self.assign_menu_hotkey(Some(hotkey))
                    }
                    (Some(Capturing::Menu), CaptureOutcome::Cleared) => {
                        self.assign_menu_hotkey(None)
                    }
                    _ => self.refresh(),
                }
            }
            HookEvent::MenuHotkey => {
                // меню открывается вне заимствования приложения
                // SAFETY: своё окно, сообщение без указателей.
                unsafe { PostMessageW(self.window, WM_MENU_KEY, 0, 0) };
            }
        }
    }

    fn assign_hotkey(&mut self, hotkey: Hotkey) {
        if let Some(text) = conflict_message(Capturing::Dictation, &hotkey, &self.settings) {
            self.say(text, MESSAGE_TIME);
            return;
        }
        let name = hotkey.to_string();
        self.settings.hotkey = hotkey.clone();
        self.hook.set_hotkey(hotkey);
        self.say(
            format!("{}: {name}", tr("Клавиша диктовки", "Dictation key")),
            MESSAGE_TIME,
        );
        self.save();
    }

    /// `None` — назначение снято.
    fn assign_menu_hotkey(&mut self, hotkey: Option<Hotkey>) {
        if let Some(text) = hotkey
            .as_ref()
            .and_then(|h| conflict_message(Capturing::Menu, h, &self.settings))
        {
            self.say(text, MESSAGE_TIME);
            return;
        }
        let text = match &hotkey {
            Some(hotkey) => format!("{}: {hotkey}", tr("Клавиша меню", "Menu key")),
            None => tr("Клавиша меню не задана", "Menu key not set").to_string(),
        };
        self.settings.menu_hotkey = hotkey.clone();
        self.hook.set_menu_hotkey(hotkey);
        self.say(text, MESSAGE_TIME);
        self.save();
    }

    fn on_report(&mut self, report: Report) {
        match report {
            Report::Loaded => {
                self.load_error.clear();
                self.tray.set_error(false);
                self.refresh();
            }
            Report::LoadFailed(error) => {
                self.tray.set_error(true);
                // каждое нажатие просит модель снова: об одной и той же ошибке — один раз
                if self.load_error.is_new(&error) {
                    self.tray.notify(TITLE, &error);
                }
            }
            Report::Done(message) => {
                self.pending = self.pending.saturating_sub(1);
                match message {
                    Some(message) => {
                        // индикатор идущей записи сообщением не вытесняется
                        if let Some(message) =
                            self.deferred.offer(message, self.recording.is_some())
                        {
                            self.say(message, MESSAGE_TIME);
                        } else {
                            self.refresh();
                        }
                    }
                    None => self.refresh(),
                }
            }
        }
    }

    fn on_timer(&mut self, id: usize) {
        match id {
            TIMER_LEVEL => {
                if self.recording.as_ref().is_some_and(|r| r.recorder.failed()) {
                    // микрофон отключили: что успели записать — распознаём, запись закончена
                    self.hook.reset();
                    self.stop_recording();
                    self.say(
                        tr("Микрофон отключён", "Microphone disconnected"),
                        MESSAGE_TIME,
                    );
                } else {
                    self.refresh();
                }
            }
            TIMER_MESSAGE => {
                self.kill_timer(TIMER_MESSAGE);
                self.message = None;
                self.refresh();
            }
            TIMER_LIMIT => {
                self.hook.reset();
                self.stop_recording();
            }
            _ => {}
        }
    }

    fn save(&mut self) {
        if let Err(error) = self.settings.save(&self.settings_path) {
            self.say(
                format!(
                    "{}: {error}",
                    tr("Настройки не сохранены", "Settings not saved")
                ),
                MESSAGE_TIME,
            );
        }
    }

    fn on_command(&mut self, command: TrayCommand) {
        match command {
            TrayCommand::ChangeHotkey => {
                self.cancel_recording();
                self.capturing = Some(Capturing::Dictation);
                self.hook.start_capture();
                self.refresh();
            }
            TrayCommand::ChangeMenuHotkey => {
                self.cancel_recording();
                self.capturing = Some(Capturing::Menu);
                self.hook.start_menu_capture();
                self.refresh();
            }
            TrayCommand::ToggleAutostart => {
                if let Err(error) = autostart::set(!autostart::is_enabled()) {
                    self.say(
                        format!(
                            "{}: {error}",
                            tr("Автозапуск не изменён", "Autostart not changed")
                        ),
                        MESSAGE_TIME,
                    );
                }
            }
            TrayCommand::ToggleIgnoreHotkey => {
                let desired = !self.ignore_until_reboot;
                match ignore::set_until_reboot(desired) {
                    Ok(()) => {
                        self.ignore_until_reboot = desired;
                        self.hook.set_ignore(self.ignore_rules());
                    }
                    Err(error) => self.say(
                        format!(
                            "{}: {error}",
                            tr("Игнорирование не изменено", "Ignoring not changed")
                        ),
                        MESSAGE_TIME,
                    ),
                }
            }
            TrayCommand::OpenIgnoredApps => {}
            TrayCommand::SetMemoryMode(mode) => {
                self.settings.memory_mode = mode;
                let _ = self.jobs.send(Job::SetMemoryMode(mode));
                self.save();
            }
            TrayCommand::SetMicrophone(microphone) => {
                self.settings.microphone = microphone;
                self.save();
            }
            TrayCommand::SetLanguage(language) => {
                lang::set(language);
                self.settings.language = language;
                self.message = None;
                self.tray.update();
                self.refresh();
                self.save();
            }
            TrayCommand::Exit => {
                self.cancel_recording();
                // SAFETY: своё окно.
                unsafe { PostMessageW(self.window, WM_CLOSE, 0, 0) };
            }
        }
    }
}

/// Чем занята клавиша, которую назначают как `target`; `None` — свободна.
fn conflict_message(target: Capturing, hotkey: &Hotkey, settings: &Settings) -> Option<String> {
    let taken = match target {
        Capturing::Menu => conflicts(hotkey, &settings.hotkey).then(|| {
            tr(
                "Эта клавиша уже занята диктовкой",
                "This key is already used for dictation",
            )
        }),
        Capturing::Dictation => settings
            .menu_hotkey
            .as_ref()
            .is_some_and(|menu| conflicts(hotkey, menu))
            .then(|| {
                tr(
                    "Эта клавиша уже занята клавишей меню",
                    "This key is already used as the menu key",
                )
            }),
    };
    taken.map(str::to_string)
}

/// Обновляет список микрофонов в фоне, чтобы открытие меню не ждало WASAPI.
fn refresh_devices(devices: Arc<Mutex<Vec<String>>>) {
    let list = audio::list_devices();
    *devices.lock().unwrap_or_else(PoisonError::into_inner) = list;
}

/// Что показать в меню сейчас. Список микрофонов передаётся: в открытом меню он не меняется.
fn menu_state(app: &App, devices: Vec<String>) -> MenuState {
    MenuState {
        hotkey: app.settings.hotkey.to_string(),
        menu_hotkey: app.settings.menu_hotkey.as_ref().map(ToString::to_string),
        // галочка — из реестра, где автозапуск и хранится
        autostart: autostart::is_enabled(),
        memory_mode: app.settings.memory_mode,
        microphone: app.settings.microphone.clone(),
        devices,
        language: app.settings.language,
        ignore_until_reboot: app.ignore_until_reboot,
        ignored_apps: app.settings.ignored_apps.len(),
    }
}

thread_local! {
    /// Меню открыто: его модальный цикл идёт внутри обработчика окна приложения.
    static MENU_OPEN: Cell<bool> = const { Cell::new(false) };
    /// Разбор сообщений значка: помнит, была ли перед `WM_CONTEXTMENU` правая кнопка мыши.
    static ICON_EVENTS: RefCell<IconEvents> = RefCell::new(IconEvents::default());
}

/// Меню с клавиатуры (клавиша меню, Win+B → Enter, Shift+F10 на значке): у значка,
/// иначе у курсора; подсветка пункта 1 от места не зависит.
fn icon_origin() -> MenuOrigin {
    with_app(|app| app.tray.icon_rect())
        .flatten()
        .map_or(MenuOrigin::Pointer, MenuOrigin::Icon)
}

/// Щелчок по значку — тот же, что только что закрыл меню.
fn closing_click() -> bool {
    with_app(|app| {
        let Some((point, when)) = app.closed_by_click.take() else {
            return false;
        };
        app.tray
            .icon_rect()
            .is_some_and(|icon| tray::reopen_is_ignored(point, when.elapsed(), icon))
    })
    .unwrap_or(false)
}

/// Каталог строится и окно открывается вне заимствования `App`.
fn open_ignored_apps() {
    let Some(selected) = with_app(|app| app.settings.ignored_apps.clone()) else {
        return;
    };
    let programs = ignore::catalog();
    let picked = tray::pick_ignored_apps(&programs, &selected);
    if picked != selected {
        with_app(|app| {
            app.settings.ignored_apps = picked;
            app.hook.set_ignore(app.ignore_rules());
            app.save();
        });
    }
}

/// Меню открывается вне заимствования: пока оно открыто, окно получает сообщения.
fn open_menu(window: HWND, origin: MenuOrigin, from_keyboard: bool) {
    if MENU_OPEN.replace(true) {
        return;
    }
    let prepared = with_app(|app| {
        let devices = app
            .devices
            .lock()
            .unwrap_or_else(PoisonError::into_inner)
            .clone();
        (menu_state(app, devices), app.devices.clone())
    });
    if let Some((state, devices)) = prepared {
        // список обновится к следующему открытию, а меню появится сразу
        thread::spawn(move || refresh_devices(devices));
        let mut last = state.clone();
        // настройка применяется сразу тем же путём, а меню показывает новое состояние
        let mut apply = |command: TrayCommand| {
            let listed = last.devices.clone();
            if let Some(fresh) = with_app(|app| {
                app.on_command(command);
                menu_state(app, listed)
            }) {
                last = fresh;
            }
            last.clone()
        };
        let outcome = tray::show_menu(window, &state, origin, from_keyboard, &mut apply);
        let mut open_apps = false;
        with_app(|app| {
            app.closed_by_click = outcome.closed_by_click_at.map(|p| (p, Instant::now()));
            if let Some(command) = outcome.command {
                if command == TrayCommand::OpenIgnoredApps {
                    open_apps = true;
                } else {
                    app.on_command(command);
                }
            }
        });
        if open_apps {
            open_ignored_apps();
        }
        MENU_OPEN.set(false);
        return;
    }
    MENU_OPEN.set(false);
}

unsafe extern "system" fn window_proc(
    window: HWND,
    message: u32,
    wparam: WPARAM,
    lparam: LPARAM,
) -> LRESULT {
    thread_local! {
        static TASKBAR_CREATED: u32 =
            // SAFETY: строка с нулём на конце.
            unsafe { RegisterWindowMessageW(wide("TaskbarCreated").as_ptr()) };
    }
    match message {
        WM_TRAY => match ICON_EVENTS.with_borrow_mut(|events| events.read(lparam)) {
            // щелчок, закрывший меню, не открывает его снова
            Some(IconEvent::Click) if !MENU_OPEN.get() && !closing_click() => {
                open_menu(window, MenuOrigin::Pointer, false)
            }
            Some(IconEvent::Keyboard) if !MENU_OPEN.get() => open_menu(window, icon_origin(), true),
            _ => {}
        },
        WM_MENU_KEY => {
            if MENU_OPEN.get() {
                tray::close_open_menu();
            } else {
                open_menu(window, icon_origin(), true);
            }
        }
        WM_EVENT => {
            with_app(|app| {
                while let Ok(event) = app.events.try_recv() {
                    match event {
                        Event::Hook(event) => app.on_hook(event),
                        Event::Worker(report) => app.on_report(report),
                    }
                }
            });
        }
        WM_TIMER => {
            with_app(|app| app.on_timer(wparam));
        }
        WM_CLOSE => {
            // SAFETY: своё окно.
            unsafe { DestroyWindow(window) };
        }
        WM_DESTROY => {
            with_app(|app| {
                drop(app.end_recording());
                app.tray.remove();
            });
            // SAFETY: без указателей.
            unsafe { PostQuitMessage(0) };
        }
        _ if message == TASKBAR_CREATED.with(|&m| m) => {
            with_app(|app| app.tray.add());
        }
        // SAFETY: остальное обрабатывает система.
        _ => return unsafe { DefWindowProcW(window, message, wparam, lparam) },
    }
    0
}

fn create_window() -> Option<HWND> {
    let class = wide(CLASS);
    let title = wide(TITLE);
    // SAFETY: строки с нулём; процедура окна подходит по сигнатуре.
    unsafe {
        let instance = GetModuleHandleW(null());
        let mut wc: WNDCLASSW = std::mem::zeroed();
        wc.lpfnWndProc = Some(window_proc);
        wc.hInstance = instance;
        wc.lpszClassName = class.as_ptr();
        RegisterClassW(&wc);
        // скрытое, но верхнего уровня: иначе не придёт TaskbarCreated
        let window = CreateWindowExW(
            WS_EX_TOOLWINDOW,
            class.as_ptr(),
            title.as_ptr(),
            WS_POPUP,
            0,
            0,
            0,
            0,
            null_mut(),
            null_mut(),
            instance,
            null(),
        );
        (!window.is_null()).then_some(window)
    }
}

/// Без окна и значка сообщить об ошибке больше нечем.
fn fatal(text: &str) -> ExitCode {
    let (text, title) = (wide(text), wide(TITLE));
    // SAFETY: строки с нулём на конце.
    unsafe { MessageBoxW(null_mut(), text.as_ptr(), title.as_ptr(), MB_ICONERROR) };
    ExitCode::FAILURE
}

/// Работает, пока пользователь не выберет «Выход».
pub fn run() -> ExitCode {
    let mutex_name = wide(MUTEX);
    // SAFETY: имя с нулём на конце; дескриптор мьютекса живёт до конца процесса.
    unsafe {
        let mutex = CreateMutexW(null(), 0, mutex_name.as_ptr());
        if mutex.is_null() || GetLastError() == ERROR_ALREADY_EXISTS {
            return ExitCode::SUCCESS;
        }
        SetProcessDpiAwarenessContext(DPI_AWARENESS_CONTEXT_PER_MONITOR_AWARE_V2);
    }
    // все пути — от exe, не от текущего каталога
    let Some(home) = env::current_exe()
        .ok()
        .and_then(|exe| exe.parent().map(PathBuf::from))
    else {
        return fatal("Не определена папка программы / Program folder not found");
    };
    let settings_path = home.join("settings.json");
    let first_run = !settings_path.exists();
    let settings = Settings::load(&settings_path);
    let ignore_until_reboot = ignore::until_reboot();
    lang::set(settings.language);

    let Some(window) = create_window() else {
        return fatal(tr(
            "Не создаётся окно программы",
            "Cannot create the program window",
        ));
    };
    let overlay = match Overlay::new() {
        Ok(overlay) => overlay,
        Err(error) => {
            return fatal(&format!(
                "{}: {error}",
                tr("Не создаётся индикатор", "Cannot create the indicator")
            ));
        }
    };

    let (sender, events) = mpsc::channel();
    let target = window as usize;
    let notify = move || {
        // SAFETY: сообщение без указателей; после закрытия окна просто не дойдёт.
        unsafe { PostMessageW(target as HWND, WM_EVENT, 0, 0) };
    };

    let initial_ignore = Rules {
        until_reboot: ignore_until_reboot,
        apps: settings.ignored_apps.clone(),
    };
    let from_hook = sender.clone();
    let hook = Hook::install(settings.hotkey.clone(), initial_ignore, move |event| {
        if from_hook.send(Event::Hook(event)).is_ok() {
            notify();
        }
    });
    let hook = match hook {
        Ok(hook) => hook,
        Err(error) => {
            return fatal(&format!(
                "{}: {error}",
                tr(
                    "Не устанавливается перехват клавиш",
                    "Cannot install the keyboard hook"
                )
            ));
        }
    };

    let model_ready = Arc::new(AtomicBool::new(false));
    let (jobs, inbox) = mpsc::channel();
    let recordings = Arc::new(AtomicUsize::new(0));
    let recording_now = Arc::new(AtomicBool::new(false));
    let worker = Worker {
        home,
        mode: settings.memory_mode,
        ready: model_ready.clone(),
        recordings: recordings.clone(),
        recording_now: recording_now.clone(),
    };
    thread::spawn(move || {
        worker.run(inbox, move |report| {
            if sender.send(Event::Worker(report)).is_ok() {
                notify();
            }
        });
    });
    // сразу при запуске: заодно видно, всё ли установлено
    let _ = jobs.send(Job::Load);

    let devices = Arc::new(Mutex::new(audio::list_devices()));

    let mut app = App {
        window,
        tray: Tray::new(window),
        settings,
        settings_path,
        ignore_until_reboot,
        devices,
        overlay,
        hook,
        jobs,
        events,
        model_ready,
        recordings,
        recording_now,
        recording: None,
        pending: 0,
        capturing: None,
        message: None,
        deferred: policy::Deferred::default(),
        load_error: policy::RepeatedError::default(),
        closed_by_click: None,
    };
    app.hook.set_menu_hotkey(app.settings.menu_hotkey.clone());
    if first_run {
        app.tray.notify(
            TITLE,
            &format!(
                "{} «{}» {}",
                tr("Зажмите", "Hold"),
                app.settings.hotkey,
                tr("и говорите", "and speak")
            ),
        );
        app.save();
    }
    if let Err(error) = autostart::refresh() {
        app.tray.notify(
            TITLE,
            &format!(
                "{}: {error}",
                tr("Путь автозапуска не обновлён", "Autostart path not updated")
            ),
        );
    }
    APP.set(Some(app));
    // события, пришедшие до того, как приложение собрано
    notify();

    // SAFETY: обычный цикл сообщений.
    unsafe {
        let mut message: MSG = std::mem::zeroed();
        while GetMessageW(&mut message, null_mut(), 0, 0) > 0 {
            DispatchMessageW(&message);
        }
    }
    ExitCode::SUCCESS
}
