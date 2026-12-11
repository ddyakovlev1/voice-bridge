//! Полоска-индикатор внизу экрана: поверх всех окон, не забирает фокус и пропускает мышь.

use std::cell::RefCell;
use std::io;
use std::ptr::{null, null_mut};

use windows_sys::Win32::Foundation::{HWND, LPARAM, LRESULT, RECT, WPARAM};
use windows_sys::Win32::Graphics::Gdi::*;
use windows_sys::Win32::System::LibraryLoader::GetModuleHandleW;
use windows_sys::Win32::UI::HiDpi::{GetDpiForMonitor, MDT_EFFECTIVE_DPI};
use windows_sys::Win32::UI::WindowsAndMessaging::*;

const CLASS: &str = "VoiceBridgeOverlay";
const HEIGHT: i32 = 44;
const MIN_WIDTH: i32 = 220;
const PADDING: i32 = 18;
const DOT: i32 = 12;
const BARS: usize = 28;

#[derive(Debug, Clone, PartialEq)]
pub enum OverlayState {
    Hidden,
    Recording { level: f32 },
    Processing,
    Loading,
    Capture,
    Message(String),
}

struct View {
    state: OverlayState,
    /// Последние значения громкости, новое — справа.
    levels: [f32; BARS],
    dpi: i32,
}

thread_local! {
    static VIEW: RefCell<View> = const { RefCell::new(View {
        state: OverlayState::Hidden,
        levels: [0.0; BARS],
        dpi: 96,
    }) };
}

pub struct Overlay {
    window: HWND,
}

fn wide(text: &str) -> Vec<u16> {
    text.encode_utf16().chain([0]).collect()
}

fn rgb(r: u8, g: u8, b: u8) -> u32 {
    u32::from(r) | u32::from(g) << 8 | u32::from(b) << 16
}

fn text_of(state: &OverlayState) -> &str {
    match state {
        OverlayState::Processing => "Распознаю…",
        OverlayState::Loading => "Загружаю модель…",
        OverlayState::Capture => "Зажмите клавиши и отпустите",
        OverlayState::Message(text) => text,
        OverlayState::Hidden | OverlayState::Recording { .. } => "",
    }
}

fn font(dpi: i32) -> HFONT {
    let face = wide("Segoe UI");
    // SAFETY: строка с нулём на конце.
    unsafe {
        CreateFontW(
            -15 * dpi / 96,
            0,
            0,
            0,
            FW_NORMAL as i32,
            0,
            0,
            0,
            DEFAULT_CHARSET.into(),
            OUT_DEFAULT_PRECIS.into(),
            CLIP_DEFAULT_PRECIS.into(),
            CLEARTYPE_QUALITY.into(),
            0,
            face.as_ptr(),
        )
    }
}

fn text_width(window: HWND, text: &str, dpi: i32) -> i32 {
    let text = wide(text);
    let mut rect = RECT {
        left: 0,
        top: 0,
        right: 0,
        bottom: 0,
    };
    // SAFETY: всё созданное здесь же освобождается.
    unsafe {
        let dc = GetDC(window);
        let font = font(dpi);
        let previous = SelectObject(dc, font);
        DrawTextW(
            dc,
            text.as_ptr(),
            -1,
            &mut rect,
            DT_CALCRECT | DT_SINGLELINE | DT_NOPREFIX,
        );
        SelectObject(dc, previous);
        DeleteObject(font);
        ReleaseDC(window, dc);
    }
    rect.right
}

/// Рабочая область и разрешение монитора с активным окном.
fn target_monitor() -> (RECT, i32) {
    // SAFETY: выходные структуры своего размера.
    unsafe {
        let monitor = MonitorFromWindow(GetForegroundWindow(), MONITOR_DEFAULTTOPRIMARY);
        let mut info: MONITORINFO = std::mem::zeroed();
        info.cbSize = size_of::<MONITORINFO>() as u32;
        GetMonitorInfoW(monitor, &mut info);
        let (mut x, mut y) = (96, 96);
        GetDpiForMonitor(monitor, MDT_EFFECTIVE_DPI, &mut x, &mut y);
        (info.rcWork, x as i32)
    }
}

impl Overlay {
    pub fn new() -> io::Result<Overlay> {
        let class = wide(CLASS);
        // SAFETY: строки с нулём; процедура окна подходит по сигнатуре.
        unsafe {
            let instance = GetModuleHandleW(null());
            let mut wc: WNDCLASSW = std::mem::zeroed();
            wc.lpfnWndProc = Some(window_proc);
            wc.hInstance = instance;
            wc.lpszClassName = class.as_ptr();
            RegisterClassW(&wc);
            let window = CreateWindowExW(
                WS_EX_NOACTIVATE
                    | WS_EX_TOPMOST
                    | WS_EX_TOOLWINDOW
                    | WS_EX_LAYERED
                    | WS_EX_TRANSPARENT,
                class.as_ptr(),
                class.as_ptr(),
                WS_POPUP,
                0,
                0,
                MIN_WIDTH,
                HEIGHT,
                null_mut(),
                null_mut(),
                instance,
                null(),
            );
            if window.is_null() {
                return Err(io::Error::last_os_error());
            }
            SetLayeredWindowAttributes(window, 0, 235, LWA_ALPHA);
            Ok(Overlay { window })
        }
    }

