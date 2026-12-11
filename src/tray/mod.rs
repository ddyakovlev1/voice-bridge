//! Значок в трее и его меню.

use std::ptr::{null, null_mut};

use windows_sys::Win32::Foundation::{HWND, POINT};
use windows_sys::Win32::Graphics::Gdi::*;
use windows_sys::Win32::UI::Shell::*;
use windows_sys::Win32::UI::WindowsAndMessaging::*;

use crate::config::MemoryMode;

/// Сообщение окну приложения о щелчке по значку.
pub const WM_TRAY: u32 = WM_APP + 1;
const ICON_ID: u32 = 1;

const CMD_HOTKEY: usize = 1;
const CMD_AUTOSTART: usize = 2;
const CMD_KEEP: usize = 3;
const CMD_UNLOAD: usize = 4;
const CMD_EXIT: usize = 5;
const CMD_MIC_DEFAULT: usize = 100;

#[derive(Debug, Clone, PartialEq, Eq)]
pub enum TrayCommand {
    ChangeHotkey,
    ToggleAutostart,
    SetMemoryMode(MemoryMode),
    SetMicrophone(Option<String>),
    Exit,
}

/// Что показать в меню в момент открытия.
pub struct MenuState {
    pub hotkey: String,
    pub autostart: bool,
    pub memory_mode: MemoryMode,
    pub microphone: Option<String>,
    pub devices: Vec<String>,
}

fn wide(text: &str) -> Vec<u16> {
    text.encode_utf16().chain([0]).collect()
}

fn copy_into(target: &mut [u16], text: &str) {
    let (room, mut length) = (target.len() - 1, 0);
    for (slot, unit) in target.iter_mut().zip(text.encode_utf16().take(room)) {
        *slot = unit;
        length += 1;
    }
    target[length] = 0;
}

