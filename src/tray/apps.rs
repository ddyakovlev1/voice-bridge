use std::cell::RefCell;
use std::collections::BTreeSet;
use std::ptr::{null, null_mut};

use windows_sys::Win32::Foundation::{HWND, LPARAM, LRESULT, POINT, WPARAM};
use windows_sys::Win32::System::LibraryLoader::GetModuleHandleW;
use windows_sys::Win32::UI::Input::KeyboardAndMouse::*;
use windows_sys::Win32::UI::WindowsAndMessaging::*;

use super::menu::{margin, scale};
use super::window::{fit_in_work, monitor_at, take_foreground};
use crate::icons::{self, Icon};
use crate::ignore::{self, Program};
use crate::lang::tr;
use crate::theme::{self, Canvas, Rect, TextStyle, measure_text};

const VISIBLE_ROWS: usize = 8;
const CLASS: &str = "VoiceBridgeIgnoreApps";

fn wide(text: &str) -> Vec<u16> {
    text.encode_utf16().chain([0]).collect()
}

#[derive(Debug, Clone, PartialEq, Eq)]
struct AppRow {
    name: String,
    key: String,
    checked: bool,
}

#[derive(Debug, Clone)]
struct AppsModel {
    rows: Vec<AppRow>,
    hover: Option<usize>,
    first: usize,
}

impl AppsModel {
    fn new(programs: &[Program], selected: &[String]) -> AppsModel {
        let selected: BTreeSet<String> = selected
            .iter()
            .map(|key| ignore::app_key(key))
            .filter(|key| !key.is_empty())
            .collect();
        let mut seen = BTreeSet::new();
        let mut rows = Vec::new();
        for program in programs {
            let key = ignore::app_key(&program.key);
            if key.is_empty() || !seen.insert(key.clone()) {
                continue;
            }
            rows.push(AppRow {
                name: program.name.clone(),
                checked: selected.contains(&key),
                key,
            });
        }
        rows.extend(selected.difference(&seen).map(|key| AppRow {
            name: ignore::app_name(key),
            key: key.clone(),
            checked: true,
        }));
        AppsModel {
            hover: (!rows.is_empty()).then_some(0),
            rows,
            first: 0,
        }
    }

    fn toggle(&mut self, index: usize) {
        if let Some(row) = self.rows.get_mut(index) {
            row.checked = !row.checked;
        }
    }

    fn toggle_hover(&mut self) {
        if let Some(index) = self.hover {
            self.toggle(index);
        }
    }

    fn set_hover(&mut self, hover: Option<usize>) {
        self.hover = hover.filter(|&index| index < self.rows.len());
        self.ensure_hover_visible();
    }

    fn set_view(&mut self, hover: Option<usize>, first: usize) {
        self.first = first.min(self.rows.len().saturating_sub(VISIBLE_ROWS));
        self.set_hover(hover);
    }

    fn move_by(&mut self, delta: i32) {
        if self.rows.is_empty() {
            return;
        }
        let last = (self.rows.len() - 1) as isize;
        let next = self.hover.map_or_else(
            || if delta < 0 { last as usize } else { 0 },
            |index| {
                (index as isize)
                    .saturating_add(delta as isize)
                    .clamp(0, last) as usize
            },
        );
        self.hover = Some(next);
        self.ensure_hover_visible();
    }

    fn page(&mut self, direction: i32) {
        self.move_by(direction.saturating_mul(VISIBLE_ROWS as i32));
    }

    fn home(&mut self) {
        if !self.rows.is_empty() {
            self.hover = Some(0);
            self.first = 0;
        }
    }

    fn end(&mut self) {
        if !self.rows.is_empty() {
            let last = self.rows.len() - 1;
            self.hover = Some(last);
            self.first = last.saturating_sub(VISIBLE_ROWS - 1);
        }
    }

