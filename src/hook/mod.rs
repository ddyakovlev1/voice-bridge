//! Низкоуровневые хуки клавиатуры и мыши в своей нити.
//!
//! В процедуре хука только лёгкая работа: система снимает хук, который тормозит ввод.

use std::cell::RefCell;
use std::io;
use std::ptr::{null, null_mut};
use std::sync::mpsc::{self, Receiver, Sender};
use std::thread;
use std::time::{Duration, Instant};

use windows_sys::Win32::Foundation::{HINSTANCE, LPARAM, LRESULT, POINT, WPARAM};
use windows_sys::Win32::System::LibraryLoader::GetModuleHandleW;
use windows_sys::Win32::System::Threading::GetCurrentThreadId;
use windows_sys::Win32::UI::WindowsAndMessaging::*;

use crate::hotkey::{
    Action, Capture, CaptureOutcome, ComboTrigger, Hotkey, Input, InputEvent, MouseButton,
    Recognizer,
};
use crate::ignore::{Rules, Suppressor};
use crate::inject;

/// Как часто хуки ставятся заново: Windows молча снимает хук, не уложившийся в
/// `LowLevelHooksTimeout`, и после сна или блокировки экрана он может не вернуться.
const REINSTALL_PERIOD_MS: u32 = 5000;

/// Фальшивый левый Ctrl, который Windows шлёт перед AltGr.
const ALTGR_FAKE_SCAN: u32 = 0x21D;

#[derive(Debug, Clone)]
pub enum HookEvent {
    Start,
    /// Запись началась, индикатор пока не показывать (сочетание из одних модификаторов).
    Record,
    /// Запись удержана: показать индикатор и грузить модель.
    Reveal,
    Stop,
    Cancel,
    Captured(CaptureOutcome),
    /// Что сейчас зажато при назначении клавиши (для плашек в полоске).
    CaptureHeld(Vec<Input>),
    /// Нажата клавиша меню: открыть меню или закрыть открытое.
    MenuHotkey,
}

enum Command {
    SetHotkey(Hotkey),
    SetMenuHotkey(Option<Hotkey>),
    SetIgnore(Rules),
    /// `true` — захват клавиши меню: только клавиатура, Delete снимает назначение.
    StartCapture(bool),
    Reset,
}

type Sink = Box<dyn Fn(HookEvent) + Send>;

struct State {
    recognizer: Recognizer,
    ignore: Rules,
    suppressor: Suppressor,
    /// Клавиша меню, если задана.
    menu: Option<ComboTrigger>,
    capture: Option<Capture>,
    sink: Sink,
    epoch: Instant,
    /// Где нажали кнопку мыши: от этой точки считается перетаскивание.
    origin: (i32, i32),
    timer: usize,
    armed: Option<Duration>,
}

thread_local! {
    static STATE: RefCell<Option<State>> = const { RefCell::new(None) };
}

/// Ручка к нити хуков. Хуки живут, пока жив процесс.
pub struct Hook {
    commands: Sender<Command>,
    thread_id: u32,
}

impl Hook {
    /// `sink` вызывается в нити хука и должен возвращаться сразу.
    pub fn install(
        hotkey: Hotkey,
        initial_ignore: Rules,
        sink: impl Fn(HookEvent) + Send + 'static,
    ) -> io::Result<Hook> {
        let (commands, inbox) = mpsc::channel();
        let (ready, installed) = mpsc::channel();
        thread::spawn(move || run(hotkey, initial_ignore, Box::new(sink), inbox, ready));
        let thread_id = installed
            .recv()
            .map_err(|_| io::Error::other("нить хуков не запустилась"))??;
        Ok(Hook {
            commands,
            thread_id,
        })
    }

    pub fn set_hotkey(&self, hotkey: Hotkey) {
        self.send(Command::SetHotkey(hotkey));
    }

    /// `None` — клавиша меню не задана: хук ничего ради неё не глотает.
    pub fn set_menu_hotkey(&self, hotkey: Option<Hotkey>) {
        self.send(Command::SetMenuHotkey(hotkey));
    }

    /// Обновляет правила игнорирования в нити хука.
    pub fn set_ignore(&self, rules: Rules) {
        self.send(Command::SetIgnore(rules));
    }

    pub fn start_capture(&self) {
        self.send(Command::StartCapture(false));
    }

    /// Захват клавиши меню: кнопки мыши и колесо не принимаются, Delete снимает назначение.
    pub fn start_menu_capture(&self) {
        self.send(Command::StartCapture(true));
    }

    /// Приложение само закончило запись.
    pub fn reset(&self) {
        self.send(Command::Reset);
    }

    fn send(&self, command: Command) {
        if self.commands.send(command).is_ok() {
            // SAFETY: сообщение без указателей, только будит нить.
            unsafe { PostThreadMessageW(self.thread_id, WM_APP, 0, 0) };
        }
    }
}

