//! Окна меню трея: корневое принимает мышь и клавиатуру, подменю — только рисуется.
//! Цикл сообщений свой, как у `TrackPopupMenu`: пока меню открыто, окно приложения живёт.

use std::cell::{Cell, RefCell};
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
    DigitAction, Entry, Hover, Kind, NumberInput, Panel, SUBMENU_GRACE_MS, SubmenuSide, entries,
    in_safe_triangle, margin, submenu_offset, submenu_side,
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
    /// С какой стороны раскрыто (или раскроется) подменю: выбирается при открытии и не меняется,
    /// пока оно открыто, в том числе при перестройке меню.
    sub_side: SubmenuSide,
    /// Правый край корня держится на месте при смене ширины: меню открыто влево от курсора
    /// или прижато к правому краю рабочей области.
    anchor_right: bool,
}

thread_local! {
    static SESSION: RefCell<Option<Session>> = const { RefCell::new(None) };
    /// Закрытие, которое не дошло до сессии, пока та была занята: доходит после освобождения.
    static CLOSE_LATER: Cell<bool> = const { Cell::new(false) };
}

fn wide(text: &str) -> Vec<u16> {
    text.encode_utf16().chain([0]).collect()
}

fn with_session<R>(f: impl FnOnce(&mut Session) -> R) -> Option<R> {
    // вложенные сообщения во время вызова Win32 не должны падать на повторном заимствовании
    SESSION.with(|cell| cell.try_borrow_mut().ok()?.as_mut().map(f))
}

/// Просит закрыть меню (потеря активации или захвата мыши). Сессия занята — просьба
/// запоминается, и цикл меню закроет его, как только заимствование освободится.
fn request_close(cell: &RefCell<Option<Session>>, later: &Cell<bool>) {
    let closed = cell.try_borrow_mut().ok().and_then(|mut slot| {
        slot.as_mut().map(|s| {
            if s.done.is_none() {
                s.done = Some(None);
            }
        })
    });
    if closed.is_none() {
        later.set(true);
    }
}

/// Перестраивает меню по `fresh` (если есть) и по ранее отложенному состоянию. Сессия занята —
/// самое новое состояние остаётся в `later` до следующей попытки, перестройка не теряется.
fn rebuild_or_defer(
    cell: &RefCell<Option<Session>>,
    later: &mut Option<MenuState>,
    fresh: Option<MenuState>,
) {
    if fresh.is_some() {
        *later = fresh;
    }
    let Some(state) = later.take() else { return };
    let rebuilt = cell.try_borrow_mut().ok().and_then(|mut slot| {
        slot.as_mut().map(|s| {
            s.rebuild(&state);
            s.repaint();
        })
    });
    if rebuilt.is_none() {
        *later = Some(state);
    }
}