/// Микрофон на цветном круге, рисуется в памяти: ресурсов в exe нет.
fn make_icon(color: [u8; 3]) -> HICON {
    const SIZE: i32 = 32;
    // 0xAARRGGBB, строки сверху вниз
    let pixel = |x: i32, y: i32| -> u32 {
        let (dx, dy) = (x as f32 + 0.5 - 16.0, y as f32 + 0.5 - 16.0);
        if dx.hypot(dy) > 15.5 {
            return 0;
        }
        let capsule = dx.hypot(dy - dy.clamp(-6.5, -1.0)) <= 4.0;
        let arc = dx.hypot(dy + 1.0);
        let holder = (6.5..=8.5).contains(&arc) && dy >= -1.0;
        let stem = dx.abs() <= 1.2 && (7.0..=10.5).contains(&dy);
        let foot = dx.abs() <= 4.5 && (9.0..=11.0).contains(&dy);
        let [r, g, b] = if capsule || holder || stem || foot {
            [255, 255, 255]
        } else {
            color
        };
        0xFF00_0000 | u32::from(r) << 16 | u32::from(g) << 8 | u32::from(b)
    };
    // SAFETY: буфер DIB имеет SIZE*SIZE пикселей; объекты GDI освобождаются здесь же.
    unsafe {
        let mut info: BITMAPINFO = std::mem::zeroed();
        info.bmiHeader.biSize = size_of::<BITMAPINFOHEADER>() as u32;
        info.bmiHeader.biWidth = SIZE;
        info.bmiHeader.biHeight = -SIZE;
        info.bmiHeader.biPlanes = 1;
        info.bmiHeader.biBitCount = 32;
        let mut bits = null_mut();
        let image = CreateDIBSection(null_mut(), &info, DIB_RGB_COLORS, &mut bits, null_mut(), 0);
        if image.is_null() {
            return LoadIconW(null_mut(), IDI_APPLICATION);
        }
        let pixels = std::slice::from_raw_parts_mut(bits.cast::<u32>(), (SIZE * SIZE) as usize);
        for (i, p) in pixels.iter_mut().enumerate() {
            *p = pixel(i as i32 % SIZE, i as i32 / SIZE);
        }
        let zeros = [0u8; 4 * SIZE as usize];
        let mask = CreateBitmap(SIZE, SIZE, 1, 1, zeros.as_ptr().cast());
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

pub struct Tray {
    window: HWND,
    normal: HICON,
    broken: HICON,
    error: bool,
}

impl Tray {
    pub fn new(window: HWND) -> Tray {
        let tray = Tray {
            window,
            normal: make_icon([45, 110, 220]),
            broken: make_icon([205, 60, 45]),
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
            "Voice Bridge — ошибка"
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

/// # Safety
/// `menu` — действительное меню.
unsafe fn item(menu: HMENU, id: usize, text: &str, checked: bool) {
    // амперсанд в меню — это подчёркивание
    let text = wide(&text.replace('&', "&&"));
    let flags = MF_STRING | if checked { MF_CHECKED } else { 0 };
    // SAFETY: строка с нулём на конце, меню копирует её.
    unsafe { AppendMenuW(menu, flags, id, text.as_ptr()) };
}

/// # Safety
/// Оба меню действительны; `child` переходит во владение `menu`.
unsafe fn submenu(menu: HMENU, text: &str, child: HMENU) {
    let text = wide(text);
    // SAFETY: строка с нулём на конце.
    unsafe { AppendMenuW(menu, MF_POPUP, child as usize, text.as_ptr()) };
}

/// Показывает меню у курсора и ждёт выбора. Пока оно открыто, окно получает сообщения.
pub(crate) fn show_menu(window: HWND, state: &MenuState) -> Option<TrayCommand> {
    // отключённый выбранный микрофон остаётся в списке
    let missing = state
        .microphone
        .as_ref()
        .filter(|chosen| !state.devices.contains(chosen));

    // SAFETY: меню уничтожается здесь же вместе с подменю.
    let chosen = unsafe {
        let microphones = CreatePopupMenu();
        item(
            microphones,
            CMD_MIC_DEFAULT,
            "Системный по умолчанию",
            state.microphone.is_none(),
        );
        for (i, name) in state.devices.iter().enumerate() {
            let checked = state.microphone.as_deref() == Some(name);
            item(microphones, CMD_MIC_DEFAULT + 1 + i, name, checked);
        }
        if let Some(name) = missing {
            item(microphones, 0, &format!("{name} (отключён)"), true);
        }

        let memory = CreatePopupMenu();
        item(
            memory,
            CMD_KEEP,
            "Держать модель всегда",
            state.memory_mode == MemoryMode::KeepLoaded,
        );
        item(
            memory,
            CMD_UNLOAD,
            "Выгружать в простое (10 минут)",
            state.memory_mode == MemoryMode::UnloadIdle,
        );

        let menu = CreatePopupMenu();
        let hotkey = format!("Горячая клавиша: {}…", state.hotkey);
        item(menu, CMD_HOTKEY, &hotkey, false);
        submenu(menu, "Микрофон", microphones);
        item(
            menu,
            CMD_AUTOSTART,
            "Запускать вместе с Windows",
            state.autostart,
        );
        submenu(menu, "Память", memory);
        AppendMenuW(menu, MF_SEPARATOR, 0, null());
        item(menu, CMD_EXIT, "Выход", false);

        let mut cursor = POINT { x: 0, y: 0 };
        GetCursorPos(&mut cursor);
        // без этого меню не закрывается щелчком мимо
        SetForegroundWindow(window);
        let chosen = TrackPopupMenu(
            menu,
            TPM_RETURNCMD | TPM_NONOTIFY | TPM_RIGHTBUTTON,
            cursor.x,
            cursor.y,
            0,
            window,
            null(),
        );
        PostMessageW(window, WM_NULL, 0, 0);
        DestroyMenu(menu);
        chosen as usize
    };

    Some(match chosen {
        CMD_HOTKEY => TrayCommand::ChangeHotkey,
        CMD_AUTOSTART => TrayCommand::ToggleAutostart,
        CMD_KEEP => TrayCommand::SetMemoryMode(MemoryMode::KeepLoaded),
        CMD_UNLOAD => TrayCommand::SetMemoryMode(MemoryMode::UnloadIdle),
        CMD_EXIT => TrayCommand::Exit,
        CMD_MIC_DEFAULT => TrayCommand::SetMicrophone(None),
        id if id > CMD_MIC_DEFAULT => {
            let name = state.devices.get(id - CMD_MIC_DEFAULT - 1)?;
            TrayCommand::SetMicrophone(Some(name.clone()))
        }
        _ => return None,
    })
}