fn run(
    hotkey: Hotkey,
    initial_ignore: Rules,
    sink: Sink,
    inbox: Receiver<Command>,
    ready: Sender<io::Result<u32>>,
) {
    STATE.set(Some(State::new(hotkey, initial_ignore, sink)));
    // SAFETY: обычный цикл сообщений; процедуры хуков подходят по сигнатуре.
    unsafe {
        let mut message: MSG = std::mem::zeroed();
        // создаёт очередь сообщений нити до того, как в неё начнут слать
        PeekMessageW(&mut message, null_mut(), 0, 0, PM_NOREMOVE);
        let module = GetModuleHandleW(null());
        let Some(mut hooks) = install_hooks(module) else {
            let _ = ready.send(Err(io::Error::last_os_error()));
            return;
        };
        let watchdog = SetTimer(null_mut(), 0, REINSTALL_PERIOD_MS, None);
        let _ = ready.send(Ok(GetCurrentThreadId()));
        while GetMessageW(&mut message, null_mut(), 0, 0) > 0 {
            match message.message {
                WM_TIMER if watchdog != 0 && message.wParam == watchdog => {
                    // новый хук ставится раньше, чем снимается старый: событий не теряем
                    if let Some(fresh) = install_hooks(module) {
                        UnhookWindowsHookEx(hooks.0);
                        UnhookWindowsHookEx(hooks.1);
                        hooks = fresh;
                    }
                }
                WM_TIMER => on_timer(),
                WM_APP => {
                    for command in inbox.try_iter() {
                        on_command(command);
                    }
                }
                _ => {
                    DispatchMessageW(&message);
                }
            }
        }
        UnhookWindowsHookEx(hooks.0);
        UnhookWindowsHookEx(hooks.1);
    }
}

/// Оба хука или ни одного.
///
/// # Safety
/// `module` — дескриптор модуля процесса.
unsafe fn install_hooks(module: HINSTANCE) -> Option<(HHOOK, HHOOK)> {
    // SAFETY: процедуры хуков подходят по сигнатуре.
    unsafe {
        let keyboard = SetWindowsHookExW(WH_KEYBOARD_LL, Some(keyboard_proc), module, 0);
        let mouse = SetWindowsHookExW(WH_MOUSE_LL, Some(mouse_proc), module, 0);
        if keyboard.is_null() || mouse.is_null() {
            for hook in [keyboard, mouse] {
                if !hook.is_null() {
                    UnhookWindowsHookEx(hook);
                }
            }
            return None;
        }
        Some((keyboard, mouse))
    }
}

fn with_state<R>(f: impl FnOnce(&mut State) -> R) -> Option<R> {
    STATE.with(|cell| cell.try_borrow_mut().ok()?.as_mut().map(f))
}

fn on_command(command: Command) {
    with_state(|state| {
        match command {
            Command::SetHotkey(hotkey) => state.recognizer = Recognizer::new(hotkey),
            Command::SetMenuHotkey(hotkey) => state.menu = hotkey.map(ComboTrigger::new),
            Command::SetIgnore(rules) => state.ignore = rules,
            Command::StartCapture(keyboard_only) => {
                state.forget_everything();
                let at = state.epoch.elapsed();
                let held = held_keys();
                state.capture = Some(
                    if keyboard_only {
                        Capture::keyboard_only(at)
                    } else {
                        Capture::new(at)
                    }
                    .ignoring(held),
                );
                (state.sink)(HookEvent::CaptureHeld(Vec::new()));
            }
            Command::Reset => state.recognizer.reset(),
        }
        state.arm();
    });
}

fn on_timer() {
    let actions = with_state(|state| {
        // таймер периодический: одного срабатывания достаточно, дальше `arm` заведёт новый
        state.disarm();
        let at = state.epoch.elapsed();
        let mut actions = Vec::new();
        if let Some(capture) = &mut state.capture {
            if let Some(outcome) = capture.on_tick(at) {
                (state.sink)(HookEvent::Captured(outcome));
            }
            (state.sink)(HookEvent::CaptureHeld(capture.held().to_vec()));
            if capture.is_finished() {
                state.end_capture();
            }
        } else {
            actions = state.recognizer.on_tick(at).actions;
        }
        state.arm();
        actions
    });
    perform(actions.unwrap_or_default());
}

impl State {
    fn new(hotkey: Hotkey, ignore: Rules, sink: Sink) -> Self {
        Self {
            recognizer: Recognizer::new(hotkey),
            ignore,
            suppressor: Suppressor::default(),
            menu: None,
            capture: None,
            sink,
            epoch: Instant::now(),
            origin: (0, 0),
            timer: 0,
            armed: None,
        }
    }