    fn scroll(&mut self, delta: i32) {
        if self.rows.is_empty() {
            return;
        }
        let max_first = self.rows.len().saturating_sub(VISIBLE_ROWS);
        self.first = (self.first as isize + delta as isize).clamp(0, max_first as isize) as usize;
        if let Some(hover) = self.hover {
            if hover < self.first {
                self.hover = Some(self.first);
            } else if hover >= self.first + VISIBLE_ROWS {
                self.hover = Some((self.first + VISIBLE_ROWS - 1).min(self.rows.len() - 1));
            }
        }
    }

    fn ensure_hover_visible(&mut self) {
        if let Some(hover) = self.hover {
            if hover < self.first {
                self.first = hover;
            } else if hover >= self.first + VISIBLE_ROWS {
                self.first = hover + 1 - VISIBLE_ROWS;
            }
        }
    }

    fn selected_keys(&self) -> Vec<String> {
        let mut keys: Vec<String> = self
            .rows
            .iter()
            .filter(|row| row.checked)
            .map(|row| row.key.clone())
            .collect();
        keys.sort();
        keys.dedup();
        keys
    }
}

fn label_style(dpi: i32) -> TextStyle {
    TextStyle::sans(scale(theme::FONT_SIZE_CALLOUT, dpi))
}

fn hint_style(dpi: i32) -> TextStyle {
    TextStyle::sans(scale(theme::FONT_SIZE_CAPTION, dpi))
}

#[derive(Debug, Clone, Copy)]
struct Layout {
    width: i32,
    height: i32,
    margin: i32,
    padding: i32,
    list_top: i32,
    list_height: i32,
    row_height: i32,
    visible_rows: usize,
    check_size: i32,
    gap: i32,
    scrollbar_width: i32,
    title_height: i32,
    hint_height: i32,
}

impl Layout {
    fn new(model: &AppsModel, dpi: i32, max_width: i32) -> Layout {
        let s = |value| scale(value, dpi);
        let title = tr(
            "Игнорировать нажатия в программах",
            "Ignore key presses in apps",
        );
        let hint = tr(
            "Enter — отметить · Esc — закрыть",
            "Enter — toggle · Esc — close",
        );
        let empty = tr("Программы не найдены", "No programs found");
        let title_style = label_style(dpi);
        let hint_style = hint_style(dpi);
        let (title_width, title_height) = measure_text(title, title_style);
        let (hint_width, hint_height) = measure_text(hint, hint_style);
        let (empty_width, empty_height) = measure_text(empty, hint_style);
        let padding = s(theme::SPACE_3);
        let gap = s(theme::SPACE_2);
        let header_gap = s(theme::SPACE_1);
        let row_height = s(theme::MENU_ITEM_HEIGHT);
        let check_size = s(theme::ICON_SIZE_BUTTON);
        let scrollbar_width = if model.rows.len() > VISIBLE_ROWS {
            (s(theme::SPACE_1) / 2).max(1)
        } else {
            0
        };
        let row_width = model
            .rows
            .iter()
            .map(|row| measure_text(&row.name, title_style).0)
            .max()
            .unwrap_or(empty_width);
        let scrollbar_space = if scrollbar_width > 0 {
            scrollbar_width + gap
        } else {
            0
        };
        let content_width = title_width
            .max(hint_width)
            .max(row_width + check_size + gap + scrollbar_space);
        let outer_margin = margin(dpi);
        let min_width = s(theme::MENU_MIN_WIDTH);
        let max_body_width = (max_width - 2 * outer_margin).max(min_width);
        let width = (content_width + 2 * padding)
            .max(min_width)
            .min(max_body_width);
        let header_height = title_height + header_gap + hint_height;
        let list_top = padding + header_height + s(theme::SPACE_3);
        let visible_rows = model.rows.len().min(VISIBLE_ROWS);
        let list_height = if model.rows.is_empty() {
            (empty_height + 2 * s(theme::SPACE_2)).max(row_height)
        } else {
            visible_rows as i32 * row_height
        };
        let height = list_top + list_height + padding;
        Layout {
            width,
            height,
            margin: outer_margin,
            padding,
            list_top,
            list_height,
            row_height,
            visible_rows,
            check_size,
            gap,
            scrollbar_width,
            title_height,
            hint_height,
        }
    }

