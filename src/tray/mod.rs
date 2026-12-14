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
    /// Назначить клавишу, открывающую меню.
    ChangeMenuHotkey,
    ToggleAutostart,
    SetMemoryMode(MemoryMode),
    SetMicrophone(Option<String>),
    SetLanguage(Language),
    Exit,
}

impl TrayCommand {
    /// Настройка применяется, а меню остаётся открытым; захват клавиши и выход меню закрывают.
    pub fn keeps_menu_open(&self) -> bool {
        match self {
            TrayCommand::SetMicrophone(_)
            | TrayCommand::SetMemoryMode(_)
            | TrayCommand::ToggleAutostart
            | TrayCommand::SetLanguage(_) => true,
            TrayCommand::ChangeHotkey | TrayCommand::ChangeMenuHotkey | TrayCommand::Exit => false,
        }
    }
}

/// Откуда открыто меню.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum MenuOrigin {
    /// У курсора, как системное контекстное меню.
    Pointer,
}

/// Чем закончилось меню.
#[derive(Debug, Clone, PartialEq, Eq, Default)]
pub struct MenuOutcome {
    /// Команда, закрывшая меню (захват клавиши, выход); `None` — закрыто без выбора.
    pub command: Option<TrayCommand>,
    /// Точка на экране, если меню закрыто щелчком мимо него.
    pub closed_by_click_at: Option<(i32, i32)>,
}

/// Что показать в меню: снимается при открытии и заново после каждой применённой настройки.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct MenuState {
    pub hotkey: String,
    /// Имя клавиши меню; `None` — не задана.
    pub menu_hotkey: Option<String>,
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

/// Показывает меню и ждёт, пока его закроют. Пока оно открыто, окно приложения получает
/// сообщения. Настройку (`keeps_menu_open`) меню применяет сразу через `apply` и
/// перерисовывается по состоянию, которое та вернула; закрывающая команда — в ответе.
pub fn show_menu(
    window: HWND,
    state: &MenuState,
    origin: MenuOrigin,
    apply: &mut dyn FnMut(TrayCommand) -> MenuState,
) -> MenuOutcome {
    window::run(window, state, origin, apply)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn settings_keep_menu_open_and_key_capture_or_exit_close_it() {
        for command in [
            TrayCommand::SetMicrophone(None),
            TrayCommand::SetMicrophone(Some("Гарнитура".into())),
            TrayCommand::SetMemoryMode(MemoryMode::UnloadIdle),
            TrayCommand::ToggleAutostart,
            TrayCommand::SetLanguage(Language::En),
        ] {
            assert!(command.keeps_menu_open(), "{command:?}");
        }
        for command in [
            TrayCommand::ChangeHotkey,
            TrayCommand::ChangeMenuHotkey,
            TrayCommand::Exit,
        ] {
            assert!(!command.keeps_menu_open(), "{command:?}");
        }
    }
}