    /// Таймер заведён, только пока распознаватель или захват чего-то ждут.
    fn arm(&mut self) {
        let deadline = match &self.capture {
            Some(capture) => capture.deadline(),
            None => self.recognizer.deadline(),
        };
        if deadline == self.armed && (deadline.is_none() || self.timer != 0) {
            return;
        }
        self.disarm();
        // SAFETY: таймер нити без окна и без процедуры.
        unsafe {
            if let Some(deadline) = deadline {
                let wait = deadline.saturating_sub(self.epoch.elapsed());
                self.timer = SetTimer(null_mut(), 0, wait.as_millis() as u32 + 1, None);
            }
        }
        self.armed = deadline;
    }

    /// Гасит таймер ожидания, если он заведён.
    fn disarm(&mut self) {
        if self.timer != 0 {
            // SAFETY: таймер нити без окна.
            unsafe { KillTimer(null_mut(), self.timer) };
            self.timer = 0;
        }
        self.armed = None;
    }

    /// Захват закончился (или начинается): распознаватели не видели событий и могли
    /// остаться с «зажатым», которого уже нет.
    fn forget_everything(&mut self) {
        self.recognizer.clear();
        self.suppressor.clear();
        if let Some(menu) = &mut self.menu {
            menu.reset();
        }
    }

    fn end_capture(&mut self) {
        self.capture = None;
        self.forget_everything();
    }

    /// Возвращает, скрыть ли событие от приложения, и что сделать.
    fn input(&mut self, input: Input, down: bool) -> (bool, Vec<Action>) {
        let at = self.epoch.elapsed();
        let event = InputEvent { input, down, at };
        let mut actions = Vec::new();
        let idle = self.capture.is_none() && self.recognizer.is_idle();
        let hotkey_part = self.recognizer.uses(input);
        let rules = &self.ignore;
        let skip_dictation =
            self.suppressor
                .intercept(input, down, idle, hotkey_part, rules, || {
                    crate::ignore::foreground_key().is_some_and(|key| rules.ignores_key(&key))
                });
        let mut swallow = if skip_dictation {
            false
        } else {
            self.dictation_input(event, &mut actions)
        };
        // клавиша меню видит всё, чтобы знать, что зажато, но молчит при захвате и записи
        if let (Some(menu), Input::Key(_)) = (&mut self.menu, input) {
            if down {
                menu.sync(input, inject::is_down);
            }
            menu.set_muted(self.capture.is_some() || !self.recognizer.is_idle());
            let verdict = menu.on_input(event);
            swallow |= verdict.swallow;
            if verdict.fire {
                if verdict.mask {
                    actions.push(Action::Mask);
                }
                (self.sink)(HookEvent::MenuHotkey);
            }
        }
        self.arm();
        (swallow, actions)
    }

    /// Захват клавиши или распознавание клавиши диктовки.
    fn dictation_input(&mut self, event: InputEvent, actions: &mut Vec<Action>) -> bool {
        let InputEvent { down, .. } = event;
        if let Some(capture) = &mut self.capture {
            let verdict = capture.on_input(event);
            if let Some(outcome) = verdict.outcome {
                (self.sink)(HookEvent::Captured(outcome));
            }
            (self.sink)(HookEvent::CaptureHeld(capture.held().to_vec()));
            if capture.is_finished() {
                self.end_capture();
            }
            verdict.swallow
        } else {
            if down {
                // отпускание могло потеряться: окно администратора, блокировка экрана
                actions.extend(self.recognizer.sync(inject::is_down));
            }
            let verdict = self.recognizer.on_input(event);
            actions.extend(verdict.actions);
            verdict.swallow
        }
    }
}

/// Что зажато к началу захвата: автоповторы этих клавиш (Enter, Пробел, которыми выбрали
/// пункт «Клавиша…») назначаться не должны.
fn held_keys() -> Vec<Input> {
    // 0x08 — Backspace: ниже только кнопки мыши
    (0x08u16..=0xFE)
        .map(Input::Key)
        .filter(|&key| inject::is_down(key))
        .collect()
}

/// Выполняется вне заимствования состояния: `SendInput` может снова позвать хук.
fn perform(actions: Vec<Action>) {
    for action in actions {
        let event = match action {
            Action::Start => HookEvent::Start,
            Action::Record => HookEvent::Record,
            Action::Reveal => HookEvent::Reveal,
            Action::Stop => HookEvent::Stop,
            Action::Cancel => HookEvent::Cancel,
            Action::Replay(input) => {
                inject::replay(input);
                continue;
            }
            Action::Press(input) => {
                inject::press(input);
                continue;
            }
            Action::Mask => {
                inject::mask();
                continue;
            }
        };
        with_state(|state| (state.sink)(event));
    }
}

fn handle(input: Input, down: bool) -> bool {
    let Some((swallow, actions)) = with_state(|state| state.input(input, down)) else {
        return false;
    };
    perform(actions);
    swallow
}