/// Пора ли выйти из цикла меню. Сессия занята — меню не закрывается (проверка повторится),
/// если только закрытие не отложено.
fn should_exit(cell: &RefCell<Option<Session>>, later: &Cell<bool>) -> bool {
    match cell.try_borrow() {
        Ok(slot) => later.get() || slot.as_ref().is_none_or(|s| s.done.is_some()),
        Err(_) => later.get(),
    }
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
            sub_side: SubmenuSide::Right,
            anchor_right: false,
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
    /// `side` — уже выбранная сторона; `None` — выбрать: слева, если там есть место.
    fn sub_level(&self, index: usize, side: Option<SubmenuSide>) -> (Level, SubmenuSide) {
        let dpi = self.root.panel.dpi;
        let entries = self.root.panel.entries[index].children.clone();
        let panel = Panel::new(entries, dpi, self.work.right - self.work.left);
        let side = side.unwrap_or_else(|| {
            let overlap = super::menu::scale(crate::theme::SPACE_1, dpi);
            submenu_side(self.root.origin.0, panel.width, self.work.left, overlap)
        });
        let (dx, dy) = submenu_offset(&self.root.panel, index, &panel, side);
        let at = fit_in_work(
            self.work,
            (panel.width, panel.height),
            (self.root.origin.0 + dx, self.root.origin.1 + dy),
        );
        (Level::new(panel, at, self.sub_window), side)
    }

    /// Сторона, с которой откроется (или уже открыто) подменю пункта `index`.
    fn side_for(&self, index: usize) -> SubmenuSide {
        match &self.sub {
            Some((open, _)) if *open == index => self.sub_side,
            _ => self.sub_level(index, None).1,
        }
    }

    /// Возвращает, открылось ли подменю этим вызовом.
    fn open_sub(&mut self, index: usize, select_first: bool) -> bool {
        self.open_sub_at(index, select_first, cursor())
    }

    /// `pointer` — где мышь: при открытии с клавиатуры или щелчком (`select_first`) подсвечен
    /// первый пункт подменю, а не тот, что оказался под неподвижной мышью.
    fn open_sub_at(&mut self, index: usize, select_first: bool, pointer: (i32, i32)) -> bool {
        if matches!(&self.sub, Some((open, _)) if *open == index) {
            // подменю уже открыто наведением; щелчок делает его активным
            if select_first {
                let mut changed = false;
                if let Some((_, level)) = self.sub.as_mut() {
                    let hover = level.panel.entries.iter().position(Entry::selectable);
                    changed = level.set_hover(hover);
                }
                self.focus = Focus::Sub;
                return changed;
            }
            return false;
        }
        let (mut level, side) = self.sub_level(index, None);
        let hover = if select_first {
            level.panel.entries.iter().position(Entry::selectable)
        } else {
            initial_hover(&level.panel, level.origin, pointer)
        };
        level.set_hover(hover);
        self.sub_side = side;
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
                Some(command) if command.is_toggle() => self.pending = Some(command),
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
        let old_width = self.root.panel.width;
        self.root.panel = panel;
        self.root.hover.current = current;
        self.root.origin = rebuilt_origin(
            self.work,
            self.root.origin,
            old_width,
            (self.root.panel.width, self.root.panel.height),
            self.anchor_right,
        );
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
        // сторона остаётся той, что выбрана при открытии
        let (mut level, _) = self.sub_level(index, Some(self.sub_side));
        level.hover.current = keep_row(&level.panel, old.hover.current);
        level.place(SWP_SHOWWINDOW);
        self.root.hover.open = Some(index);
        self.sub = Some((index, level));
    }

    /// Цифра подсвечивает пункт с номером в уровне, где фокус; та же цифра ещё раз — Enter на нём
    /// (подменю открывается с фокусом внутри, настройка переключается). Первая цифра подменю не
    /// открывает, а подсветка другого пункта корня закрывает открытое подменю.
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
        let Some(action) = self.numbers.on_digit(digit, at, count) else {
            return;
        };
        let (DigitAction::Highlight(number) | DigitAction::Activate(number)) = action;
        let Some(level) = self.level_mut(focus) else {
            return;
        };
        let Some(row) = level
            .panel
            .index_of(number)
            .filter(|&r| level.panel.entries[r].selectable())
        else {
            // пункта нет или он недоступен: ничего не меняется, и повтор уже не повтор
            self.numbers.reset();
            return;
        };
        match action {
            DigitAction::Highlight(_) => {
                level.set_hover(Some(row));
                if focus == Focus::Root && self.root.hover.open != Some(row) {
                    self.close_sub();
                }
            }
            DigitAction::Activate(_) => self.choose(focus, row),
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
            if changed {
                self.numbers.reset();
            }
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
            if changed {
                self.numbers.reset();
            }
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

    #[cfg(test)]
    fn on_key(&mut self, vk: u16) {
        self.on_key_event(vk, false, false);
    }

    /// `repeat` — автоповтор зажатой клавиши (Enter, Пробел и цифра им не срабатывают заново),
    /// `modified` — зажаты Ctrl, Alt, Win или Shift (цифра с ними пункт не выбирает).
    fn on_key_event(&mut self, vk: u16, repeat: bool, modified: bool) {
        if repeat && matches!(vk, VK_RETURN | VK_SPACE) {
            return;
        }
        if let Some(digit) = digit_of(vk) {
            // автоповтор зажатой цифры не считается повтором: иначе удержание было бы рядом Enter
            if repeat {
                return;
            }
            // цифра с модификатором пункт не выбирает и рвёт цепочку повторов
            if modified {
                self.numbers.reset();
            } else {
                self.on_digit(digit);
            }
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
            VK_RETURN | VK_SPACE => {
                let focus = self.focus;
                let row = self.level_mut(focus).and_then(|l| l.hover.current);
                if let Some(row) = row {
                    self.choose(focus, row);
                }
            }
            VK_LEFT | VK_RIGHT => self.on_horizontal(vk == VK_LEFT),
            _ => {}
        }
    }

    /// Стрелка в сторону подменю открывает его у пункта со стрелкой, в обратную — закрывает.
    /// Подменю слева — «←» открывает, «→» закрывает; раскрытое справа (нет места) — наоборот.
    fn on_horizontal(&mut self, left: bool) {
        let toward_sub = |side: SubmenuSide| (side == SubmenuSide::Left) == left;
        match self.focus {
            Focus::Sub => {
                if !toward_sub(self.sub_side) {
                    self.close_sub();
                }
            }
            Focus::Root => {
                let Some(row) = self.root.hover.current else {
                    return;
                };
                if self.entry_kind(Focus::Root, row) == Some(Kind::Submenu)
                    && toward_sub(self.side_for(row))
                {
                    self.choose(Focus::Root, row);
                }
            }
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

/// Левый верхний угол окна размера `size`, сдвинутый в рабочую область `work`; не помещается —
/// прижато к левому и верхнему краю, чтобы начало меню было видно.
pub(super) fn fit_in_work(work: RECT, size: (i32, i32), at: (i32, i32)) -> (i32, i32) {
    (
        at.0.min(work.right - size.0).max(work.left),
        at.1.min(work.bottom - size.1).max(work.top),
    )
}

/// Где поставить меню у курсора, как у системного: вправо и вниз, у края — в другую сторону.
/// Возвращает угол и «правый ли край держать при смене ширины» (меню открыто влево от курсора).
fn pointer_position(cursor: (i32, i32), size: (i32, i32), work: RECT) -> ((i32, i32), bool) {
    let flip_x = cursor.0 + size.0 > work.right;
    let x = if flip_x { cursor.0 - size.0 } else { cursor.0 };
    let y = if cursor.1 + size.1 > work.bottom {
        cursor.1 - size.1
    } else {
        cursor.1
    };
    (fit_in_work(work, size, (x, y)), flip_x)
}

/// Угол корня после смены размера: меню, прижатое к правому краю (`anchor_right`), сохраняет
/// правый край, остальные — левый; в рабочей области удерживаются.
fn rebuilt_origin(
    work: RECT,
    origin: (i32, i32),
    old_width: i32,
    size: (i32, i32),
    anchor_right: bool,
) -> (i32, i32) {
    let x = if anchor_right {
        origin.0 + old_width - size.0
    } else {
        origin.0
    };
    fit_in_work(work, size, (x, origin.1))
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
        // Alt зажат — приходит WM_SYSKEYDOWN: цифра с Alt обрабатывается так же, как с Ctrl
        // остальные Alt-сочетания (Alt+F4, Alt+Пробел) остаются системе
        WM_SYSKEYDOWN if digit_of(wparam as u16).is_none() => unsafe {
            // SAFETY: обычная обработка сообщения системой.
            DefWindowProcW(window, message, wparam, lparam)
        },
        WM_KEYDOWN | WM_SYSKEYDOWN => {
            // бит 30 lParam — клавиша уже была нажата: автоповтор
            let repeat = lparam & (1 << 30) != 0;
            let modified = [VK_CONTROL, VK_MENU, VK_LWIN, VK_RWIN, VK_SHIFT]
                .into_iter()
                // SAFETY: простой запрос состояния клавиши.
                .any(|key| unsafe { GetKeyState(key as i32) } < 0);
            with_session(|s| {
                s.on_key_event(wparam as u16, repeat, modified);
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
            SESSION.with(|cell| CLOSE_LATER.with(|later| request_close(cell, later)));
            0
        }
        WM_CAPTURECHANGED => {
            // мышь забрало другое окно: меню закрывается, как обычное
            SESSION.with(|cell| CLOSE_LATER.with(|later| request_close(cell, later)));
            0
        }
        WM_ERASEBKGND => 1,
        // SAFETY: остальное обрабатывает система.
        _ => unsafe { DefWindowProcW(window, message, wparam, lparam) },
    }
}

/// Закрыть открытое меню извне. Вызывается из окна приложения, пока идёт цикл меню.
pub(super) fn close_open() {
    SESSION.with(|cell| CLOSE_LATER.with(|later| request_close(cell, later)));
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
pub(super) fn take_foreground(window: HWND) {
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

pub(super) fn monitor_at(x: i32, y: i32) -> (RECT, i32) {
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
    let mut anchor_right = false;
    let (work, panel, (x, y)) = at_icon.unwrap_or_else(|| {
        let (work, dpi) = monitor_at(cx, cy);
        let panel = Panel::new(entries(state), dpi, work.right - work.left);
        let (at, flipped) = pointer_position((cx, cy), (panel.width, panel.height), work);
        anchor_right = flipped;
        (work, panel, at)
    });
    // меню у значка у правого края рабочей области: правый край остаётся на месте
    anchor_right |= x + panel.width >= work.right;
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
            // созданное окно не оставляем висеть
            for window in [root_window, sub_window] {
                if !window.is_null() {
                    DestroyWindow(window);
                }
            }
            return MenuOutcome::default();
        }
        let mut root = Level::new(panel, (x, y), root_window);
        if from_keyboard {
            // Способ открытия не зависит от того, удалось ли получить прямоугольник значка.
            root.hover.current = root.panel.index_of(1);
        }
        root.place(0);
        let mut session = Session::new(root, sub_window, work, (cx, cy));
        session.anchor_right = anchor_right;
        SESSION.with_borrow_mut(|slot| *slot = Some(session));
        with_session(|s| s.repaint());
        ShowWindow(root_window, SW_SHOW);
        // без этого меню не закрывается щелчком мимо и не получает клавиши
        take_foreground(root_window);
        SetFocus(root_window);
        SetCapture(root_window);
        // оболочка могла оставить «крутящийся» курсор после щелчка по значку
        SetCursor(LoadCursorW(null_mut(), IDC_ARROW));

        CLOSE_LATER.set(false);
        let mut later: Option<MenuState> = None;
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
            let fresh = with_session(|s| s.pending.take())
                .flatten()
                .map(&mut *apply);
            SESSION.with(|cell| rebuild_or_defer(cell, &mut later, fresh));
            if SESSION.with(|cell| CLOSE_LATER.with(|close| should_exit(cell, close))) {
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
            ignore_until_reboot: false,
            ignored_apps: 0,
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

    /// Подменю, открытое с клавиатуры (или щелчком), сразу подсвечивает первый пункт, даже если
    /// неподвижная мышь оказалась над другим; открытое наведением — берёт пункт под мышью.
    #[test]
    fn submenu_opens_with_first_item_hovered_unless_pointer_opened_it() {
        let mut s = session_for(&state());
        s.root.hover.current = Some(MICROPHONE);
        let (level, _) = s.sub_level(MICROPHONE, None);
        let (top, height) = level.panel.row(2);
        let pointer = (level.origin.0 + 40, level.origin.1 + top + height / 2);
        assert_eq!(initial_hover(&level.panel, level.origin, pointer), Some(2));

        s.open_sub_at(MICROPHONE, true, pointer);
        assert_eq!(sub_hover(&s), Some(0), "с клавиатуры — первый пункт");
        assert_eq!(s.focus, Focus::Sub);

        let mut s = session_for(&state());
        s.open_sub_at(MICROPHONE, false, pointer);
        assert_eq!(sub_hover(&s), Some(2), "наведением — пункт под мышью");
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
        press(&mut s, &[KEY_1, VK_LEFT]);
        assert_eq!(sub_index(&s), Some(MICROPHONE));
        // фокус вернулся в корень (мышью), подменю ещё открыто
        s.focus = Focus::Root;
        press(&mut s, &[KEY_1]);
        assert_eq!(
            sub_index(&s),
            Some(MICROPHONE),
            "тот же пункт — подменю остаётся"
        );
        assert_eq!(
            s.focus,
            Focus::Root,
            "первая цифра подменю не делает активным"
        );
        // повторная «1» — Enter: открытое наведением подменю становится активным
        press(&mut s, &[KEY_1]);
        assert_eq!(sub_index(&s), Some(MICROPHONE));
        assert_eq!(s.focus, Focus::Sub);
        s.focus = Focus::Root;
        press(&mut s, &[KEY_3]);
        assert_eq!(s.root.hover.current, Some(2));
        assert_eq!(sub_index(&s), None, "другой пункт закрывает подменю");
    }

    #[test]
    fn repeated_digit_opens_submenu_with_focus_inside() {
        let mut s = session_for(&state());
        press(&mut s, &[KEY_2]);
        assert_eq!(s.root.hover.current, Some(1));
        assert_eq!(sub_index(&s), None, "первая цифра только подсвечивает");
        press(&mut s, &[KEY_2]);
        assert_eq!(sub_index(&s), Some(1), "вторая — Enter: подменю открыто");
        assert_eq!(s.focus, Focus::Sub);
        assert_eq!(sub_hover(&s), Some(0), "первый пункт подменю подсвечен");
        assert_eq!(s.done, None);
    }

    #[test]
    fn repeated_digit_toggles_setting_every_time_and_keeps_menu_open() {
        let mut s = session_for(&state());
        press(&mut s, &[KEY_3]);
        assert_eq!(s.pending, None, "первая цифра ничего не переключает");
        press(&mut s, &[KEY_3]);
        assert_eq!(s.pending.take(), Some(TrayCommand::ToggleAutostart));
        press(&mut s, &[KEY_3]);
        assert_eq!(s.pending.take(), Some(TrayCommand::ToggleAutostart));
        assert_eq!(s.done, None, "меню не закрывается");
    }

    #[test]
    fn ignore_toggle_works_when_checked_and_app_picker_closes_menu() {
        let mut chosen = state();
        chosen.ignore_until_reboot = true;
        chosen.ignored_apps = 2;
        let mut s = session_for(&chosen);
        press(&mut s, &[0x36, 0x36, KEY_1, KEY_1]);
        assert_eq!(s.pending, Some(TrayCommand::ToggleIgnoreHotkey));
        assert_eq!(s.done, None, "переключатель оставляет меню открытым");

        let mut s = session_for(&chosen);
        press(&mut s, &[0x36, 0x36, KEY_2, KEY_2]);
        assert_eq!(s.done, Some(Some(TrayCommand::OpenIgnoredApps)));
        assert_eq!(
            s.pending, None,
            "окно списка открывается после закрытия меню"
        );
    }

    #[test]
    fn digits_in_opened_submenu_belong_to_it_and_first_one_is_not_a_repeat() {
        let mut s = session_for(&state());
        press(&mut s, &[KEY_2, KEY_2, KEY_2]);
        assert_eq!(
            sub_hover(&s),
            Some(1),
            "«2» в подменю подсвечивает второй пункт"
        );
        assert_eq!(
            s.pending, None,
            "первая цифра в подменю не повтор открывшей"
        );
        press(&mut s, &[KEY_2]);
        assert_eq!(
            s.pending,
            Some(TrayCommand::SetMemoryMode(
                crate::config::MemoryMode::UnloadIdle
            ))
        );
        assert_eq!(s.done, None);
        assert_eq!(s.focus, Focus::Sub);
    }

    #[test]
    fn digit_after_other_key_or_mouse_hover_change_is_not_a_repeat() {
        // стрелки между цифрами
        let mut s = session_for(&state());
        press(&mut s, &[KEY_3, VK_UP, VK_DOWN, KEY_3]);
        assert_eq!(s.root.hover.current, Some(2));
        assert_eq!(s.pending, None);
        // мышь увела подсветку и вернула
        let mut s = session_for(&state());
        press(&mut s, &[KEY_3]);
        let at = |s: &Session, row: usize| {
            let (top, height) = s.root.panel.row(row);
            (s.root.origin.0 + 40, s.root.origin.1 + top + height / 2)
        };
        let (x, y) = at(&s, 6);
        s.track(x, y, false);
        let (x, y) = at(&s, 2);
        s.track(x, y, false);
        press(&mut s, &[KEY_3]);
        assert_eq!(s.pending, None, "после мыши цифра — первое нажатие");
        press(&mut s, &[KEY_3]);
        assert_eq!(s.pending, Some(TrayCommand::ToggleAutostart));
    }

    #[test]
    fn modified_or_auto_repeated_digit_is_not_a_repeat() {
        let mut s = session_for(&state());
        // «3, Alt+3, 3» и «3, Ctrl+3, 3»: цифра с модификатором рвёт повтор, третья — подсветка
        for _ in 0..2 {
            s.on_key_event(KEY_3, false, false);
            s.on_key_event(KEY_3, false, true);
            s.on_key_event(KEY_3, false, false);
            assert_eq!(s.pending, None, "цифра с модификатором рвёт повтор");
            s.numbers.reset();
        }
        s.on_key_event(KEY_3, false, false);
        s.on_key_event(KEY_3, true, false);
        s.on_key_event(KEY_3, true, false);
        assert_eq!(s.pending, None, "автоповтор зажатой цифры");
        s.on_key_event(KEY_3, false, false);
        assert_eq!(s.pending, Some(TrayCommand::ToggleAutostart));
    }

    #[test]
    fn escape_in_submenu_steps_back_and_next_digit_is_a_first_press() {
        let mut s = session_for(&state());
        press(&mut s, &[KEY_1, KEY_1]);
        assert_eq!(s.focus, Focus::Sub);
        press(&mut s, &[VK_ESCAPE]);
        assert_eq!(sub_index(&s), None);
        assert_eq!(s.focus, Focus::Root);
        assert_eq!(s.done, None, "меню осталось открытым");
        assert_eq!(s.root.hover.current, Some(MICROPHONE));
        press(&mut s, &[KEY_1]);
        assert_eq!(sub_index(&s), None, "цифра после Esc — первое нажатие");
        press(&mut s, &[VK_ESCAPE]);
        assert_eq!(s.done, Some(None), "Esc в корне закрывает");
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
        press(&mut s, &[0x37, VK_RETURN]);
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
    fn rebuild_requested_while_session_is_busy_is_kept_and_done_later() {
        // открыто подменю «Настройки»: в нём подписи клавиш, от которых зависит ширина
        let mut opened = session_for(&state());
        press(&mut opened, &[0x35, VK_RETURN]);
        let before = opened.sub.as_ref().unwrap().1.panel.width;
        let cell = RefCell::new(Some(opened));
        let mut long = state();
        long.hotkey = "Ctrl + Alt + Shift + Пробел".into();
        long.menu_hotkey = Some("Ctrl + Alt + Shift + Правая кнопка мыши".into());
        long.autostart = true;
        let mut later = None;
        {
            // вложенное сообщение во время вызова Win32: сессия занята
            let _busy = cell.borrow_mut();
            let mut another = state();
            another.language = crate::lang::Language::En;
            rebuild_or_defer(&cell, &mut later, Some(another));
            rebuild_or_defer(&cell, &mut later, Some(long.clone()));
            assert!(later.is_some(), "перестройка отложена, не потеряна");
        }
        {
            let slot = cell.borrow();
            let session = slot.as_ref().unwrap();
            assert_eq!(session.sub.as_ref().unwrap().1.panel.width, before);
            assert!(
                !session.root.panel.entries[2].checked,
                "пока не перестроено"
            );
        }
        // освободилось — следующая проверка цикла выполняет самое новое состояние
        rebuild_or_defer(&cell, &mut later, None);
        assert!(later.is_none());
        let slot = cell.borrow();
        let session = slot.as_ref().unwrap();
        assert_eq!(
            session.root.panel.entries.len(),
            entries(&long).len(),
            "меню перестроено"
        );
        assert!(
            session.root.panel.entries[2].checked,
            "автозапуск из нового состояния"
        );
        let (_, level) = session.sub.as_ref().expect("подменю осталось открытым");
        assert!(level.panel.width > before, "подменю стало шире");
        let hints: Vec<_> = level
            .panel
            .entries
            .iter()
            .filter_map(|e| e.hint.clone())
            .collect();
        assert_eq!(
            hints,
            [long.hotkey.clone(), long.menu_hotkey.clone().unwrap()],
            "подписи из нового состояния видны в панели"
        );
        assert_eq!(session.done, None, "перестройка меню не закрывает");
    }

    #[test]
    fn busy_session_does_not_close_menu_and_lost_close_arrives_after_release() {
        let cell = RefCell::new(Some(session_for(&state())));
        let later = Cell::new(false);
        {
            let _busy = cell.borrow_mut();
            assert!(!should_exit(&cell, &later), "занято — не закрываем");
            // потерянные WM_ACTIVATE / WM_CAPTURECHANGED не оставляют меню висеть
            request_close(&cell, &later);
            assert!(later.get(), "закрытие запомнено");
            assert!(should_exit(&cell, &later), "и дойдёт, когда цикл спросит");
        }
        later.set(false);
        assert!(!should_exit(&cell, &later));
        request_close(&cell, &later);
        assert!(!later.get());
        assert_eq!(cell.borrow().as_ref().unwrap().done, Some(None));
        assert!(should_exit(&cell, &later));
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
        assert_eq!(s.sub_side, SubmenuSide::Left);
        // к подменю (слева) наискосок через «Режим памяти»
        let toward = (ox + 20, start.1 + height);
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

    #[test]
    fn arrows_open_left_submenu_with_left_and_close_it_with_right() {
        let mut s = session_for(&state());
        press(&mut s, &[KEY_1, VK_RIGHT]);
        assert_eq!(sub_index(&s), None, "→ подменю слева не открывает");
        press(&mut s, &[VK_LEFT]);
        assert_eq!(sub_index(&s), Some(MICROPHONE));
        assert_eq!(s.focus, Focus::Sub);
        assert_eq!(s.sub_side, SubmenuSide::Left);
        let (_, sub) = s.sub.as_ref().unwrap();
        assert_eq!(
            sub.origin.0 + sub.panel.width,
            s.root.origin.0 + 4,
            "подменю левее корня, заходит на него на отступ"
        );
        press(&mut s, &[VK_LEFT]);
        assert_eq!(
            sub_index(&s),
            Some(MICROPHONE),
            "← в подменю ничего не меняет"
        );
        press(&mut s, &[VK_RIGHT]);
        assert_eq!(sub_index(&s), None, "→ закрывает подменю");
        assert_eq!(s.focus, Focus::Root);
    }

    #[test]
    fn arrows_are_mirrored_when_submenu_has_no_room_on_the_left() {
        let mut s = session_for(&state());
        // у левого края рабочей области подменю слева не помещается
        s.root.origin = (s.work.left + 10, 0);
        press(&mut s, &[KEY_1, VK_LEFT]);
        assert_eq!(sub_index(&s), None, "← подменю справа не открывает");
        press(&mut s, &[VK_RIGHT]);
        assert_eq!(sub_index(&s), Some(MICROPHONE));
        assert_eq!(s.sub_side, SubmenuSide::Right);
        let (_, sub) = s.sub.as_ref().unwrap();
        assert_eq!(sub.origin.0, s.root.origin.0 + s.root.panel.width - 4);
        press(&mut s, &[VK_RIGHT]);
        assert_eq!(sub_index(&s), Some(MICROPHONE));
        press(&mut s, &[VK_LEFT]);
        assert_eq!(sub_index(&s), None, "← возвращает из подменю справа");
    }

    #[test]
    fn rebuild_keeps_the_side_chosen_at_opening() {
        let mut s = session_for(&state());
        press(&mut s, &[KEY_1, VK_LEFT]);
        let mut long = state();
        long.devices = vec!["Очень длинное название микрофона для проверки ширины".into()];
        s.rebuild(&long);
        assert_eq!(s.sub_side, SubmenuSide::Left);
        let (_, sub) = s.sub.as_ref().unwrap();
        assert!(sub.origin.0 < s.root.origin.0, "подменю осталось слева");

        // открытое справа остаётся справа, даже если слева теперь есть место
        let mut s = session_for(&state());
        s.root.origin = (s.work.left + 10, 0);
        press(&mut s, &[KEY_1, VK_RIGHT]);
        assert_eq!(s.sub_side, SubmenuSide::Right);
        s.root.origin = (0, 0);
        s.rebuild(&long);
        assert_eq!(s.sub_side, SubmenuSide::Right);
        let (_, sub) = s.sub.as_ref().unwrap();
        assert!(sub.origin.0 > s.root.origin.0);
    }

    /// Корень шире настоящего (как до смены языка): после перестройки ширина другая.
    fn session_with_wide_root() -> Session {
        let mut s = session_for(&state());
        let wide = Entry::item_for_test(&"ш".repeat(60));
        s.root.panel = Panel::new(vec![wide], 96, i32::MAX);
        s.root.origin = (1000, 500);
        s
    }

    #[test]
    fn rebuild_keeps_right_edge_of_menu_anchored_to_the_right() {
        let mut s = session_with_wide_root();
        s.anchor_right = true;
        let right = s.root.origin.0 + s.root.panel.width;
        s.rebuild(&state());
        assert!(
            s.root.panel.width < right - 1000,
            "ширина действительно сменилась"
        );
        assert_eq!(s.root.origin.0 + s.root.panel.width, right);

        let mut s = session_with_wide_root();
        s.rebuild(&state());
        assert_eq!(s.root.origin.0, 1000, "обычное меню держит левый край");
    }

    fn work(left: i32, top: i32, right: i32, bottom: i32) -> RECT {
        RECT {
            left,
            top,
            right,
            bottom,
        }
    }

    #[test]
    fn rebuilt_origin_anchors_the_chosen_side_and_stays_inside_work() {
        let area = work(0, 0, 1000, 800);
        // правый край 700 остаётся 700 при ширине 240 → 300
        assert_eq!(
            rebuilt_origin(area, (460, 100), 240, (300, 200), true),
            (400, 100)
        );
        assert_eq!(
            rebuilt_origin(area, (460, 100), 240, (300, 200), false),
            (460, 100)
        );
        // не помещается — в рабочую область
        assert_eq!(
            rebuilt_origin(area, (900, 100), 100, (300, 200), false),
            (700, 100)
        );
        assert_eq!(
            rebuilt_origin(area, (10, 100), 100, (300, 200), true),
            (0, 100)
        );
    }

    #[test]
    fn menu_taller_than_work_area_is_pinned_to_the_top() {
        let area = work(0, 40, 1000, 400);
        assert_eq!(fit_in_work(area, (200, 500), (50, 300)), (50, 40));
        assert_eq!(fit_in_work(area, (200, 100), (50, 380)), (50, 300));
        // у курсора: не помещается ни вниз, ни вверх — верх виден
        let (at, flipped) = pointer_position((500, 350), (200, 500), area);
        assert_eq!(at, (500, 40));
        assert!(!flipped);
        // у правого края — влево от курсора, правый край держится
        let (at, flipped) = pointer_position((950, 100), (200, 100), area);
        assert_eq!(at, (750, 100));
        assert!(flipped);
    }

    #[test]
    fn held_enter_does_not_repeat_and_modified_digits_choose_nothing() {
        let mut s = session_for(&state());
        press(&mut s, &[KEY_3]);
        s.on_key_event(VK_RETURN, true, false);
        assert_eq!(s.pending, None, "автоповтор Enter не переключает");
        s.on_key_event(VK_SPACE, true, false);
        assert_eq!(s.pending, None, "автоповтор Пробела тоже");
        s.on_key_event(VK_RETURN, false, false);
        assert_eq!(s.pending, Some(TrayCommand::ToggleAutostart));

        let mut s = session_for(&state());
        s.on_key_event(KEY_2, false, true);
        assert_eq!(s.root.hover.current, None, "Ctrl+2 пункт не выбирает");
        s.on_key_event(KEY_2, false, false);
        assert_eq!(s.root.hover.current, Some(1));
        // автоповтор стрелок продолжает двигать подсветку
        s.on_key_event(VK_DOWN, true, false);
        assert_eq!(s.root.hover.current, Some(2));
    }
}
