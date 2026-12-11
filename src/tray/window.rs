//! Окна меню трея: корневое принимает мышь и клавиатуру, подменю — только рисуется.
//! Цикл сообщений свой, как у `TrackPopupMenu`: пока меню открыто, окно приложения живёт.

use std::cell::RefCell;
use std::ptr::{null, null_mut};
use std::time::Instant;

use windows_sys::Win32::Foundation::{HWND, LPARAM, LRESULT, POINT, RECT, WPARAM};
use windows_sys::Win32::Graphics::Gdi::*;
use windows_sys::Win32::System::LibraryLoader::GetModuleHandleW;
use windows_sys::Win32::UI::HiDpi::{GetDpiForMonitor, MDT_EFFECTIVE_DPI};
use windows_sys::Win32::UI::Input::KeyboardAndMouse::*;
use windows_sys::Win32::UI::WindowsAndMessaging::*;

use super::TrayCommand;
use super::menu::{Entry, Hover, Kind, Panel, margin, submenu_offset};
use crate::theme;

const CLASS: &str = "VoiceBridgeMenu";
const TIMER: usize = 1;
const FRAME_MS: u32 = 16;

#[derive(Clone, Copy, PartialEq, Eq)]
enum Focus {
    Root,
    Sub,
}

struct Level {
    panel: Panel,
    /// Левый верхний угол меню на экране (без поля под тень).
    origin: (i32, i32),
    hover: Hover,
    changed: Instant,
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

fn animate() -> bool {
    theme::animations_enabled()
}

/// Какой пункт подменю подсветить сразу после открытия: под курсором, иначе первый
/// доступный — как в системном меню, чтобы подменю не появлялось «пустым».
fn initial_hover(panel: &Panel, origin: (i32, i32), pointer: (i32, i32)) -> Option<usize> {
    panel
        .hit(pointer.0 - origin.0, pointer.1 - origin.1)
        .filter(|&row| panel.entries[row].selectable())
        .or_else(|| panel.entries.iter().position(Entry::selectable))
}

impl Level {
    fn new(panel: Panel, origin: (i32, i32), window: HWND) -> Level {
        Level {
            panel,
            origin,
            hover: Hover {
                t: 1.0,
                ..Hover::default()
            },
            changed: Instant::now(),
            window,
        }
    }

    fn contains(&self, x: i32, y: i32) -> bool {
        let (ox, oy) = self.origin;
        x >= ox && x < ox + self.panel.width && y >= oy && y < oy + self.panel.height
    }

    fn row_at(&self, x: i32, y: i32) -> Option<usize> {
        self.panel.hit(x - self.origin.0, y - self.origin.1)
    }

    fn set_hover(&mut self, row: Option<usize>) {
        if self.hover.current == row {
            return;
        }
        self.hover.previous = self.hover.current;
        self.hover.current = row;
        self.hover.t = if animate() { 0.0 } else { 1.0 };
        self.changed = Instant::now();
    }

    /// Двигает переход наведения. Возвращает, не закончился ли он.
    fn advance(&mut self) -> bool {
        if self.hover.t >= 1.0 {
            return false;
        }
        let t = (self.changed.elapsed().as_millis() as f32 / theme::DURATION_HOVER as f32).min(1.0);
        self.hover.t = theme::ease_out(t);
        if t >= 1.0 {
            self.hover.t = 1.0;
            self.hover.previous = None;
        }
        self.hover.t < 1.0
    }

    fn present(&self) {
        let canvas = self.panel.paint(self.hover);
        let m = margin(self.panel.dpi);
        // SAFETY: окно создано этим потоком и живёт до конца сессии.
        unsafe { canvas.present(self.window, self.origin.0 - m, self.origin.1 - m, 255) };
    }
}

impl Session {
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

    fn close_sub(&mut self) {
        if self.sub.take().is_some() {
            self.root.hover.open = None;
            // SAFETY: окно подменю живёт до конца сессии.
            unsafe { ShowWindow(self.sub_window, SW_HIDE) };
        }
        self.focus = Focus::Root;
    }

    fn open_sub(&mut self, index: usize, select_first: bool) {
        if matches!(&self.sub, Some((open, _)) if *open == index) {
            // подменю уже открыто наведением; щелчок делает его активным
            if select_first {
                if let Some((_, level)) = self.sub.as_mut() {
                    let hover = initial_hover(&level.panel, level.origin, cursor());
                    level.set_hover(hover);
                    level.hover.t = 1.0;
                }
                self.focus = Focus::Sub;
            }
            return;
        }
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
        let mut level = Level::new(panel, (x, y), self.sub_window);
        let hover = initial_hover(&level.panel, level.origin, cursor());
        level.set_hover(hover);
        level.hover.t = 1.0;
        self.root.hover.open = Some(index);
        let m = margin(dpi);
        let canvas = level.panel.paint(level.hover);
        // SAFETY: окно подменю живёт до конца сессии.
        unsafe {
            SetWindowPos(
                self.sub_window,
                HWND_TOPMOST,
                x - m,
                y - m,
                canvas.width as i32,
                canvas.height as i32,
                SWP_NOACTIVATE | SWP_SHOWWINDOW,
            );
        }
        self.sub = Some((index, level));
        if select_first {
            self.focus = Focus::Sub;
        }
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
            Kind::Submenu => self.open_sub(row, true),
            Kind::Item => self.done = Some(entry.action),
            Kind::Separator => {}
        }
    }