unsafe extern "system" fn keyboard_proc(code: i32, wparam: WPARAM, lparam: LPARAM) -> LRESULT {
    if code == HC_ACTION as i32 {
        // SAFETY: для WH_KEYBOARD_LL lparam указывает на KBDLLHOOKSTRUCT.
        let info = unsafe { &*(lparam as *const KBDLLHOOKSTRUCT) };
        let fake = info.vkCode == 0xA2 && info.scanCode == ALTGR_FAKE_SCAN;
        if info.dwExtraInfo != inject::OWN_INPUT && !fake {
            let down = matches!(wparam as u32, WM_KEYDOWN | WM_SYSKEYDOWN);
            if handle(Input::Key(info.vkCode as u16), down) {
                return 1;
            }
        }
    }
    // SAFETY: передаём событие дальше без изменений.
    unsafe { CallNextHookEx(null_mut(), code, wparam, lparam) }
}

fn on_move(point: POINT) {
    let moved = with_state(|state| {
        if state.capture.is_some() || !state.recognizer.watches_movement() {
            return None;
        }
        let at = state.epoch.elapsed();
        let (x, y) = state.origin;
        let actions = state
            .recognizer
            .on_move(point.x - x, point.y - y, at)
            .actions;
        state.arm();
        Some((actions, state.origin))
    });
    if let Some((actions, origin)) = moved.flatten() {
        for action in actions {
            if let Action::Press(input) = action {
                inject::press_at(input, origin, (point.x, point.y));
            }
        }
    }
}

unsafe extern "system" fn mouse_proc(code: i32, wparam: WPARAM, lparam: LPARAM) -> LRESULT {
    if code == HC_ACTION as i32 {
        // SAFETY: для WH_MOUSE_LL lparam указывает на MSLLHOOKSTRUCT.
        let info = unsafe { &*(lparam as *const MSLLHOOKSTRUCT) };
        if info.dwExtraInfo != inject::OWN_INPUT {
            let high = (info.mouseData >> 16) as u16;
            let side = if high == 1 {
                MouseButton::X1
            } else {
                MouseButton::X2
            };
            let button = |b, down| Some((Input::Mouse(b), down));
            let event = match wparam as u32 {
                WM_LBUTTONDOWN => button(MouseButton::Left, true),
                WM_LBUTTONUP => button(MouseButton::Left, false),
                WM_RBUTTONDOWN => button(MouseButton::Right, true),
                WM_RBUTTONUP => button(MouseButton::Right, false),
                WM_MBUTTONDOWN => button(MouseButton::Middle, true),
                WM_MBUTTONUP => button(MouseButton::Middle, false),
                WM_XBUTTONDOWN => button(side, true),
                WM_XBUTTONUP => button(side, false),
                WM_MOUSEWHEEL if (high as i16) > 0 => Some((Input::WheelUp, true)),
                WM_MOUSEWHEEL if (high as i16) < 0 => Some((Input::WheelDown, true)),
                WM_MOUSEMOVE => {
                    on_move(info.pt);
                    None
                }
                _ => None,
            };
            if let Some((input, down)) = event {
                if down {
                    with_state(|state| state.origin = (info.pt.x, info.pt.y));
                }
                if handle(input, down) {
                    return 1;
                }
            }
        }
    }
    // SAFETY: передаём событие дальше без изменений.
    unsafe { CallNextHookEx(null_mut(), code, wparam, lparam) }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn state() -> State {
        State::new(
            Hotkey(vec![Input::Key(0xA3)]),
            Rules {
                until_reboot: true,
                ..Rules::default()
            },
            Box::new(|_| {}),
        )
    }

    #[test]
    fn capture_receives_release_of_a_suppressed_key_and_can_reassign_it() {
        let key = Input::Key(0xA3);
        let mut state = state();

        assert!(!state.input(key, true).0, "игнорирование не глотает ввод");
        state.forget_everything();
        state.capture = Some(Capture::new(Duration::ZERO).ignoring([key]));

        assert!(!state.input(key, false).0, "захват снимает старое нажатие");
        assert!(
            state.input(key, true).0,
            "новое нажатие принимается захватом"
        );
        assert_eq!(state.capture.as_ref().unwrap().held(), &[key]);
    }

    #[test]
    fn first_input_uses_initial_ignore_rules() {
        let key = Input::Key(0xA3);
        let mut state = State::new(
            Hotkey(vec![key]),
            Rules {
                until_reboot: true,
                ..Rules::default()
            },
            Box::new(|_| {}),
        );

        let (swallow, actions) = state.input(key, true);

        assert!(!swallow, "игнорируемое нажатие проходит в приложение");
        assert!(
            actions.is_empty(),
            "первое нажатие не запускает распознаватель"
        );
    }
}
