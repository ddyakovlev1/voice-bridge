//! Эмуляция ввода (`SendInput`) и запасной путь через буфер обмена.

mod focus;

pub use focus::{accepts_text, has_text_target};

use std::io;
use std::mem::size_of;
use std::ptr::{null, null_mut};

use windows_sys::Win32::Foundation::{CloseHandle, GlobalFree, HANDLE};
use windows_sys::Win32::Security::{
    GetTokenInformation, TOKEN_ELEVATION, TOKEN_QUERY, TokenElevation,
};
use windows_sys::Win32::System::DataExchange::{
    CloseClipboard, EmptyClipboard, OpenClipboard, SetClipboardData,
};
use windows_sys::Win32::System::Memory::{GMEM_MOVEABLE, GlobalAlloc, GlobalLock, GlobalUnlock};
use windows_sys::Win32::System::Threading::{
    GetCurrentProcess, OpenProcess, OpenProcessToken, PROCESS_QUERY_LIMITED_INFORMATION,
};
use windows_sys::Win32::UI::Input::KeyboardAndMouse::*;
use windows_sys::Win32::UI::WindowsAndMessaging::{
    CreateWindowExW, DestroyWindow, GetForegroundWindow, GetSystemMetrics,
    GetWindowThreadProcessId, HWND_MESSAGE, SM_CXVIRTUALSCREEN, SM_CYVIRTUALSCREEN,
    SM_XVIRTUALSCREEN, SM_YVIRTUALSCREEN,
};

use crate::config::{Input, MouseButton};

/// Пометка своих нажатий в `dwExtraInfo`: хук пропускает их мимо распознавателя.
pub const OWN_INPUT: usize = 0x5642_5247;

/// Эта клавиша никому не назначена: нажатие не даёт Win и Alt открыть меню.
const VK_MASK: u16 = 0xE8;
const CF_UNICODETEXT: u32 = 13;
/// Не все программы переваривают тысячи нажатий одним пакетом.
const UNITS_PER_BATCH: usize = 64;

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum InjectError {
    /// Активное окно запущено от администратора: ввод до него не дойдёт.
    Elevated,
    /// Система приняла не все нажатия.
    Blocked,
    /// В фокусе нет поля, куда можно печатать.
    NoTarget,
}

fn keyboard(vk: u16, scan: u16, flags: u32) -> INPUT {
    INPUT {
        r#type: INPUT_KEYBOARD,
        Anonymous: INPUT_0 {
            ki: KEYBDINPUT {
                wVk: vk,
                wScan: scan,
                dwFlags: flags,
                time: 0,
                dwExtraInfo: OWN_INPUT,
            },
        },
    }
}

fn mouse(dx: i32, dy: i32, data: u32, flags: u32) -> INPUT {
    INPUT {
        r#type: INPUT_MOUSE,
        Anonymous: INPUT_0 {
            mi: MOUSEINPUT {
                dx,
                dy,
                mouseData: data,
                dwFlags: flags,
                time: 0,
                dwExtraInfo: OWN_INPUT,
            },
        },
    }
}

fn send(inputs: &[INPUT]) -> bool {
    // SAFETY: массив и размер элемента соответствуют друг другу.
    let sent = unsafe {
        SendInput(
            inputs.len() as u32,
            inputs.as_ptr(),
            size_of::<INPUT>() as i32,
        )
    };
    sent as usize == inputs.len()
}

