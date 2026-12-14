//! Окна меню трея: корневое принимает мышь и клавиатуру, подменю — только рисуется.
//! Цикл сообщений свой, как у `TrackPopupMenu`: пока меню открыто, окно приложения живёт.

use std::cell::RefCell;
use std::ptr::{null, null_mut};
use std::time::{Duration, Instant};

use windows_sys::Win32::Foundation::{HWND, LPARAM, LRESULT, POINT, RECT, WPARAM};
use windows_sys::Win32::Graphics::Gdi::*;
use windows_sys::Win32::System::LibraryLoader::GetModuleHandleW;
use windows_sys::Win32::System::Threading::GetCurrentThreadId;
use windows_sys::Win32::UI::HiDpi::{GetDpiForMonitor, MDT_EFFECTIVE_DPI};
use windows_sys::Win32::UI::Input::KeyboardAndMouse::*;
use windows_sys::Win32::UI::WindowsAndMessaging::*;

use super::menu::{
    Entry, Hover, Kind, NumberInput, Panel, SUBMENU_GRACE_MS, entries, in_safe_triangle, margin,
    submenu_offset,
};
use super::{MenuOrigin, MenuOutcome, MenuState, TrayCommand, menu_position};
use crate::inject::OWN_INPUT;

const CLASS: &str = "VoiceBridgeMenu";
/// Таймер корневого окна: конец ожидания курсора, идущего к подменю по диагонали.
const GRACE_TIMER: usize = 1;

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum Focus {
    Root,
    Sub,
}

struct Level {
    panel: Panel,
    /// Левый верхний угол меню на экране (без поля под тень).
    origin: (i32, i32),
    hover: Hover,
    window: HWND,
}

struct Session {
    root: Level,
    sub: Option<(usize, Level)>,
    sub_window: HWND,
    focus: Focus,
    /// Где мышь была в прошлый раз: система шлёт «движение» и без движения (при появлении окон).
    pointer: (i32, i32),
    work: RECT,
    done: Option<Option<TrayCommand>>,
    /// Куда щёлкнули мимо меню, если им оно и закрыто.
    closed_by_click_at: Option<(i32, i32)>,
    /// Выбранная настройка: её применяет цикл меню вне заимствования сессии.
    pending: Option<TrayCommand>,
    numbers: NumberInput,
    /// Уровень, в котором набирается номер: сменился — набор заново.
    numbers_focus: Focus,
    started: Instant,
    /// Где курсор последний раз был на пункте с открытым подменю — вершина треугольника.
    exit_point: Option<(i32, i32)>,
    /// С какого момента откладывается переключение, пока курсор идёт к подменю.
    grace_since: Option<Duration>,
}

thread_local! {
    static SESSION: RefCell<Option<Session>> = const { RefCell::new(None) };
}

fn wide(text: &str) -> Vec<u16> {
    text.encode_utf16().chain([0]).collect()
}

fn with_session<R>(f: impl FnOnce(&mut Session) -> R) -> Option<R> {
    // вложенные сообщения во время вызова Win32 не должны падать на повторном заимствовании
    SESSION.with(|cell| cell.try_borrow_mut().ok()?.as_mut().map(f))
}

/// Какой пункт подменю подсветить сразу после открытия: под курсором, иначе первый
/// доступный — как в системном меню, чтобы подменю не появлялось «пустым».
fn initial_hover(panel: &Panel, origin: (i32, i32), pointer: (i32, i32)) -> Option<usize> {
    panel
        .hit(pointer.0 - origin.0, pointer.1 - origin.1)
        .filter(|&row| panel.entries[row].selectable())
        .or_else(|| panel.entries.iter().position(Entry::selectable))
}

/// Подсветка после перестройки меню: та же строка, если она ещё есть и доступна.
fn keep_row(panel: &Panel, row: Option<usize>) -> Option<usize> {
    row.filter(|&r| panel.entries.get(r).is_some_and(Entry::selectable))
}

/// Цифра верхнего ряда или NumPad (при включённом NumLock).
fn digit_of(vk: u16) -> Option<u8> {
    match vk {
        0x30..=0x39 => Some((vk - 0x30) as u8),
        VK_NUMPAD0..=VK_NUMPAD9 => Some((vk - VK_NUMPAD0) as u8),
        _ => None,
    }
}

impl Level {
    fn new(panel: Panel, origin: (i32, i32), window: HWND) -> Level {
        Level {
            panel,
            origin,
            hover: Hover::default(),
            window,
        }
    }

    fn contains(&self, x: i32, y: i32) -> bool {
        let (ox, oy) = self.origin;
        x >= ox && x < ox + self.panel.width && y >= oy && y < oy + self.panel.height
    }

