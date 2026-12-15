//! Пилюля-индикатор внизу экрана: поверх всех окон, не забирает фокус и пропускает мышь.
//! Рисуется на холсте (`render`), в окно выводится с попиксельной прозрачностью.
//! Появляется и уходит плавно (`duration-appear`, `ease-out`); при отключённых
//! анимациях Windows — мгновенно.

mod render;

use std::cell::RefCell;
use std::io;
use std::ptr::{null, null_mut};
use std::time::Instant;

use windows_sys::Win32::Foundation::{HWND, LPARAM, LRESULT, RECT, WPARAM};
use windows_sys::Win32::Graphics::Gdi::*;
use windows_sys::Win32::System::LibraryLoader::GetModuleHandleW;
use windows_sys::Win32::UI::HiDpi::{GetDpiForMonitor, MDT_EFFECTIVE_DPI};
use windows_sys::Win32::UI::WindowsAndMessaging::*;

pub use render::{BARS, Frame, Tone, margin, pill_size, render, tone_of};

use crate::hotkey::{Hotkey, Input};
use crate::theme;

const CLASS: &str = "VoiceBridgeOverlay";
const TIMER: usize = 1;
/// Кадр анимации, мс (~60 кадров/с).
const FRAME_MS: u32 = 16;
/// Расстояние от нижнего края рабочей области до пилюли, px при 96 DPI.
const BOTTOM_GAP: i32 = 28;
/// На сколько пилюля «въезжает» снизу при появлении, px при 96 DPI.
const SLIDE: i32 = 8;

#[derive(Debug, Clone, PartialEq)]
pub enum OverlayState {
    Hidden,
    Recording {
        level: f32,
    },
    Processing,
    Loading,
    /// Назначение клавиши диктовки.
    Capture,
    /// Назначение клавиши меню: свой заголовок, Delete снимает.
    CaptureMenu,
    Message(String),
}

impl OverlayState {
    /// Идёт назначение клавиши (диктовки или меню): полоска показывает плашки зажатого.
    pub fn is_capture(&self) -> bool {
        matches!(self, OverlayState::Capture | OverlayState::CaptureMenu)
    }
}

struct View {
    window: HWND,
    state: OverlayState,
    /// Последние значения громкости, новое — справа.
    levels: [f32; BARS],
    keys: Vec<String>,
    dpi: i32,
    work: RECT,
    /// Текущая видимость 0..1 и откуда/куда она идёт.
    visible: f32,
    from: f32,
    target: f32,
    started: Instant,
    spin_started: Instant,
}

thread_local! {
    static VIEW: RefCell<Option<View>> = const { RefCell::new(None) };
}

pub struct Overlay {
    window: HWND,
}