fn button_event(input: Input, down: bool) -> Option<INPUT> {
    let event = match input {
        Input::Key(vk) => {
            // стрелки, Insert/Delete, правые модификаторы, Win, Num /
            let extended = matches!(
                vk,
                0x21..=0x28 | 0x2D | 0x2E | 0x5B | 0x5C | 0x6F | 0xA3 | 0xA5
            );
            let mut flags = if extended { KEYEVENTF_EXTENDEDKEY } else { 0 };
            if !down {
                flags |= KEYEVENTF_KEYUP;
            }
            // SAFETY: вызов без указателей.
            let scan = unsafe { MapVirtualKeyW(u32::from(vk), MAPVK_VK_TO_VSC) } as u16;
            keyboard(vk, scan, flags)
        }
        Input::Mouse(button) => {
            let (press, release, data) = match button {
                MouseButton::Left => (MOUSEEVENTF_LEFTDOWN, MOUSEEVENTF_LEFTUP, 0),
                MouseButton::Right => (MOUSEEVENTF_RIGHTDOWN, MOUSEEVENTF_RIGHTUP, 0),
                MouseButton::Middle => (MOUSEEVENTF_MIDDLEDOWN, MOUSEEVENTF_MIDDLEUP, 0),
                MouseButton::X1 => (MOUSEEVENTF_XDOWN, MOUSEEVENTF_XUP, 1),
                MouseButton::X2 => (MOUSEEVENTF_XDOWN, MOUSEEVENTF_XUP, 2),
            };
            mouse(0, 0, data, if down { press } else { release })
        }
        Input::WheelUp | Input::WheelDown => return None,
    };
    Some(event)
}

/// Нажать и не отпускать: настоящее отпускание придёт от пользователя.
pub(crate) fn press(input: Input) {
    if let Some(event) = button_event(input, true) {
        send(&[event]);
    }
}

/// Повторить короткое нажатие, перехваченное хуком.
pub(crate) fn replay(input: Input) {
    if let (Some(down), Some(up)) = (button_event(input, true), button_event(input, false)) {
        send(&[down, up]);
    }
}

/// Нажать кнопку там, где её нажал пользователь, и вернуть курсор на место.
pub(crate) fn press_at(input: Input, origin: (i32, i32), now: (i32, i32)) {
    let Some(event) = button_event(input, true) else {
        return;
    };
    // SAFETY: вызовы без указателей.
    let (left, top, width, height) = unsafe {
        (
            GetSystemMetrics(SM_XVIRTUALSCREEN),
            GetSystemMetrics(SM_YVIRTUALSCREEN),
            GetSystemMetrics(SM_CXVIRTUALSCREEN).max(1),
            GetSystemMetrics(SM_CYVIRTUALSCREEN).max(1),
        )
    };
    let move_to = |(x, y): (i32, i32)| {
        let scale = |v: i32, size: i32| ((i64::from(v) * 65536 + 32768) / i64::from(size)) as i32;
        mouse(
            scale(x - left, width),
            scale(y - top, height),
            0,
            MOUSEEVENTF_MOVE | MOUSEEVENTF_ABSOLUTE | MOUSEEVENTF_VIRTUALDESK,
        )
    };
    send(&[move_to(origin), event, move_to(now)]);
}

pub(crate) fn mask() {
    send(&[
        keyboard(VK_MASK, 0, 0),
        keyboard(VK_MASK, 0, KEYEVENTF_KEYUP),
    ]);
}

/// Держит ли пользователь клавишу или кнопку (скрытые хуком система не видит).
pub fn is_down(input: Input) -> bool {
    let vk = match input {
        Input::Key(vk) => i32::from(vk),
        Input::Mouse(MouseButton::Left) => 1,
        Input::Mouse(MouseButton::Right) => 2,
        Input::Mouse(MouseButton::Middle) => 4,
        Input::Mouse(MouseButton::X1) => 5,
        Input::Mouse(MouseButton::X2) => 6,
        Input::WheelUp | Input::WheelDown => return false,
    };
    // SAFETY: вызов без указателей.
    unsafe { GetAsyncKeyState(vk) < 0 }
}

/// `None` — узнать не дали.
fn token_elevated(process: HANDLE) -> Option<bool> {
    // SAFETY: дескриптор процесса действителен, выходные буферы своего размера.
    unsafe {
        let mut token: HANDLE = null_mut();
        if OpenProcessToken(process, TOKEN_QUERY, &mut token) == 0 {
            return None;
        }
        let mut elevation = TOKEN_ELEVATION { TokenIsElevated: 0 };
        let mut length = 0;
        let ok = GetTokenInformation(
            token,
            TokenElevation,
            (&raw mut elevation).cast(),
            size_of::<TOKEN_ELEVATION>() as u32,
            &mut length,
        );
        CloseHandle(token);
        (ok != 0).then_some(elevation.TokenIsElevated != 0)
    }
}