    fn canvas_size(self) -> (usize, usize) {
        (
            (self.width + 2 * self.margin) as usize,
            (self.height + 2 * self.margin) as usize,
        )
    }

    fn row_at(self, x: i32, y: i32, first: usize, rows: usize) -> Option<usize> {
        let left = self.margin + self.padding;
        let right = self.margin + self.width - self.padding - self.scrollbar_width;
        let top = self.margin + self.list_top;
        if x < left || x >= right || y < top || y >= top + self.list_height || self.row_height <= 0
        {
            return None;
        }
        let offset = ((y - top) / self.row_height) as usize;
        if offset >= self.visible_rows {
            return None;
        }
        let row = first + offset;
        (row < rows).then_some(row)
    }
}

fn draw(model: &AppsModel, layout: Layout, dpi: i32) -> Canvas {
    let s = |value| scale(value, dpi);
    let (width, height) = layout.canvas_size();
    let mut canvas = Canvas::new(width, height);
    let body = Rect::new(
        layout.margin as f32,
        layout.margin as f32,
        layout.width as f32,
        layout.height as f32,
    );
    canvas.shadow_round_rect(
        body,
        s(theme::RADIUS_MD) as f32,
        s(theme::SHADOW_OFFSET_Y) as f32,
        s(theme::SHADOW_BLUR) as f32,
        theme::SHADOW_COLOR,
    );
    canvas.fill_round_rect(body, s(theme::RADIUS_MD) as f32, theme::SURFACE);
    canvas.stroke_round_rect(
        body,
        s(theme::RADIUS_MD) as f32,
        1.0_f32.max(dpi as f32 / 192.0),
        theme::SHADOW_RING,
    );

    let body_x = layout.margin;
    let body_y = layout.margin;
    let text_x = body_x + layout.padding;
    let text_width = (layout.width - 2 * layout.padding).max(0);
    let title = tr(
        "Игнорировать нажатия в программах",
        "Ignore key presses in apps",
    );
    let hint = tr(
        "Enter — отметить · Esc — закрыть",
        "Enter — toggle · Esc — close",
    );
    let title_top = body_y + layout.padding;
    canvas.draw_text(
        title,
        label_style(dpi),
        text_x as f32,
        (title_top + layout.title_height / 2) as f32,
        Some(text_width),
        theme::INK,
    );
    let hint_top = title_top + layout.title_height + s(theme::SPACE_1);
    canvas.draw_text(
        hint,
        hint_style(dpi),
        text_x as f32,
        (hint_top + layout.hint_height / 2) as f32,
        Some(text_width),
        theme::INK_2,
    );

    if model.rows.is_empty() {
        let empty = tr("Программы не найдены", "No programs found");
        let style = hint_style(dpi);
        let empty_width = measure_text(empty, style).0;
        canvas.draw_text(
            empty,
            style,
            (body_x + (layout.width - empty_width) / 2) as f32,
            (body_y + layout.list_top + layout.list_height / 2) as f32,
            Some(text_width),
            theme::INK_2,
        );
        return canvas;
    }

    let row_left = body_x + layout.padding;
    let scrollbar_space = if layout.scrollbar_width > 0 {
        layout.scrollbar_width + layout.gap
    } else {
        0
    };
    let check_left = body_x + layout.width - layout.padding - scrollbar_space - layout.check_size;
    let label_width = (check_left - layout.gap - text_x).max(0);
    let row_width = layout.width - 2 * layout.padding - scrollbar_space;
    for offset in 0..layout.visible_rows {
        let index = model.first + offset;
        let Some(row) = model.rows.get(index) else {
            break;
        };
        let top = body_y + layout.list_top + offset as i32 * layout.row_height;
        let middle = top + layout.row_height / 2;
        let row_rect = Rect::new(
            row_left as f32,
            top as f32,
            row_width as f32,
            layout.row_height as f32,
        );
        if model.hover == Some(index) {
            canvas.fill_round_rect(row_rect, s(theme::RADIUS_SM) as f32, theme::SURFACE_2);
        }
        canvas.draw_text(
            &row.name,
            label_style(dpi),
            text_x as f32,
            middle as f32,
            Some(label_width),
            theme::INK,
        );
        if row.checked {
            icons::draw(
                &mut canvas,
                Icon::Check,
                check_left as f32,
                (middle - layout.check_size / 2) as f32,
                layout.check_size as f32,
                theme::ACCENT,
            );
        } else {
            let inset = s(1);
            let box_rect = Rect::new(
                (check_left + inset) as f32,
                (middle - layout.check_size / 2 + inset) as f32,
                (layout.check_size - 2 * inset).max(1) as f32,
                (layout.check_size - 2 * inset).max(1) as f32,
            );
            canvas.stroke_round_rect(
                box_rect,
                s(theme::RADIUS_SM) as f32,
                (dpi as f32 / 96.0).max(1.0),
                theme::CONTROL_BORDER,
            );
        }
    }

    if layout.scrollbar_width > 0 {
        let track_top = body_y + layout.list_top + s(theme::SPACE_1);
        let track_height = (layout.list_height - 2 * s(theme::SPACE_1)).max(1);
        let track_x = body_x + layout.width - layout.padding - layout.scrollbar_width;
        let radius = layout.scrollbar_width as f32 / 2.0;
        canvas.fill_round_rect(
            Rect::new(
                track_x as f32,
                track_top as f32,
                layout.scrollbar_width as f32,
                track_height as f32,
            ),
            radius,
            theme::LINE,
        );
        let max_first = model.rows.len().saturating_sub(VISIBLE_ROWS);
        let thumb_height = ((track_height as f32 * VISIBLE_ROWS as f32 / model.rows.len() as f32)
            .round() as i32)
            .max(s(theme::SPACE_2))
            .min(track_height);
        let travel = track_height - thumb_height;
        let thumb_top = track_top
            + if max_first == 0 {
                0
            } else {
                (travel as f32 * model.first as f32 / max_first as f32).round() as i32
            };
        canvas.fill_round_rect(
            Rect::new(
                track_x as f32,
                thumb_top as f32,
                layout.scrollbar_width as f32,
                thumb_height as f32,
            ),
            radius,
            theme::INK_3,
        );
    }
    canvas
}

