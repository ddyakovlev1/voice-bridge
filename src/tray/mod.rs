//! Значок в трее и его меню.

mod menu;
mod window;

use std::ptr::null_mut;

use windows_sys::Win32::Foundation::HWND;
use windows_sys::Win32::Graphics::Gdi::*;
use windows_sys::Win32::UI::HiDpi::GetDpiForSystem;
use windows_sys::Win32::UI::Shell::*;
use windows_sys::Win32::UI::WindowsAndMessaging::*;

use crate::config::MemoryMode;
use crate::icons;
use crate::lang::{Language, tr};
use crate::theme::{self, Canvas, Color};

const ICON_SIZES: [usize; 5] = [16, 20, 24, 32, 48];

/// Сообщение окну приложения о щелчке по значку.
pub const WM_TRAY: u32 = WM_APP + 1;
const ICON_ID: u32 = 1;

#[derive(Debug, Clone, PartialEq, Eq)]
pub enum TrayCommand {
    ChangeHotkey,
    ToggleAutostart,
    SetMemoryMode(MemoryMode),
    SetMicrophone(Option<String>),
    SetLanguage(Language),
    Exit,
}

/// Что показать в меню в момент открытия.
pub struct MenuState {
    pub hotkey: String,
    pub autostart: bool,
    pub memory_mode: MemoryMode,
    pub microphone: Option<String>,
    pub devices: Vec<String>,
    pub language: Language,
}

fn copy_into(target: &mut [u16], text: &str) {
    let (room, mut length) = (target.len() - 1, 0);
    for (slot, unit) in target.iter_mut().zip(text.encode_utf16().take(room)) {
        *slot = unit;
        length += 1;
    }
    target[length] = 0;
}

/// Значок из холста: графитовая плитка и микрофон `glyph` на нужный размер.
fn make_icon(size: usize, glyph: Color) -> HICON {
    let canvas = icons::app_icon(size, glyph);
    // SAFETY: буфер DIB имеет size*size пикселей; объекты GDI освобождаются здесь же.
    unsafe {
        let mut info: BITMAPINFO = std::mem::zeroed();
        info.bmiHeader.biSize = size_of::<BITMAPINFOHEADER>() as u32;
        info.bmiHeader.biWidth = size as i32;
        info.bmiHeader.biHeight = -(size as i32);
        info.bmiHeader.biPlanes = 1;
        info.bmiHeader.biBitCount = 32;
        let mut bits = null_mut();
        let image = CreateDIBSection(null_mut(), &info, DIB_RGB_COLORS, &mut bits, null_mut(), 0);
        if image.is_null() {
            return LoadIconW(null_mut(), IDI_APPLICATION);
        }
        std::ptr::copy_nonoverlapping(canvas.pixels.as_ptr(), bits.cast::<u32>(), size * size);
        let zeros = vec![0u8; size * size.div_ceil(16) * 2];
        let mask = CreateBitmap(size as i32, size as i32, 1, 1, zeros.as_ptr().cast());
        let icon_info = ICONINFO {
            fIcon: 1,
            xHotspot: 0,
            yHotspot: 0,
            hbmMask: mask,
            hbmColor: image,
        };
        let icon = CreateIconIndirect(&icon_info);
        DeleteObject(image);
        DeleteObject(mask);
        icon
    }
}

/// Размер значка в трее для этого разрешения: из 16, 20, 24, 32, 48 — не меньше нужного.
pub fn icon_size_for_dpi(dpi: u32) -> usize {
    let wanted = (16 * dpi).div_ceil(96) as usize;
    ICON_SIZES
        .into_iter()
        .find(|&size| size >= wanted)
        .unwrap_or(48)
}

/// Значок трея как картинка: обычный или «ошибка».
pub fn icon_image(size: usize, error: bool) -> Canvas {
    icons::app_icon(size, if error { theme::DANGER } else { theme::ACCENT })
}

/// Меню как оно выглядит на экране (для проверки глазами и тестов).
pub fn menu_preview(
    state: &MenuState,
    hover: Option<usize>,
    open: Option<usize>,
    dpi: i32,
) -> Canvas {
    menu::preview(state, hover, open, dpi)
}

pub struct Tray {
    window: HWND,
    normal: HICON,
    broken: HICON,
    error: bool,
}

impl Tray {
    pub fn new(window: HWND) -> Tray {
        // SAFETY: простой запрос разрешения системы.
        let size = icon_size_for_dpi(unsafe { GetDpiForSystem() });
        let tray = Tray {
            window,
            normal: make_icon(size, theme::ACCENT),
            broken: make_icon(size, theme::DANGER),
            error: false,
        };
        tray.add();
        tray
    }

    fn data(&self) -> NOTIFYICONDATAW {
        // SAFETY: структура из чисел и массивов, нули допустимы.
        let mut data: NOTIFYICONDATAW = unsafe { std::mem::zeroed() };
        data.cbSize = size_of::<NOTIFYICONDATAW>() as u32;
        data.hWnd = self.window;
        data.uID = ICON_ID;
        data
    }

    fn icon_data(&self) -> NOTIFYICONDATAW {
        let mut data = self.data();
        data.uFlags = NIF_MESSAGE | NIF_ICON | NIF_TIP;
        data.uCallbackMessage = WM_TRAY;
        data.hIcon = if self.error { self.broken } else { self.normal };
        let tip = if self.error {
            tr("Voice Bridge — ошибка", "Voice Bridge — error")
        } else {
            "Voice Bridge"
        };
        copy_into(&mut data.szTip, tip);
        data
    }

    /// Первый раз и после перезапуска панели задач.
    pub fn add(&self) {
        // SAFETY: структура заполнена, окно живо.
        unsafe { Shell_NotifyIconW(NIM_ADD, &self.icon_data()) };
    }

    pub fn remove(&self) {
        // SAFETY: структура заполнена.
        unsafe { Shell_NotifyIconW(NIM_DELETE, &self.data()) };
    }

    pub fn set_error(&mut self, error: bool) {
        self.error = error;
        self.update();
    }

    /// Перерисовывает значок и подсказку, например после смены языка.
    pub fn update(&self) {
        // SAFETY: структура заполнена.
        unsafe { Shell_NotifyIconW(NIM_MODIFY, &self.icon_data()) };
    }

    pub fn notify(&self, title: &str, text: &str) {
        let mut data = self.data();
        data.uFlags = NIF_INFO;
        data.dwInfoFlags = NIIF_INFO;
        copy_into(&mut data.szInfoTitle, title);
        copy_into(&mut data.szInfo, text);
        // SAFETY: структура заполнена.
        unsafe { Shell_NotifyIconW(NIM_MODIFY, &data) };
    }
}

/// Показывает меню у курсора и ждёт выбора. Пока оно открыто, окно получает сообщения.
pub fn show_menu(window: HWND, state: &MenuState) -> Option<TrayCommand> {
    window::run(window, menu::entries(state))
}