/// Не даст ли система напечатать в активное окно (оно с правами администратора, мы без).
fn foreground_is_elevated() -> bool {
    // SAFETY: псевдодескриптор своего процесса закрывать не нужно.
    if token_elevated(unsafe { GetCurrentProcess() }) == Some(true) {
        return false;
    }
    // SAFETY: выходной указатель действителен, дескриптор закрывается.
    unsafe {
        let window = GetForegroundWindow();
        let mut process_id = 0;
        if window.is_null() || GetWindowThreadProcessId(window, &mut process_id) == 0 {
            return false;
        }
        let process = OpenProcess(PROCESS_QUERY_LIMITED_INFORMATION, 0, process_id);
        if process.is_null() {
            return true;
        }
        let elevated = token_elevated(process).unwrap_or(true);
        CloseHandle(process);
        elevated
    }
}

/// Печатает текст в активное поле, не трогая буфер обмена.
pub fn type_text(text: &str) -> Result<(), InjectError> {
    if foreground_is_elevated() {
        return Err(InjectError::Elevated);
    }
    // вне BMP получается суррогатная пара — две единицы подряд
    let units: Vec<u16> = text
        .encode_utf16()
        .filter(|&u| u != u16::from(b'\r'))
        .collect();
    for batch in units.chunks(UNITS_PER_BATCH) {
        let inputs: Vec<INPUT> = batch
            .iter()
            .flat_map(|&unit| {
                let (vk, scan, flags) = if unit == u16::from(b'\n') {
                    (VK_RETURN, 0, 0)
                } else {
                    (0, unit, KEYEVENTF_UNICODE)
                };
                [
                    keyboard(vk, scan, flags),
                    keyboard(vk, scan, flags | KEYEVENTF_KEYUP),
                ]
            })
            .collect();
        if !send(&inputs) {
            return Err(InjectError::Blocked);
        }
    }
    Ok(())
}

pub fn copy_to_clipboard(text: &str) -> io::Result<()> {
    let units: Vec<u16> = text.encode_utf16().chain([0]).collect();
    let class: Vec<u16> = "STATIC\0".encode_utf16().collect();
    // SAFETY: строки с нулём на конце; память передаётся буферу обмена только при успехе.
    unsafe {
        // без окна-владельца SetClipboardData после EmptyClipboard отказывает
        let owner = CreateWindowExW(
            0,
            class.as_ptr(),
            null(),
            0,
            0,
            0,
            0,
            0,
            HWND_MESSAGE,
            null_mut(),
            null_mut(),
            null(),
        );
        let result = (|| {
            // буфер на миг может быть занят другой программой
            let opened = (0..20).any(|_| {
                let ok = OpenClipboard(owner) != 0;
                if !ok {
                    std::thread::sleep(std::time::Duration::from_millis(10));
                }
                ok
            });
            if !opened {
                return Err(io::Error::last_os_error());
            }
            let result = (|| {
                if EmptyClipboard() == 0 {
                    return Err(io::Error::last_os_error());
                }
                let memory = GlobalAlloc(GMEM_MOVEABLE, units.len() * 2);
                if memory.is_null() {
                    return Err(io::Error::last_os_error());
                }
                let target = GlobalLock(memory).cast::<u16>();
                if target.is_null() {
                    GlobalFree(memory);
                    return Err(io::Error::last_os_error());
                }
                std::ptr::copy_nonoverlapping(units.as_ptr(), target, units.len());
                GlobalUnlock(memory);
                if SetClipboardData(CF_UNICODETEXT, memory).is_null() {
                    GlobalFree(memory);
                    return Err(io::Error::last_os_error());
                }
                Ok(())
            })();
            CloseClipboard();
            result
        })();
        DestroyWindow(owner);
        result
    }
}