    fn bounds(&self) -> (i32, i32, i32, i32) {
        let (ox, oy) = self.origin;
        (ox, oy, ox + self.panel.width, oy + self.panel.height)
    }

    fn row_at(&self, x: i32, y: i32) -> Option<usize> {
        self.panel.hit(x - self.origin.0, y - self.origin.1)
    }

    /// Возвращает, сменился ли подсвеченный пункт.
    fn set_hover(&mut self, row: Option<usize>) -> bool {
        if self.hover.current == row {
            return false;
        }
        self.hover.current = row;
        true
    }

    fn present(&self) {
        let canvas = self.panel.paint(self.hover);
        let m = margin(self.panel.dpi);
        // SAFETY: окно создано этим потоком и живёт до конца сессии.
        unsafe { canvas.present(self.window, self.origin.0 - m, self.origin.1 - m, 255) };
    }

    /// Ставит окно уровня по размеру и месту панели.
    fn place(&self, flags: u32) {
        let m = margin(self.panel.dpi);
        // SAFETY: окно создано этим потоком и живёт до конца сессии.
        unsafe {
            SetWindowPos(
                self.window,
                HWND_TOPMOST,
                self.origin.0 - m,
                self.origin.1 - m,
                self.panel.width + 2 * m,
                self.panel.height + 2 * m,
                SWP_NOACTIVATE | flags,
            );
        }
    }
}

impl Session {
    fn new(root: Level, sub_window: HWND, work: RECT, pointer: (i32, i32)) -> Session {
        Session {
            root,
            sub: None,
            sub_window,
            focus: Focus::Root,
            pointer,
            work,
            done: None,
            closed_by_click_at: None,
            pending: None,
            numbers: NumberInput::new(),
            numbers_focus: Focus::Root,
            started: Instant::now(),
            exit_point: None,
            grace_since: None,
        }
    }

    fn level_mut(&mut self, focus: Focus) -> Option<&mut Level> {
        match focus {
            Focus::Root => Some(&mut self.root),
            Focus::Sub => self.sub.as_mut().map(|(_, level)| level),
        }
    }

    fn repaint(&self) {
        self.root.present();
        if let Some((_, sub)) = &self.sub {
            sub.present();
        }
    }

    /// Возвращает, было ли что закрывать.
    fn close_sub(&mut self) -> bool {
        let closed = self.sub.take().is_some();
        if closed {
            self.root.hover.open = None;
            // SAFETY: окно подменю живёт до конца сессии.
            unsafe { ShowWindow(self.sub_window, SW_HIDE) };
        }
        self.focus = Focus::Root;
        self.exit_point = None;
        self.grace_since = None;
        closed
    }

    /// Уровень подменю пункта `index` корня: место рядом с пунктом, в пределах рабочей области.
    fn sub_level(&self, index: usize) -> Level {
        let dpi = self.root.panel.dpi;
        let entries = self.root.panel.entries[index].children.clone();
        let panel = Panel::new(entries, dpi, self.work.right - self.work.left);
        let (dx, dy) = submenu_offset(&self.root.panel, index, &panel);
        let (mut x, mut y) = (self.root.origin.0 + dx, self.root.origin.1 + dy);
        if x + panel.width > self.work.right {
            // не помещается справа — раскрывается влево
            x = self.root.origin.0 - panel.width + (self.root.panel.width - dx);
        }
        y = y.min(self.work.bottom - panel.height).max(self.work.top);
        x = x.max(self.work.left);
        Level::new(panel, (x, y), self.sub_window)
    }

    /// Возвращает, открылось ли подменю этим вызовом.
    fn open_sub(&mut self, index: usize, select_first: bool) -> bool {
        if matches!(&self.sub, Some((open, _)) if *open == index) {
            // подменю уже открыто наведением; щелчок делает его активным
            if select_first {
                let mut changed = false;
                if let Some((_, level)) = self.sub.as_mut() {
                    let hover = initial_hover(&level.panel, level.origin, cursor());
                    changed = level.set_hover(hover);
                }
                self.focus = Focus::Sub;
                return changed;
            }
            return false;
        }
        let mut level = self.sub_level(index);
        let hover = initial_hover(&level.panel, level.origin, cursor());
        level.set_hover(hover);
        self.root.hover.open = Some(index);
        level.place(SWP_SHOWWINDOW);
        self.sub = Some((index, level));
        self.exit_point = None;
        self.grace_since = None;
        if select_first {
            self.focus = Focus::Sub;
        }
        true
    }