/// Чистый предпросмотр окна для визуальных тестов.
pub fn preview(
    programs: &[Program],
    selected: &[String],
    hover: Option<usize>,
    first: usize,
    dpi: i32,
) -> Canvas {
    let mut model = AppsModel::new(programs, selected);
    model.set_view(hover, first);
    let dpi = dpi.max(1);
    let max_width = theme::MENU_MIN_WIDTH.saturating_mul(3).saturating_mul(dpi) / 96;
    let layout = Layout::new(&model, dpi, max_width);
    draw(&model, layout, dpi)
}

fn handle_key(model: &mut AppsModel, key: u16, repeat: bool) -> bool {
    match key {
        VK_ESCAPE => return true,
        VK_UP => model.move_by(-1),
        VK_DOWN => model.move_by(1),
        VK_PRIOR => model.page(-1),
        VK_NEXT => model.page(1),
        VK_HOME => model.home(),
        VK_END => model.end(),
        VK_RETURN | VK_SPACE if !repeat => model.toggle_hover(),
        VK_RETURN | VK_SPACE => {}
        _ => {}
    }
    false
}

struct PickerSession {
    model: AppsModel,
    layout: Layout,
    dpi: i32,
    window: HWND,
    origin: (i32, i32),
    done: bool,
}

impl PickerSession {
    fn contains(&self, x: i32, y: i32) -> bool {
        let (width, height) = self.layout.canvas_size();
        x >= self.origin.0
            && x < self.origin.0 + width as i32
            && y >= self.origin.1
            && y < self.origin.1 + height as i32
    }