    fn on_pointer(&mut self, x: i32, y: i32) {
        if self.pointer == (x, y) {
            return;
        }
        self.pointer = (x, y);
        let in_sub = self.sub.as_ref().is_some_and(|(_, l)| l.contains(x, y));
        if in_sub {
            let row = self.sub.as_ref().and_then(|(_, l)| l.row_at(x, y));
            if let Some((_, level)) = self.sub.as_mut() {
                level.set_hover(row.filter(|&r| level.panel.entries[r].selectable()));
            }
            self.focus = Focus::Sub;
        } else if self.root.contains(x, y) {
            let row = self
                .root
                .row_at(x, y)
                .filter(|&r| self.root.panel.entries[r].selectable());
            self.root.set_hover(row);
            self.focus = Focus::Root;
            match row.map(|r| (r, self.root.panel.entries[r].kind.clone())) {
                Some((r, Kind::Submenu)) => self.open_sub(r, false),
                _ => self.close_sub(),
            }
        } else {
            self.root.set_hover(None);
            if let Some((_, level)) = self.sub.as_mut() {
                level.set_hover(None);
            }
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
            VK_LEFT if self.focus == Focus::Sub => self.close_sub(),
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

    /// Двигает переходы наведения. Возвращает, идёт ли ещё анимация.
    fn advance(&mut self) -> bool {
        let root = self.root.advance();
        let sub = self.sub.as_mut().is_some_and(|(_, l)| l.advance());
        root || sub
    }
}

fn cursor() -> (i32, i32) {
    let mut point = POINT { x: 0, y: 0 };
    // SAFETY: выходная структура своего размера.
    unsafe { GetCursorPos(&mut point) };
    (point.x, point.y)
}

fn schedule(window: HWND) {
    // SAFETY: таймер своего окна.
    unsafe { SetTimer(window, TIMER, FRAME_MS, None) };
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
            if with_session(|s| {
                s.on_pointer(x, y);
                s.repaint();
                s.root.hover.t < 1.0 || s.sub.as_ref().is_some_and(|(_, l)| l.hover.t < 1.0)
            }) == Some(true)
            {
                schedule(window);
            }
            0
        }
        WM_LBUTTONDOWN | WM_RBUTTONDOWN | WM_MBUTTONDOWN => {
            let (x, y) = cursor();
            with_session(|s| {
                let inside =
                    s.root.contains(x, y) || s.sub.as_ref().is_some_and(|(_, l)| l.contains(x, y));
                if !inside {
                    s.done = Some(None);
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
            if with_session(|s| {
                s.on_key(wparam as u16);
                s.repaint();
                s.root.hover.t < 1.0 || s.sub.as_ref().is_some_and(|(_, l)| l.hover.t < 1.0)
            }) == Some(true)
            {
                schedule(window);
            }
            0
        }
        WM_TIMER if wparam == TIMER => {
            let busy = with_session(|s| {
                let busy = s.advance();
                s.repaint();
                busy
            });
            if busy != Some(true) {
                // SAFETY: таймер своего окна.
                unsafe { KillTimer(window, TIMER) };
            }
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

/// Показывает меню у курсора и ждёт выбора.
pub(super) fn run(app_window: HWND, entries: Vec<Entry>) -> Option<TrayCommand> {
    let class = wide(CLASS);
    let (cx, cy) = cursor();
    let (work, dpi) = monitor_at(cx, cy);
    let panel = Panel::new(entries, dpi, work.right - work.left);
    let m = margin(dpi);

    // как у системного меню: от курсора вправо и вниз, у края — в другую сторону
    let mut x = cx;
    let mut y = cy;
    if x + panel.width > work.right {
        x = cx - panel.width;
    }
    if y + panel.height > work.bottom {
        y = cy - panel.height;
    }
    x = x.max(work.left).min(work.right - panel.width);
    y = y.max(work.top).min(work.bottom - panel.height);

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
            return None;
        }
        let root = Level::new(panel, (x, y), root_window);
        let (width, height) = (root.panel.width + 2 * m, root.panel.height + 2 * m);
        SESSION.with_borrow_mut(|slot| {
            *slot = Some(Session {
                root,
                sub: None,
                sub_window,
                focus: Focus::Root,
                pointer: (cx, cy),
                work,
                done: None,
            })
        });
        SetWindowPos(
            root_window,
            HWND_TOPMOST,
            x - m,
            y - m,
            width,
            height,
            SWP_NOACTIVATE,
        );
        with_session(|s| s.repaint());
        ShowWindow(root_window, SW_SHOW);
        // без этого меню не закрывается щелчком мимо
        SetForegroundWindow(root_window);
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
            if SESSION.with(|cell| {
                cell.try_borrow()
                    .ok()
                    .is_none_or(|s| s.as_ref().is_none_or(|s| s.done.is_some()))
            }) {
                break;
            }
        }
        let result = SESSION.with_borrow_mut(|slot| slot.take().and_then(|s| s.done).flatten());
        ReleaseCapture();
        DestroyWindow(sub_window);
        DestroyWindow(root_window);
        PostMessageW(app_window, WM_NULL, 0, 0);
        result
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
            autostart: false,
            memory_mode: MemoryMode::KeepLoaded,
            microphone: None,
            devices: vec!["Гарнитура".into(), "Встроенный".into()],
        }
    }

    /// Подменю, открытое наведением на «>», сразу показывает наведение на первый пункт,
    /// даже если курсор остался на родительском пункте.
    #[test]
    fn submenu_opens_with_first_item_hovered() {
        let root = Panel::new(entries(&state()), 96, i32::MAX);
        let sub = Panel::new(root.entries[1].children.clone(), 96, i32::MAX);
        let origin = (500, 500);
        let (top, height) = root.row(1);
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
        let sub = Panel::new(root.entries[1].children.clone(), 96, i32::MAX);
        let origin = (500, 500);
        let (top, height) = sub.row(1);
        let pointer = (origin.0 + 40, origin.1 + top + height / 2);
        assert_eq!(initial_hover(&sub, origin, pointer), Some(1));
    }
}