    fn choose(&mut self, focus: Focus, row: usize) {
        let entry = match focus {
            Focus::Root => self.root.panel.entries.get(row),
            Focus::Sub => self
                .sub
                .as_ref()
                .and_then(|(_, l)| l.panel.entries.get(row)),
        };
        let Some(entry) = entry.cloned() else { return };
        if !entry.selectable() {
            return;
        }
        match entry.kind {
            Kind::Submenu => {
                self.open_sub(row, true);
            }
            Kind::Item => match entry.action {
                // уже выбранное значение из списка выбирать нечего
                Some(TrayCommand::ToggleAutostart) => {
                    self.pending = Some(TrayCommand::ToggleAutostart)
                }
                Some(_) if entry.checked => {}
                Some(command) if command.keeps_menu_open() => self.pending = Some(command),
                action => self.done = Some(action),
            },
            Kind::Separator => {}
        }
    }

    /// Перестраивает меню по новому состоянию: подсветка, открытое подменю и фокус остаются,
    /// размеры и место пересчитываются.
    fn rebuild(&mut self, state: &MenuState) {
        let dpi = self.root.panel.dpi;
        let room = self.work.right - self.work.left;
        let panel = Panel::new(entries(state), dpi, room);
        let current = keep_row(&panel, self.root.hover.current);
        self.root.panel = panel;
        self.root.hover.current = current;
        let (mut x, mut y) = self.root.origin;
        x = x
            .min(self.work.right - self.root.panel.width)
            .max(self.work.left);
        y = y
            .min(self.work.bottom - self.root.panel.height)
            .max(self.work.top);
        self.root.origin = (x, y);
        self.root.place(0);

        let Some((index, old)) = self.sub.take() else {
            return;
        };
        let still = self
            .root
            .panel
            .entries
            .get(index)
            .is_some_and(|e| e.kind == Kind::Submenu);
        if !still {
            self.sub = Some((index, old));
            self.close_sub();
            return;
        }
        let mut level = self.sub_level(index);
        level.hover.current = keep_row(&level.panel, old.hover.current);
        level.place(SWP_SHOWWINDOW);
        self.root.hover.open = Some(index);
        self.sub = Some((index, level));
    }

    /// Цифра подсвечивает пункт с номером в уровне, где фокус. Подменю цифра не открывает,
    /// а выбор в корне другого пункта закрывает открытое.
    fn on_digit(&mut self, digit: u8) {
        if self.numbers_focus != self.focus {
            self.numbers.reset();
            self.numbers_focus = self.focus;
        }
        let at = self.started.elapsed();
        let focus = self.focus;
        let Some(count) = self.level_mut(focus).map(|l| l.panel.numbered()) else {
            return;
        };
        let Some(number) = self.numbers.on_digit(digit, at, count) else {
            return;
        };
        let Some(level) = self.level_mut(focus) else {
            return;
        };
        let Some(row) = level
            .panel
            .index_of(number)
            .filter(|&r| level.panel.entries[r].selectable())
        else {
            return;
        };
        level.set_hover(Some(row));
        if focus == Focus::Root && self.root.hover.open != Some(row) {
            self.close_sub();
        }
    }

    /// Возвращает, сменилась ли видимая подсветка: без этого `WM_MOUSEMOVE` не перерисовывает.
    fn on_pointer(&mut self, x: i32, y: i32) -> bool {
        if self.pointer == (x, y) {
            return false;
        }
        self.pointer = (x, y);
        self.track(x, y, true)
    }

    /// Ожидание курсора, шедшего к подменю, вышло: меню догоняет, где он сейчас.
    fn settle(&mut self) -> bool {
        self.grace_since = None;
        let (x, y) = self.pointer;
        self.track(x, y, false)
    }

    /// Держать ли открытое подменю, хотя курсор над другим пунктом корня: он идёт к подменю
    /// внутри треугольника, и ждём не дольше `SUBMENU_GRACE_MS`.
    fn defers(&mut self, row: Option<usize>, point: (i32, i32), allow: bool) -> bool {
        let Some((open, sub)) = &self.sub else {
            return false;
        };
        if row == Some(*open) {
            self.exit_point = Some(point);
            self.grace_since = None;
            return false;
        }
        let bounds = sub.bounds();
        let Some(apex) = self.exit_point.filter(|_| allow) else {
            return false;
        };
        if !in_safe_triangle(apex, bounds, point) {
            self.grace_since = None;
            return false;
        }
        let now = self.started.elapsed();
        let waited = now - *self.grace_since.get_or_insert(now);
        let grace = Duration::from_millis(SUBMENU_GRACE_MS);
        if waited >= grace {
            self.grace_since = None;
            return false;
        }
        let left = (grace - waited).as_millis().max(1) as u32;
        // SAFETY: таймер своего окна; окно живёт до конца сессии.
        unsafe { SetTimer(self.root.window, GRACE_TIMER, left, None) };
        true
    }