    fn row_at(&self, x: i32, y: i32) -> Option<usize> {
        self.layout.row_at(
            x - self.origin.0,
            y - self.origin.1,
            self.model.first,
            self.model.rows.len(),
        )
    }

    fn repaint(&self) {
        let canvas = draw(&self.model, self.layout, self.dpi);
        // SAFETY: окно создано этим потоком и живёт до конца сеанса выбора.
        unsafe { canvas.present(self.window, self.origin.0, self.origin.1, 255) };
    }

    fn pointer(&mut self, x: i32, y: i32) -> bool {
        let before = (self.model.hover, self.model.first);
        self.model.set_hover(self.row_at(x, y));
        before != (self.model.hover, self.model.first)
    }

    fn click(&mut self, x: i32, y: i32) -> bool {
        let Some(index) = self.row_at(x, y) else {
            return false;
        };
        self.model.set_hover(Some(index));
        self.model.toggle(index);
        true
    }
}

thread_local! {
    static SESSION: RefCell<Option<PickerSession>> = const { RefCell::new(None) };
}

fn with_session<R>(f: impl FnOnce(&mut PickerSession) -> R) -> Option<R> {
    SESSION.with(|cell| cell.try_borrow_mut().ok()?.as_mut().map(f))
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
            if with_session(|session| session.pointer(x, y)) == Some(true) {
                with_session(|session| session.repaint());
            }
            0
        }
        WM_LBUTTONDOWN | WM_RBUTTONDOWN | WM_MBUTTONDOWN => {
            let (x, y) = cursor();
            with_session(|session| {
                if !session.contains(x, y) {
                    session.done = true;
                }
            });
            0
        }
        WM_LBUTTONUP => {
            let (x, y) = cursor();
            if with_session(|session| session.click(x, y)) == Some(true) {
                with_session(|session| session.repaint());
            }
            0
        }
        WM_MOUSEWHEEL => {
            let delta = ((wparam >> 16) as u16) as i16;
            if delta != 0 {
                with_session(|session| session.model.scroll(if delta > 0 { -3 } else { 3 }));
                with_session(|session| session.repaint());
            }
            0
        }
        WM_KEYDOWN | WM_SYSKEYDOWN => {
            let repeat = lparam & (1 << 30) != 0;
            let key = wparam as u16;
            if with_session(|session| {
                let close = handle_key(&mut session.model, key, repeat);
                session.done |= close;
                session.repaint();
                close
            }) == Some(true)
            {
                return 0;
            }
            if message == WM_SYSKEYDOWN {
                // Alt+F4 и прочие системные сочетания остаются обработке Windows.
                // SAFETY: стандартная обработка неперехваченного системного нажатия.
                unsafe { DefWindowProcW(window, message, wparam, lparam) }
            } else {
                0
            }
        }
        WM_ACTIVATE if (wparam & 0xFFFF) as u32 == WA_INACTIVE => {
            with_session(|session| session.done = true);
            0
        }
        WM_CAPTURECHANGED | WM_CLOSE => {
            with_session(|session| session.done = true);
            0
        }
        WM_ERASEBKGND => 1,
        // SAFETY: остальное обрабатывает система.
        _ => unsafe { DefWindowProcW(window, message, wparam, lparam) },
    }
}