fn wide(text: &str) -> Vec<u16> {
    text.encode_utf16().chain([0]).collect()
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

/// Начинать ли шкалу записи с нуля. Пока пилюля гаснет, в `view.state` ещё лежит прежняя
/// запись, и одного сравнения видов состояния мало: новая запись после паузы — тоже с нуля.
pub fn fresh_levels(previous: &OverlayState, fading_out: bool, next: &OverlayState) -> bool {
    matches!(next, OverlayState::Recording { .. })
        && (fading_out || std::mem::discriminant(previous) != std::mem::discriminant(next))
}

/// Названия зажатых клавиш и кнопок для плашек полоски захвата.
pub fn key_names(held: &[Input]) -> Vec<String> {
    held.iter()
        .map(|&input| Hotkey(vec![input]).to_string())
        .filter(|name| !name.starts_with("Клавиша ") && !name.starts_with("Key "))
        .collect()
}

impl View {
    /// Двигает видимость по времени. Возвращает, идёт ли ещё анимация.
    fn advance(&mut self) -> bool {
        if self.visible == self.target {
            return false;
        }
        let elapsed = self.started.elapsed().as_millis() as f32;
        let t = (elapsed / theme::DURATION_APPEAR as f32).min(1.0);
        self.visible = if !theme::animations_enabled() || t >= 1.0 {
            self.target
        } else {
            self.from + (self.target - self.from) * theme::ease_out(t)
        };
        if self.visible == 0.0 {
            // погасла совсем: следующее появление начинается с чистого листа
            self.state = OverlayState::Hidden;
        }
        self.visible != self.target
    }

    fn spinning(&self) -> bool {
        matches!(self.state, OverlayState::Processing | OverlayState::Loading)
    }

    /// Угол знака загрузки: оборот за `duration-spin`, плавный разгон и торможение.
    fn spin_angle(&self) -> f32 {
        let period = theme::DURATION_SPIN as f32;
        let phase = (self.spin_started.elapsed().as_millis() as f32 % period) / period;
        theme::ease_in_out(phase) * std::f32::consts::TAU
    }

    fn paint(&self) {
        let frame = Frame {
            state: &self.state,
            levels: &self.levels,
            keys: &self.keys,
            spin: self.spin_angle(),
            dpi: self.dpi,
            max_width: self.work.right - self.work.left - 2 * margin(self.dpi),
        };
        let canvas = render(&frame);
        let (width, height) = (canvas.width as i32, canvas.height as i32);
        let m = margin(self.dpi);
        let x = (self.work.left + self.work.right - width) / 2;
        let rest = self.work.bottom - render::scale(BOTTOM_GAP, self.dpi) - height + m;
        let slide = ((1.0 - self.visible) * render::scale(SLIDE, self.dpi) as f32) as i32;
        // SAFETY: окно живо всё время работы программы.
        unsafe {
            if self.target > 0.0 || self.visible > 0.0 {
                SetWindowPos(
                    self.window,
                    HWND_TOPMOST,
                    x,
                    rest + slide,
                    width,
                    height,
                    SWP_NOACTIVATE | SWP_SHOWWINDOW,
                );
            }
        }
        // SAFETY: окно живо всё время работы программы.
        unsafe {
            canvas.present(
                self.window,
                x,
                rest + slide,
                (self.visible * 255.0).round() as u8,
            );
        }
    }
}

/// Один шаг: анимация, ключи захвата, перерисовка, остановка таймера, когда делать нечего.
fn tick() {
    VIEW.with_borrow_mut(|slot| {
        let Some(view) = slot.as_mut() else { return };
        let animating = view.advance();
        if view.visible > 0.0 {
            view.paint();
        }
        if view.visible == 0.0 && view.target == 0.0 {
            // SAFETY: окно живо.
            unsafe { ShowWindow(view.window, SW_HIDE) };
        }
        let busy = animating || view.spinning();
        if !busy {
            // SAFETY: таймер своего окна.
            unsafe { KillTimer(view.window, TIMER) };
        }
    });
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
            wc.hCursor = LoadCursorW(null_mut(), IDC_ARROW);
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
                1,
                1,
                null_mut(),
                null_mut(),
                instance,
                null(),
            );
            if window.is_null() {
                return Err(io::Error::last_os_error());
            }
            VIEW.with_borrow_mut(|view| {
                *view = Some(View {
                    window,
                    state: OverlayState::Hidden,
                    levels: [0.0; BARS],
                    keys: Vec::new(),
                    dpi: 96,
                    work: RECT {
                        left: 0,
                        top: 0,
                        right: 0,
                        bottom: 0,
                    },
                    visible: 0.0,
                    from: 0.0,
                    target: 0.0,
                    started: Instant::now(),
                    spin_started: Instant::now(),
                });
            });
            Ok(Overlay { window })
        }
    }

    /// Плашки зажатых клавиш в полоске захвата; названия берутся из `Capture`.
    pub fn set_held(&self, held: &[Input]) {
        VIEW.with_borrow_mut(|slot| {
            let Some(view) = slot.as_mut() else { return };
            view.keys = key_names(held);
            if view.state.is_capture() && view.visible > 0.0 {
                view.paint();
            }
        });
    }

    pub fn show(&self, state: OverlayState) {
        VIEW.with_borrow_mut(|slot| {
            let Some(view) = slot.as_mut() else { return };
            let hiding = state == OverlayState::Hidden;
            let new_kind = std::mem::discriminant(&view.state) != std::mem::discriminant(&state);
            if let OverlayState::Recording { level } = state {
                if fresh_levels(&view.state, view.target == 0.0, &state) {
                    view.levels = [0.0; BARS];
                }
                view.levels.rotate_left(1);
                view.levels[BARS - 1] = level;
            }
            if new_kind && state.is_capture() {
                view.keys.clear();
            }
            if new_kind && matches!(state, OverlayState::Processing | OverlayState::Loading) {
                view.spin_started = Instant::now();
            }
            if hiding {
                // последнее содержимое остаётся на экране, пока пилюля гаснет
                if view.target != 0.0 {
                    view.from = view.visible;
                    view.target = 0.0;
                    view.started = Instant::now();
                }
                if view.visible == 0.0 {
                    return;
                }
            } else {
                if view.target != 1.0 {
                    view.from = view.visible;
                    view.target = 1.0;
                    view.started = Instant::now();
                    let (work, dpi) = target_monitor();
                    view.work = work;
                    view.dpi = dpi;
                }
                view.state = state;
            }
            view.advance();
            if view.visible > 0.0 {
                view.paint();
            }
            // SAFETY: таймер своего окна; повторная установка только перезапускает его.
            unsafe {
                if view.visible != view.target || view.spinning() {
                    SetTimer(view.window, TIMER, FRAME_MS, None);
                } else if view.target == 0.0 {
                    ShowWindow(view.window, SW_HIDE);
                }
            }
        });
        let _ = self.window;
    }
}

unsafe extern "system" fn window_proc(
    window: HWND,
    message: u32,
    wparam: WPARAM,
    lparam: LPARAM,
) -> LRESULT {
    if message == WM_TIMER && wparam == TIMER {
        tick();
        return 0;
    }
    // SAFETY: остальное обрабатывает система.
    unsafe { DefWindowProcW(window, message, wparam, lparam) }
}