    fn track(&mut self, x: i32, y: i32, allow_defer: bool) -> bool {
        let in_sub = self.sub.as_ref().is_some_and(|(_, l)| l.contains(x, y));
        if in_sub {
            self.grace_since = None;
            let row = self.sub.as_ref().and_then(|(_, l)| l.row_at(x, y));
            let changed = if let Some((_, level)) = self.sub.as_mut() {
                level.set_hover(row.filter(|&r| level.panel.entries[r].selectable()))
            } else {
                false
            };
            self.focus = Focus::Sub;
            changed
        } else if self.root.contains(x, y) {
            let row = self
                .root
                .row_at(x, y)
                .filter(|&r| self.root.panel.entries[r].selectable());
            if self.defers(row, (x, y), allow_defer) {
                return false;
            }
            let changed = self.root.set_hover(row);
            self.focus = Focus::Root;
            let nav = match row.map(|r| (r, self.root.panel.entries[r].kind.clone())) {
                Some((r, Kind::Submenu)) => {
                    let opened = self.open_sub(r, false);
                    self.exit_point = Some((x, y));
                    opened
                }
                _ => self.close_sub(),
            };
            changed || nav
        } else {
            let mut changed = self.root.set_hover(None);
            if let Some((_, level)) = self.sub.as_mut() {
                changed |= level.set_hover(None);
            }
            changed
        }
    }

    fn step(&mut self, delta: i32) {
        let focus = self.focus;
        let Some(level) = self.level_mut(focus) else {
            return;
        };
        let count = level.panel.entries.len() as i32;
        let mut at = level
            .hover
            .current
            .map_or(if delta > 0 { -1 } else { count }, |i| i as i32);
        for _ in 0..count {
            at = (at + delta).rem_euclid(count);
            if level.panel.entries[at as usize].selectable() {
                level.set_hover(Some(at as usize));
                break;
            }
        }
        if focus == Focus::Root {
            // подменю открывается только по стрелке вправо или Enter
            self.close_sub();
        }
    }

    fn on_key(&mut self, vk: u16) {
        if let Some(digit) = digit_of(vk) {
            self.on_digit(digit);
            return;
        }
        self.numbers.reset();
        match vk {
            VK_ESCAPE => {
                if self.sub.is_some() {
                    self.close_sub();
                } else {
                    self.done = Some(None);
                }
            }
            VK_DOWN => self.step(1),
            VK_UP => self.step(-1),
            VK_HOME | VK_END => {
                let focus = self.focus;
                if let Some(level) = self.level_mut(focus) {
                    let rows: Vec<usize> = (0..level.panel.entries.len())
                        .filter(|&i| level.panel.entries[i].selectable())
                        .collect();
                    let pick = if vk == VK_HOME {
                        rows.first()
                    } else {
                        rows.last()
                    };
                    level.set_hover(pick.copied());
                }
            }
            VK_RIGHT | VK_RETURN | VK_SPACE => {
                let focus = self.focus;
                let row = self.level_mut(focus).and_then(|l| l.hover.current);
                if let Some(row) = row {
                    if vk == VK_RIGHT && !matches!(self.entry_kind(focus, row), Some(Kind::Submenu))
                    {
                        return;
                    }
                    self.choose(focus, row);
                }
            }
            VK_LEFT if self.focus == Focus::Sub => {
                self.close_sub();
            }
            _ => {}
        }
    }

    fn entry_kind(&self, focus: Focus, row: usize) -> Option<Kind> {
        match focus {
            Focus::Root => self.root.panel.entries.get(row).map(|e| e.kind.clone()),
            Focus::Sub => self
                .sub
                .as_ref()
                .and_then(|(_, l)| l.panel.entries.get(row))
                .map(|e| e.kind.clone()),
        }
    }
}

fn cursor() -> (i32, i32) {
    let mut point = POINT { x: 0, y: 0 };
    // SAFETY: выходная структура своего размера.
    unsafe { GetCursorPos(&mut point) };
    (point.x, point.y)
}

