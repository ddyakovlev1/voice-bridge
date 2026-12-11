//! Запуск вместе с Windows: `HKCU\...\Run`.

use std::env;
use std::io;
use std::os::windows::ffi::OsStrExt;
use std::ptr::null_mut;

use windows_sys::Win32::Foundation::{ERROR_FILE_NOT_FOUND, ERROR_SUCCESS};
use windows_sys::Win32::System::Registry::{
    HKEY_CURRENT_USER, REG_SZ, RRF_RT_REG_BINARY, RRF_RT_REG_SZ, RegDeleteKeyValueW, RegGetValueW,
    RegSetKeyValueW,
};

const RUN: &str = r"Software\Microsoft\Windows\CurrentVersion\Run";
/// Здесь диспетчер задач отмечает отключённые им записи.
const APPROVED: &str = r"Software\Microsoft\Windows\CurrentVersion\Explorer\StartupApproved\Run";
const NAME: &str = "VoiceBridge";

fn wide(text: &str) -> Vec<u16> {
    text.encode_utf16().chain([0]).collect()
}

fn read(key: &str, kind: u32) -> Option<Vec<u8>> {
    let (key, name) = (wide(key), wide(NAME));
    let mut data = vec![0u8; 4096];
    let mut size = data.len() as u32;
    // SAFETY: строки с нулём, размер буфера передан верно.
    let status = unsafe {
        RegGetValueW(
            HKEY_CURRENT_USER,
            key.as_ptr(),
            name.as_ptr(),
            kind,
            null_mut(),
            data.as_mut_ptr().cast(),
            &mut size,
        )
    };
    (status == ERROR_SUCCESS).then(|| {
        data.truncate(size as usize);
        data
    })
}

fn delete(key: &str) -> io::Result<()> {
    let (key, name) = (wide(key), wide(NAME));
    // SAFETY: строки с нулём на конце.
    let status = unsafe { RegDeleteKeyValueW(HKEY_CURRENT_USER, key.as_ptr(), name.as_ptr()) };
    match status {
        ERROR_SUCCESS | ERROR_FILE_NOT_FOUND => Ok(()),
        code => Err(io::Error::from_raw_os_error(code as i32)),
    }
}

/// Путь к своему exe в кавычках, как он должен лежать в реестре.
fn command() -> io::Result<Vec<u16>> {
    let exe = env::current_exe()?;
    let quote = u16::from(b'"');
    Ok([quote]
        .into_iter()
        .chain(exe.as_os_str().encode_wide())
        .chain([quote, 0])
        .collect())
}

fn write(command: &[u16]) -> io::Result<()> {
    let (key, name) = (wide(RUN), wide(NAME));
    // SAFETY: строки с нулём, размер данных в байтах соответствует массиву.
    let status = unsafe {
        RegSetKeyValueW(
            HKEY_CURRENT_USER,
            key.as_ptr(),
            name.as_ptr(),
            REG_SZ,
            command.as_ptr().cast(),
            size_of_val(command) as u32,
        )
    };
    match status {
        ERROR_SUCCESS => Ok(()),
        code => Err(io::Error::from_raw_os_error(code as i32)),
    }
}

pub fn is_enabled() -> bool {
    let disabled = read(APPROVED, RRF_RT_REG_BINARY)
        .is_some_and(|data| data.first().is_some_and(|b| b & 1 == 1));
    read(RUN, RRF_RT_REG_SZ).is_some() && !disabled
}

pub fn set(enabled: bool) -> io::Result<()> {
    // прежняя отметка диспетчера задач больше не действует
    delete(APPROVED)?;
    if enabled {
        write(&command()?)
    } else {
        delete(RUN)
    }
}

/// Программу переместили: переписать путь в записи автозапуска.
pub fn refresh() -> io::Result<()> {
    let Some(stored) = read(RUN, RRF_RT_REG_SZ) else {
        return Ok(());
    };
    let command = command()?;
    let expected: Vec<u8> = command.iter().flat_map(|u| u.to_le_bytes()).collect();
    if stored == expected {
        return Ok(());
    }
    write(&command)
}