    pub fn show(&self, state: OverlayState) {
        if state == OverlayState::Hidden {
            VIEW.with_borrow_mut(|view| view.state = state);
            // SAFETY: окно живо всё время работы программы.
            unsafe { ShowWindow(self.window, SW_HIDE) };
            return;
        }
        // уровень приходит часто: положение окна пересчитывается только при смене вида
        let changed = VIEW.with_borrow_mut(|view| {
            let changed = std::mem::discriminant(&view.state) != std::mem::discriminant(&state)
                || matches!(state, OverlayState::Message(_)) && view.state != state;
            if let OverlayState::Recording { level } = state {
                if changed {
                    view.levels = [0.0; BARS];
                }
                view.levels.rotate_left(1);
                view.levels[BARS - 1] = level;
            }
            view.state = state.clone();
            changed
        });
        if changed {
            self.place(&state);
        }
        // SAFETY: окно живо.
        unsafe {
            InvalidateRect(self.window, null(), 0);
            UpdateWindow(self.window);
        }
    }

    fn place(&self, state: &OverlayState) {
        let (work, dpi) = target_monitor();
        VIEW.with_borrow_mut(|view| view.dpi = dpi);
        let scale = |v: i32| v * dpi / 96;
        let height = scale(HEIGHT);
        let width = scale(MIN_WIDTH)
            .max(text_width(self.window, text_of(state), dpi) + scale(PADDING * 2))
            .min(work.right - work.left);
        let x = (work.left + work.right - width) / 2;
        let y = work.bottom - height - scale(28);
        // SAFETY: регион после SetWindowRgn принадлежит системе.
        unsafe {
            let region = CreateRoundRectRgn(0, 0, width + 1, height + 1, height, height);
            SetWindowRgn(self.window, region, 0);
            SetWindowPos(
                self.window,
                HWND_TOPMOST,
                x,
                y,
                width,
                height,
                SWP_NOACTIVATE,
            );
            ShowWindow(self.window, SW_SHOWNOACTIVATE);
        }
    }
}

/// # Safety
/// `dc` — действительный контекст устройства.
unsafe fn fill(dc: HDC, rect: RECT, color: u32) {
    // SAFETY: кисть освобождается здесь же.
    unsafe {
        let brush = CreateSolidBrush(color);
        FillRect(dc, &rect, brush);
        DeleteObject(brush);
    }
}

/// # Safety
/// `dc` — действительный контекст устройства.
unsafe fn draw(dc: HDC, area: RECT, view: &View) {
    let scale = |v: i32| v * view.dpi / 96;
    let middle = (area.top + area.bottom) / 2;
    // SAFETY: созданные объекты освобождаются после того, как выбраны прежние.
    unsafe {
        fill(dc, area, rgb(32, 32, 36));
        if let OverlayState::Recording { .. } = view.state {
            let brush = CreateSolidBrush(rgb(235, 64, 52));
            let previous_brush = SelectObject(dc, brush);
            let previous_pen = SelectObject(dc, GetStockObject(NULL_PEN));
            let left = scale(PADDING);
            Ellipse(
                dc,
                left,
                middle - scale(DOT) / 2,
                left + scale(DOT) + 1,
                middle + scale(DOT) / 2 + 1,
            );
            SelectObject(dc, previous_pen);
            SelectObject(dc, previous_brush);
            DeleteObject(brush);

            let start = left + scale(DOT + 12);
            let step = (area.right - scale(PADDING) - start) / BARS as i32;
            for (i, level) in view.levels.iter().enumerate() {
                let half = (scale(2) + (level * scale(24) as f32) as i32) / 2;
                let x = start + i as i32 * step;
                let bar = RECT {
                    left: x,
                    top: middle - half.max(1),
                    right: x + (step - scale(2)).max(1),
                    bottom: middle + half.max(1),
                };
                fill(dc, bar, rgb(230, 230, 235));
            }
        } else {
            let text = wide(text_of(&view.state));
            let font = font(view.dpi);
            let previous = SelectObject(dc, font);
            SetBkMode(dc, TRANSPARENT as i32);
            SetTextColor(dc, rgb(240, 240, 244));
            let mut rect = area;
            rect.left += scale(PADDING) / 2;
            rect.right -= scale(PADDING) / 2;
            DrawTextW(
                dc,
                text.as_ptr(),
                -1,
                &mut rect,
                DT_CENTER | DT_VCENTER | DT_SINGLELINE | DT_NOPREFIX | DT_END_ELLIPSIS,
            );
            SelectObject(dc, previous);
            DeleteObject(font);
        }
    }
}

unsafe extern "system" fn window_proc(
    window: HWND,
    message: u32,
    wparam: WPARAM,
    lparam: LPARAM,
) -> LRESULT {
    if message != WM_PAINT {
        // SAFETY: остальное обрабатывает система.
        return unsafe { DefWindowProcW(window, message, wparam, lparam) };
    }
    // SAFETY: рисуем в буфер и копируем целиком, чтобы полоска не мигала.
    unsafe {
        let mut paint: PAINTSTRUCT = std::mem::zeroed();
        let dc = BeginPaint(window, &mut paint);
        let mut area: RECT = std::mem::zeroed();
        GetClientRect(window, &mut area);
        let buffer = CreateCompatibleDC(dc);
        let bitmap = CreateCompatibleBitmap(dc, area.right, area.bottom);
        let previous = SelectObject(buffer, bitmap);
        VIEW.with_borrow(|view| draw(buffer, area, view));
        BitBlt(dc, 0, 0, area.right, area.bottom, buffer, 0, 0, SRCCOPY);
        SelectObject(buffer, previous);
        DeleteObject(bitmap);
        DeleteDC(buffer);
        EndPaint(window, &paint);
    }
    0
}