unsafe extern "system" fn window_proc(
    window: HWND,
    message: u32,
    wparam: WPARAM,
    lparam: LPARAM,
) -> LRESULT {
    match message {
        WM_MOUSEMOVE => {
            let (x, y) = cursor();
            with_session(|s| {
                if s.on_pointer(x, y) {
                    s.repaint();
                }
            });
            0
        }
        WM_LBUTTONDOWN | WM_RBUTTONDOWN | WM_MBUTTONDOWN => {
            let (x, y) = cursor();
            with_session(|s| {
                let inside =
                    s.root.contains(x, y) || s.sub.as_ref().is_some_and(|(_, l)| l.contains(x, y));
                if !inside {
                    s.done = Some(None);
                    s.closed_by_click_at = Some((x, y));
                }
            });
            0
        }
        WM_LBUTTONUP | WM_RBUTTONUP => {
            let (x, y) = cursor();
            with_session(|s| {
                let hit = s
                    .sub
                    .as_ref()
                    .filter(|(_, l)| l.contains(x, y))
                    .and_then(|(_, l)| l.row_at(x, y).map(|r| (Focus::Sub, r)))
                    .or_else(|| {
                        s.root
                            .contains(x, y)
                            .then(|| s.root.row_at(x, y).map(|r| (Focus::Root, r)))
                            .flatten()
                    });
                if let Some((focus, row)) = hit {
                    s.choose(focus, row);
                }
                s.repaint();
            });
            0
        }
        WM_KEYDOWN => {
            with_session(|s| {
                s.on_key(wparam as u16);
                s.repaint();
            });
            0
        }
        WM_TIMER if wparam == GRACE_TIMER => {
            // SAFETY: таймер этого окна.
            unsafe { KillTimer(window, GRACE_TIMER) };
            with_session(|s| {
                if s.settle() {
                    s.repaint();
                }
            });
            0
        }
        WM_ACTIVATE if (wparam & 0xFFFF) as u32 == WA_INACTIVE => {
            with_session(|s| s.done = Some(None));
            0
        }
        WM_CAPTURECHANGED => {
            // мышь забрало другое окно: меню закрывается, как обычное
            with_session(|s| {
                if s.done.is_none() {
                    s.done = Some(None);
                }
            });
            0
        }
        WM_ERASEBKGND => 1,
        // SAFETY: остальное обрабатывает система.
        _ => unsafe { DefWindowProcW(window, message, wparam, lparam) },
    }
}

/// Закрыть открытое меню извне. Вызывается из окна приложения, пока идёт цикл меню.
pub(super) fn close_open() {
    with_session(|s| {
        if s.done.is_none() {
            s.done = Some(None);
        }
    });
    // цикл меню проверит `done` после этого сообщения; если меню нет — сообщение некому
    // SAFETY: сообщение без указателей в очередь своего потока.
    unsafe { PostThreadMessageW(GetCurrentThreadId(), WM_NULL, 0, 0) };
}

fn alt(up: bool) -> INPUT {
    INPUT {
        r#type: INPUT_KEYBOARD,
        Anonymous: INPUT_0 {
            ki: KEYBDINPUT {
                wVk: VK_MENU,
                wScan: 0,
                dwFlags: if up { KEYEVENTF_KEYUP } else { 0 },
                time: 0,
                // хук пропускает свои нажатия мимо распознавателя
                dwExtraInfo: OWN_INPUT,
            },
        },
    }
}

/// Делает окно меню активным. Меню, открытое клавишей из другой программы, система может
/// не пустить на передний план: тогда нажатие Alt (своё, помеченное) снимает запрет, и
/// отпускание приходит уже окну меню.
fn take_foreground(window: HWND) {
    // SAFETY: окно создано этим потоком; массивы INPUT своего размера.
    unsafe {
        SetForegroundWindow(window);
        if GetForegroundWindow() == window {
            return;
        }
        SendInput(1, &alt(false), size_of::<INPUT>() as i32);
        SetForegroundWindow(window);
        SendInput(1, &alt(true), size_of::<INPUT>() as i32);
    }
}

fn monitor_at(x: i32, y: i32) -> (RECT, i32) {
    // SAFETY: выходные структуры своего размера.
    unsafe {
        let monitor = MonitorFromPoint(POINT { x, y }, MONITOR_DEFAULTTONEAREST);
        let mut info: MONITORINFO = std::mem::zeroed();
        info.cbSize = size_of::<MONITORINFO>() as u32;
        GetMonitorInfoW(monitor, &mut info);
        let (mut dx, mut dy) = (96, 96);
        GetDpiForMonitor(monitor, MDT_EFFECTIVE_DPI, &mut dx, &mut dy);
        (info.rcWork, dx as i32)
    }
}

fn create(class: &[u16], extra: u32) -> HWND {
    // SAFETY: строка с нулём на конце; процедура окна подходит по сигнатуре.
    unsafe {
        CreateWindowExW(
            WS_EX_TOPMOST | WS_EX_TOOLWINDOW | WS_EX_LAYERED | extra,
            class.as_ptr(),
            class.as_ptr(),
            WS_POPUP,
            0,
            0,
            1,
            1,
            null_mut(),
            null_mut(),
            GetModuleHandleW(null()),
            null(),
        )
    }
}