/// Окно возвращает новые отмеченные ключи; при ошибке создания — исходный список.
pub fn pick_ignored_apps(programs: &[Program], selected: &[String]) -> Vec<String> {
    let model = AppsModel::new(programs, selected);
    let (cx, cy) = cursor();
    let (work, dpi) = monitor_at(cx, cy);
    let layout = Layout::new(&model, dpi, work.right - work.left);
    let (width, height) = layout.canvas_size();
    let origin = fit_in_work(
        work,
        (width as i32, height as i32),
        (cx - width as i32 / 2, cy - height as i32 / 2),
    );
    let canvas = draw(&model, layout, dpi);
    let class = wide(CLASS);

    // SAFETY: класс и окно принадлежат этому потоку; дескриптор уничтожается ниже.
    unsafe {
        let mut wc: WNDCLASSW = std::mem::zeroed();
        wc.lpfnWndProc = Some(window_proc);
        wc.hInstance = GetModuleHandleW(null());
        wc.hCursor = LoadCursorW(null_mut(), IDC_ARROW);
        wc.lpszClassName = class.as_ptr();
        RegisterClassW(&wc);
        let window = CreateWindowExW(
            WS_EX_TOPMOST | WS_EX_TOOLWINDOW | WS_EX_LAYERED,
            class.as_ptr(),
            class.as_ptr(),
            WS_POPUP,
            origin.0,
            origin.1,
            width as i32,
            height as i32,
            null_mut(),
            null_mut(),
            wc.hInstance,
            null(),
        );
        if window.is_null() {
            return selected.to_vec();
        }
        SetWindowPos(
            window,
            HWND_TOPMOST,
            origin.0,
            origin.1,
            width as i32,
            height as i32,
            SWP_SHOWWINDOW,
        );
        canvas.present(window, origin.0, origin.1, 255);
        SESSION.with_borrow_mut(|slot| {
            *slot = Some(PickerSession {
                model,
                layout,
                dpi,
                window,
                origin,
                done: false,
            })
        });
        ShowWindow(window, SW_SHOW);
        take_foreground(window);
        SetFocus(window);
        SetCapture(window);

        let mut message: MSG = std::mem::zeroed();
        loop {
            if SESSION.with_borrow(|slot| slot.as_ref().is_none_or(|session| session.done)) {
                break;
            }
            let got = GetMessageW(&mut message, null_mut(), 0, 0);
            if got <= 0 {
                if got == 0 {
                    PostQuitMessage(message.wParam as i32);
                }
                break;
            }
            TranslateMessage(&message);
            DispatchMessageW(&message);
        }
        let result = SESSION.with_borrow_mut(|slot| {
            slot.take().map_or_else(
                || selected.to_vec(),
                |session| session.model.selected_keys(),
            )
        });
        ReleaseCapture();
        DestroyWindow(window);
        result
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::ignore::Program;

    fn program(name: &str, key: &str) -> Program {
        Program {
            name: name.to_string(),
            key: key.to_string(),
        }
    }

    fn numbered(count: usize) -> Vec<Program> {
        (0..count)
            .map(|index| {
                program(
                    &format!("Program {index}"),
                    &format!(r"C:\Apps\app-{index:02}.exe"),
                )
            })
            .collect()
    }

    #[test]
    fn rows_keep_catalog_order_and_append_missing_saved_apps_once() {
        let programs = [
            program("Alpha", r"C:\Apps\Alpha.exe"),
            program("Beta", r"C:\Apps\Beta.exe"),
            program("Duplicate", r"c:/apps/ALPHA.EXE"),
        ];
        let selected = [
            r"C:\APPS\alpha.exe".to_string(),
            r"D:\Missing\Legacy.EXE".to_string(),
            r"d:/missing/legacy.exe".to_string(),
        ];

        let model = AppsModel::new(&programs, &selected);

        assert_eq!(
            model.rows,
            [
                AppRow {
                    name: "Alpha".to_string(),
                    key: r"c:\apps\alpha.exe".to_string(),
                    checked: true,
                },
                AppRow {
                    name: "Beta".to_string(),
                    key: r"c:\apps\beta.exe".to_string(),
                    checked: false,
                },
                AppRow {
                    name: "legacy".to_string(),
                    key: r"d:\missing\legacy.exe".to_string(),
                    checked: true,
                },
            ]
        );
    }

    #[test]
    fn selected_keys_are_normalized_sorted_and_unique_after_toggling() {
        let programs = [
            program("Zulu", r"C:\Apps\Zulu.exe"),
            program("Alpha", r"C:\Apps\Alpha.exe"),
        ];
        let mut model = AppsModel::new(&programs, &[]);

        model.toggle(0);
        model.toggle(1);

        assert_eq!(
            model.selected_keys(),
            [
                r"c:\apps\alpha.exe".to_string(),
                r"c:\apps\zulu.exe".to_string()
            ]
        );
    }

    #[test]
    fn keyboard_and_wheel_navigation_keep_highlight_inside_visible_rows() {
        let mut model = AppsModel::new(&numbered(12), &[]);

        model.page(1);
        assert_eq!((model.hover, model.first), (Some(8), 1));
        model.move_by(100);
        assert_eq!((model.hover, model.first), (Some(11), 4));
        model.page(-1);
        assert_eq!((model.hover, model.first), (Some(3), 3));
        model.home();
        assert_eq!((model.hover, model.first), (Some(0), 0));
        model.end();
        assert_eq!((model.hover, model.first), (Some(11), 4));

        let mut scrolled = AppsModel::new(&numbered(20), &[]);
        scrolled.scroll(3);
        assert_eq!((scrolled.hover, scrolled.first), (Some(3), 3));
        scrolled.scroll(3);
        assert_eq!((scrolled.hover, scrolled.first), (Some(6), 6));
        scrolled.scroll(-100);
        assert_eq!((scrolled.hover, scrolled.first), (Some(6), 0));
    }

    #[test]
    fn keyboard_navigation_from_no_highlight_starts_at_the_directional_edge() {
        let mut model = AppsModel::new(&numbered(12), &[]);
        model.hover = None;
        model.move_by(-1);
        assert_eq!((model.hover, model.first), (Some(11), 4));

        model.hover = None;
        model.first = 0;
        model.move_by(1);
        assert_eq!((model.hover, model.first), (Some(0), 0));
    }

    #[test]
    fn empty_catalog_has_no_highlight_and_cannot_toggle_or_scroll() {
        let mut model = AppsModel::new(&[], &[]);

        model.move_by(1);
        model.page(-1);
        model.home();
        model.end();
        model.scroll(3);
        model.toggle_hover();

        assert!(model.rows.is_empty());
        assert_eq!((model.hover, model.first), (None, 0));
        assert!(model.selected_keys().is_empty());
    }

    #[test]
    fn picker_keys_navigate_toggle_without_autorepeat_and_escape_closes() {
        use windows_sys::Win32::UI::Input::KeyboardAndMouse::{
            VK_END, VK_ESCAPE, VK_NEXT, VK_SPACE,
        };

        let mut model = AppsModel::new(&numbered(20), &[]);

        assert!(!handle_key(&mut model, VK_NEXT, false));
        assert_eq!((model.hover, model.first), (Some(8), 1));
        assert!(!handle_key(&mut model, VK_SPACE, false));
        assert_eq!(model.selected_keys(), [r"c:\apps\app-08.exe"]);
        assert!(!handle_key(&mut model, VK_SPACE, true));
        assert_eq!(model.selected_keys(), [r"c:\apps\app-08.exe"]);
        assert!(!handle_key(&mut model, VK_END, false));
        assert_eq!((model.hover, model.first), (Some(19), 12));
        assert!(handle_key(&mut model, VK_ESCAPE, false));
    }

    #[test]
    fn preview_changes_when_rows_are_checked_or_highlighted() {
        let programs = [program("Alpha", r"C:\Apps\Alpha.exe")];
        let plain = preview(&programs, &[], None, 0, 96);
        let checked = preview(&programs, &[r"c:\apps\alpha.exe".to_string()], None, 0, 96);
        let hovered = preview(&programs, &[], Some(0), 0, 96);
        let empty = preview(&[], &[], None, 0, 96);

        assert!(plain.width > 0 && plain.height > 0);
        assert_ne!(plain.pixels, checked.pixels, "галочка видна на холсте");
        assert_ne!(plain.pixels, hovered.pixels, "подсветка видна на холсте");
        assert_ne!(
            empty.pixels, plain.pixels,
            "пустое состояние отличается от списка"
        );
    }
}