/// Показывает меню и ждёт, пока его закроют. Настройки применяются сразу через `apply`,
/// меню перестраивается по состоянию, которое та вернула, и остаётся открытым.
pub(super) fn run(
    app_window: HWND,
    state: &MenuState,
    origin: MenuOrigin,
    from_keyboard: bool,
    apply: &mut dyn FnMut(TrayCommand) -> MenuState,
) -> MenuOutcome {
    let class = wide(CLASS);
    let (cx, cy) = cursor();
    // меню у значка — на мониторе значка; значок в окне скрытых значков — у курсора
    let at_icon = match origin {
        MenuOrigin::Icon(icon) => {
            let (work, dpi) =
                monitor_at((icon.left + icon.right) / 2, (icon.top + icon.bottom) / 2);
            let panel = Panel::new(entries(state), dpi, work.right - work.left);
            menu_position(icon, work, (panel.width, panel.height)).map(|at| (work, panel, at))
        }
        MenuOrigin::Pointer => None,
    };
    let (work, panel, (x, y)) = at_icon.unwrap_or_else(|| {
        let (work, dpi) = monitor_at(cx, cy);
        let panel = Panel::new(entries(state), dpi, work.right - work.left);
        // как у системного меню: от курсора вправо и вниз, у края — в другую сторону
        let mut x = cx;
        let mut y = cy;
        if x + panel.width > work.right {
            x = cx - panel.width;
        }
        if y + panel.height > work.bottom {
            y = cy - panel.height;
        }
        let at = (
            x.max(work.left).min(work.right - panel.width),
            y.max(work.top).min(work.bottom - panel.height),
        );
        (work, panel, at)
    });
    // SAFETY: класс и окна создаются и уничтожаются в этой функции.
    unsafe {
        let mut wc: WNDCLASSW = std::mem::zeroed();
        wc.lpfnWndProc = Some(window_proc);
        wc.hInstance = GetModuleHandleW(null());
        wc.hCursor = LoadCursorW(null_mut(), IDC_ARROW);
        wc.lpszClassName = class.as_ptr();
        RegisterClassW(&wc);
        let root_window = create(&class, 0);
        // не WS_EX_TRANSPARENT: иначе курсор и мышь уходят в окно под подменю
        let sub_window = create(&class, WS_EX_NOACTIVATE);
        if root_window.is_null() || sub_window.is_null() {
            return MenuOutcome::default();
        }
        let mut root = Level::new(panel, (x, y), root_window);
        if from_keyboard {
            // Способ открытия не зависит от того, удалось ли получить прямоугольник значка.
            root.hover.current = root.panel.index_of(1);
        }
        root.place(0);
        SESSION
            .with_borrow_mut(|slot| *slot = Some(Session::new(root, sub_window, work, (cx, cy))));
        with_session(|s| s.repaint());
        ShowWindow(root_window, SW_SHOW);
        // без этого меню не закрывается щелчком мимо и не получает клавиши
        take_foreground(root_window);
        SetFocus(root_window);
        SetCapture(root_window);
        // оболочка могла оставить «крутящийся» курсор после щелчка по значку
        SetCursor(LoadCursorW(null_mut(), IDC_ARROW));

        let mut msg: MSG = std::mem::zeroed();
        loop {
            let got = GetMessageW(&mut msg, null_mut(), 0, 0);
            if got <= 0 {
                if got == 0 {
                    PostQuitMessage(msg.wParam as i32);
                }
                break;
            }
            TranslateMessage(&msg);
            DispatchMessageW(&msg);
            // настройку исполняет приложение — вне заимствования сессии
            if let Some(command) = with_session(|s| s.pending.take()).flatten() {
                let fresh = apply(command);
                with_session(|s| {
                    s.rebuild(&fresh);
                    s.repaint();
                });
            }
            if SESSION.with(|cell| {
                cell.try_borrow()
                    .ok()
                    .is_none_or(|s| s.as_ref().is_none_or(|s| s.done.is_some()))
            }) {
                break;
            }
        }
        let outcome = SESSION.with_borrow_mut(|slot| {
            slot.take()
                .map_or_else(MenuOutcome::default, |s| MenuOutcome {
                    command: s.done.flatten(),
                    closed_by_click_at: s.closed_by_click_at,
                })
        });
        KillTimer(root_window, GRACE_TIMER);
        ReleaseCapture();
        DestroyWindow(sub_window);
        DestroyWindow(root_window);
        PostMessageW(app_window, WM_NULL, 0, 0);
        outcome
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::config::MemoryMode;
    use crate::tray::MenuState;
    use crate::tray::menu::entries;

    fn state() -> MenuState {
        MenuState {
            hotkey: "Правый Ctrl".into(),
            menu_hotkey: None,
            autostart: false,
            memory_mode: MemoryMode::KeepLoaded,
            microphone: None,
            devices: vec!["Гарнитура".into(), "Встроенный".into()],
            language: crate::lang::Language::Ru,
        }
    }

    const MICROPHONE: usize = 0;

    /// Сессия без окон, далеко от курсора: проверяется только логика.
    fn session_for(state: &MenuState) -> Session {
        let panel = Panel::new(entries(state), 96, i32::MAX);
        let root = Level::new(panel, (-30000, -30000), null_mut());
        let work = RECT {
            left: -40000,
            top: -40000,
            right: 40000,
            bottom: 40000,
        };
        Session::new(root, null_mut(), work, (-39000, -39000))
    }

    fn press(session: &mut Session, keys: &[u16]) {
        for &key in keys {
            session.on_key(key);
        }
    }

    fn sub_index(session: &Session) -> Option<usize> {
        session.sub.as_ref().map(|(index, _)| *index)
    }

    fn sub_hover(session: &Session) -> Option<usize> {
        session.sub.as_ref().and_then(|(_, l)| l.hover.current)
    }

    const KEY_1: u16 = 0x31;
    const KEY_2: u16 = 0x32;
    const KEY_3: u16 = 0x33;

    /// Подменю, открытое наведением на «>», сразу показывает наведение на первый пункт,
    /// даже если курсор остался на родительском пункте.
    #[test]
    fn submenu_opens_with_first_item_hovered() {
        let root = Panel::new(entries(&state()), 96, i32::MAX);
        let sub = Panel::new(root.entries[MICROPHONE].children.clone(), 96, i32::MAX);
        let (dx, dy) = submenu_offset(&root, MICROPHONE, &sub);
        let origin = (500 + dx, 500 + dy);
        let (top, height) = root.row(MICROPHONE);
        // курсор на карете «>» пункта «Микрофон», вне тела подменю
        let pointer = (500 + root.width - 16, 500 + top + height / 2);
        assert!(
            sub.hit(pointer.0 - origin.0, pointer.1 - origin.1)
                .is_none()
        );
        assert_eq!(initial_hover(&sub, origin, pointer), Some(0));
    }

    /// Если подменю раскрылось прямо под курсором, подсвечивается пункт под ним.
    #[test]
    fn submenu_hover_follows_pointer() {
        let root = Panel::new(entries(&state()), 96, i32::MAX);
        let sub = Panel::new(root.entries[MICROPHONE].children.clone(), 96, i32::MAX);
        let origin = (500, 500);
        let (top, height) = sub.row(1);
        let pointer = (origin.0 + 40, origin.1 + top + height / 2);
        assert_eq!(initial_hover(&sub, origin, pointer), Some(1));
    }

    /// Наведение сообщает, сменился ли пункт: повтор того же пункта не перерисовывает меню.
    #[test]
    fn set_hover_reports_only_real_changes() {
        let panel = Panel::new(entries(&state()), 96, i32::MAX);
        let mut level = Level::new(panel, (0, 0), std::ptr::null_mut());
        assert!(level.set_hover(Some(0)));
        assert!(!level.set_hover(Some(0)));
        assert!(level.set_hover(Some(1)));
        assert_eq!(level.hover.current, Some(1));
    }

    #[test]
    fn digits_highlight_in_focused_level_and_enter_applies_without_closing() {
        let mut s = session_for(&state());
        press(&mut s, &[KEY_3]);
        assert_eq!(s.root.hover.current, Some(2), "«3» — автозапуск");
        press(&mut s, &[VK_NUMPAD1]);
        assert_eq!(s.root.hover.current, Some(MICROPHONE));
        assert_eq!(sub_index(&s), None, "цифра не открывает подменю");

        press(&mut s, &[VK_RETURN]);
        assert_eq!(sub_index(&s), Some(MICROPHONE));
        assert_eq!(s.focus, Focus::Sub);
        press(&mut s, &[KEY_2]);
        assert_eq!(sub_hover(&s), Some(1), "«2» в подменю — первый микрофон");
        assert_eq!(s.root.hover.current, Some(MICROPHONE), "корень не тронут");

        press(&mut s, &[VK_RETURN]);
        assert_eq!(
            s.pending,
            Some(TrayCommand::SetMicrophone(Some("Гарнитура".into())))
        );
        assert_eq!(s.done, None, "настройка меню не закрывает");

        press(&mut s, &[VK_ESCAPE]);
        assert_eq!(sub_index(&s), None, "Esc в подменю — назад");
        assert_eq!(s.focus, Focus::Root);
        assert_eq!(s.done, None);
        press(&mut s, &[VK_ESCAPE]);
        assert_eq!(s.done, Some(None), "Esc в корне закрывает");
    }

    #[test]
    fn root_digit_on_other_item_closes_open_submenu() {
        let mut s = session_for(&state());
        press(&mut s, &[KEY_1, VK_RIGHT]);
        assert_eq!(sub_index(&s), Some(MICROPHONE));
        // фокус вернулся в корень (мышью), подменю ещё открыто
        s.focus = Focus::Root;
        press(&mut s, &[KEY_1]);
        assert_eq!(
            sub_index(&s),
            Some(MICROPHONE),
            "тот же пункт — подменю остаётся"
        );
        press(&mut s, &[KEY_3]);
        assert_eq!(s.root.hover.current, Some(2));
        assert_eq!(sub_index(&s), None, "другой пункт закрывает подменю");
    }

    #[test]
    fn missing_or_disabled_number_changes_nothing() {
        let mut gone = state();
        gone.devices = vec!["Гарнитура".into()];
        gone.microphone = Some("Ушедший".into());
        let mut s = session_for(&gone);
        press(&mut s, &[KEY_1, VK_RETURN]);
        assert_eq!(sub_hover(&s), Some(0));
        // «3» — отключённый микрофон
        press(&mut s, &[KEY_3]);
        assert_eq!(sub_hover(&s), Some(0));
        press(&mut s, &[0x39]);
        assert_eq!(sub_hover(&s), Some(0));
        press(&mut s, &[VK_ESCAPE, 0x39]);
        assert_eq!(s.root.hover.current, Some(MICROPHONE));
    }

    #[test]
    fn key_capture_and_exit_close_menu_with_command() {
        let mut s = session_for(&state());
        press(&mut s, &[0x35, VK_RETURN, KEY_2, VK_RETURN]);
        assert_eq!(s.done, Some(Some(TrayCommand::ChangeMenuHotkey)));
        let mut s = session_for(&state());
        press(&mut s, &[0x35, VK_RETURN, KEY_1, VK_RETURN]);
        assert_eq!(s.done, Some(Some(TrayCommand::ChangeHotkey)));
        let mut s = session_for(&state());
        press(&mut s, &[0x36, VK_RETURN]);
        assert_eq!(s.done, Some(Some(TrayCommand::Exit)));
        assert_eq!(s.pending, None);
    }

    #[test]
    fn autostart_toggles_but_chosen_value_is_not_chosen_again() {
        let mut s = session_for(&state());
        press(&mut s, &[KEY_3, VK_RETURN]);
        assert_eq!(s.pending, Some(TrayCommand::ToggleAutostart));
        assert_eq!(s.done, None);
        // «Системный по умолчанию» уже выбран
        let mut s = session_for(&state());
        press(&mut s, &[KEY_1, VK_RETURN, VK_RETURN]);
        assert_eq!(s.pending, None);
        assert_eq!(s.done, None);
    }

    #[test]
    fn rebuild_keeps_hover_open_submenu_and_focus() {
        let mut s = session_for(&state());
        press(&mut s, &[KEY_1, VK_RETURN, KEY_2]);
        let mut chosen = state();
        chosen.microphone = Some("Гарнитура".into());
        s.rebuild(&chosen);
        assert_eq!(s.root.hover.current, Some(MICROPHONE));
        assert_eq!(s.root.hover.open, Some(MICROPHONE));
        assert_eq!(s.focus, Focus::Sub);
        assert_eq!(sub_hover(&s), Some(1));
        let (_, level) = s.sub.as_ref().unwrap();
        assert!(level.panel.entries[1].checked, "галочка на новом месте");
        assert!(!level.panel.entries[0].checked);
    }

    #[test]
    fn rebuild_resizes_menu_for_longer_labels() {
        let mut s = session_for(&state());
        let before = s.root.panel.width;
        let mut long = state();
        long.hotkey = "Ctrl + Alt + Shift + Пробел".into();
        long.menu_hotkey = Some("Ctrl + Alt + Shift + Правая кнопка мыши".into());
        press(&mut s, &[0x35, VK_RETURN]);
        let sub_before = s.sub.as_ref().unwrap().1.panel.width;
        s.rebuild(&long);
        assert_eq!(s.root.panel.width, before, "корень тот же");
        assert!(s.sub.as_ref().unwrap().1.panel.width > sub_before);
    }

    #[test]
    fn diagonal_path_to_submenu_keeps_it_open_for_a_while() {
        let mut s = session_for(&state());
        let (ox, oy) = s.root.origin;
        let (top, height) = s.root.panel.row(MICROPHONE);
        let start = (ox + 40, oy + top + height / 2);
        s.on_pointer(start.0, start.1);
        assert_eq!(sub_index(&s), Some(MICROPHONE));
        // к подменю наискосок через «Режим памяти»
        let toward = (ox + s.root.panel.width - 20, start.1 + height);
        assert!(!s.on_pointer(toward.0, toward.1));
        assert_eq!(sub_index(&s), Some(MICROPHONE), "подменю ждёт курсор");
        // время вышло — меню догоняет курсор
        assert!(s.settle());
        assert_eq!(sub_index(&s), Some(1));

        // прямо вниз — переключение сразу
        let mut s = session_for(&state());
        s.on_pointer(start.0, start.1);
        s.on_pointer(start.0, start.1 + height);
        assert_eq!(sub_index(&s), Some(1));
    }
}
