use std::collections::BTreeMap;
use std::ffi::c_void;
use std::fs;
use std::io;
use std::os::windows::ffi::{OsStrExt, OsStringExt};
use std::path::{Path, PathBuf};
use std::ptr::{null, null_mut};
use std::sync::OnceLock;

use windows_sys::Win32::Foundation::{
    CloseHandle, ERROR_FILE_NOT_FOUND, ERROR_NO_MORE_ITEMS, ERROR_PATH_NOT_FOUND, ERROR_SUCCESS,
    HWND, LPARAM,
};
use windows_sys::Win32::System::Com::{
    CLSCTX_INPROC_SERVER, COINIT_APARTMENTTHREADED, CoCreateInstance, CoInitializeEx,
    CoTaskMemFree, CoUninitialize,
};
use windows_sys::Win32::System::Environment::ExpandEnvironmentStringsW;
use windows_sys::Win32::System::Registry::{
    HKEY, HKEY_CURRENT_USER, HKEY_LOCAL_MACHINE, KEY_ENUMERATE_SUB_KEYS, KEY_QUERY_VALUE,
    KEY_SET_VALUE, REG_DWORD, REG_EXPAND_SZ, REG_OPTION_VOLATILE, REG_SZ, RegCloseKey,
    RegCreateKeyExW, RegDeleteValueW, RegEnumKeyExW, RegOpenKeyExW, RegQueryValueExW,
    RegSetValueExW,
};
use windows_sys::Win32::System::Threading::{
    OpenProcess, PROCESS_QUERY_LIMITED_INFORMATION, QueryFullProcessImageNameW,
};
use windows_sys::Win32::UI::Shell::{
    FOLDERID_CommonPrograms, FOLDERID_Programs, SHGetKnownFolderPath,
};
use windows_sys::Win32::UI::WindowsAndMessaging::{
    EnumWindows, GetForegroundWindow, GetWindowThreadProcessId, IsWindowVisible, WNDENUMPROC,
};
use windows_sys::core::{GUID, HRESULT};

use crate::hotkey::Input;

const IGNORE_KEY: &str = r"Software\VoiceBridge";
const IGNORE_VALUE: &str = "IgnoreHotkeyUntilReboot";
const UNINSTALL_KEY: &str = r"Software\Microsoft\Windows\CurrentVersion\Uninstall";
const APP_PATHS_KEY: &str = r"Software\Microsoft\Windows\CurrentVersion\App Paths";
const WOW_UNINSTALL_KEY: &str = r"Software\WOW6432Node\Microsoft\Windows\CurrentVersion\Uninstall";

fn wide(text: &str) -> Vec<u16> {
    text.encode_utf16().chain([0]).collect()
}

fn registry_error(status: u32) -> io::Error {
    io::Error::from_raw_os_error(status as i32)
}

fn read_flag_at(path: &str, value_name: &str) -> bool {
    let (path, value_name) = (wide(path), wide(value_name));
    let mut key = null_mut();
    // SAFETY: имена завершены нулём, а дескриптор закрывается после чтения.
    unsafe {
        if RegOpenKeyExW(
            HKEY_CURRENT_USER,
            path.as_ptr(),
            0,
            KEY_QUERY_VALUE,
            &mut key,
        ) != ERROR_SUCCESS
        {
            return false;
        }
        let mut kind = 0;
        let mut bytes = size_of::<u32>() as u32;
        let mut value = 0u32;
        let status = RegQueryValueExW(
            key,
            value_name.as_ptr(),
            null(),
            &mut kind,
            (&mut value as *mut u32).cast(),
            &mut bytes,
        );
        RegCloseKey(key);
        status == ERROR_SUCCESS
            && kind == REG_DWORD
            && bytes == size_of::<u32>() as u32
            && value != 0
    }
}

fn set_flag_at(path: &str, value_name: &str, on: bool) -> io::Result<()> {
    let (path, value_name) = (wide(path), wide(value_name));
    // SAFETY: строки имеют завершающий ноль; каждый успешно открытый ключ закрывается.
    unsafe {
        if on {
            let mut key = null_mut();
            let mut disposition = 0;
            let status = RegCreateKeyExW(
                HKEY_CURRENT_USER,
                path.as_ptr(),
                0,
                null(),
                REG_OPTION_VOLATILE,
                KEY_QUERY_VALUE | KEY_SET_VALUE,
                null(),
                &mut key,
                &mut disposition,
            );
            if status != ERROR_SUCCESS {
                return Err(registry_error(status));
            }
            let value = 1u32;
            let status = RegSetValueExW(
                key,
                value_name.as_ptr(),
                0,
                REG_DWORD,
                (&value as *const u32).cast(),
                size_of_val(&value) as u32,
            );
            RegCloseKey(key);
            if status == ERROR_SUCCESS {
                Ok(())
            } else {
                Err(registry_error(status))
            }
        } else {
            let mut key = null_mut();
            let status =
                RegOpenKeyExW(HKEY_CURRENT_USER, path.as_ptr(), 0, KEY_SET_VALUE, &mut key);
            if status == ERROR_FILE_NOT_FOUND || status == ERROR_PATH_NOT_FOUND {
                return Ok(());
            }
            if status != ERROR_SUCCESS {
                return Err(registry_error(status));
            }
            let status = RegDeleteValueW(key, value_name.as_ptr());
            RegCloseKey(key);
            if status == ERROR_SUCCESS || status == ERROR_FILE_NOT_FOUND {
                Ok(())
            } else {
                Err(registry_error(status))
            }
        }
    }
}

/// Состояние глобального игнорирования на текущую загрузку Windows.
pub fn until_reboot() -> bool {
    read_flag_at(IGNORE_KEY, IGNORE_VALUE)
}

/// Включает volatile-значение, которое Windows удалит при перезагрузке.
pub fn set_until_reboot(on: bool) -> io::Result<()> {
    set_flag_at(IGNORE_KEY, IGNORE_VALUE, on)
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Program {
    pub name: String,
    pub key: String,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord)]
enum Source {
    Running,
    AppPaths,
    Uninstall,
    Shortcut,
}

#[derive(Default)]
struct Catalog {
    programs: BTreeMap<String, (Program, Source)>,
}

impl Catalog {
    fn insert(&mut self, name: &str, path: &str, source: Source) {
        let key = app_key(path);
        if key.is_empty() {
            return;
        }
        let name = if name.trim().is_empty() {
            app_name(&key)
        } else {
            name.trim().to_string()
        };
        let program = Program {
            name,
            key: key.clone(),
        };
        match self.programs.get_mut(&key) {
            Some((stored, priority)) if source > *priority => {
                *stored = program;
                *priority = source;
            }
            None => {
                self.programs.insert(key, (program, source));
            }
            _ => {}
        }
    }

    fn finish(self) -> Vec<Program> {
        let mut programs: Vec<_> = self
            .programs
            .into_values()
            .map(|(program, _)| program)
            .collect();
        programs.sort_by(|left, right| {
            left.name
                .to_lowercase()
                .cmp(&right.name.to_lowercase())
                .then_with(|| left.key.cmp(&right.key))
        });
        programs
    }
}

fn parse_display_icon(value: &str) -> Option<String> {
    let value = value.trim();
    if value.is_empty() {
        return None;
    }
    let path = if let Some(quoted) = value.strip_prefix('"') {
        let end = quoted.find('"')?;
        &quoted[..end]
    } else {
        match value.rsplit_once(',') {
            Some((path, index)) if index.trim().parse::<i32>().is_ok() => path,
            _ => value,
        }
    };
    let path = path.trim();
    (!path.is_empty()).then(|| path.to_string())
}

fn open_registry_key(root: HKEY, path: &str, access: u32) -> Option<HKEY> {
    let path = wide(path);
    let mut key = null_mut();
    // SAFETY: строка завершается нулём, выходной дескриптор записывается по своему адресу.
    let status = unsafe { RegOpenKeyExW(root, path.as_ptr(), 0, access, &mut key) };
    (status == ERROR_SUCCESS).then_some(key)
}

fn registry_subkeys(key: HKEY) -> Vec<String> {
    let mut names = Vec::new();
    let mut index = 0;
    loop {
        let mut name = vec![0u16; 512];
        let mut length = name.len() as u32;
        // SAFETY: буферы и их длины переданы верно; необязательные выходы не запрашиваются.
        let status = unsafe {
            RegEnumKeyExW(
                key,
                index,
                name.as_mut_ptr(),
                &mut length,
                null(),
                null_mut(),
                null_mut(),
                null_mut(),
            )
        };
        if status == ERROR_NO_MORE_ITEMS {
            break;
        }
        if status != ERROR_SUCCESS {
            break;
        }
        name.truncate(length as usize);
        names.push(String::from_utf16_lossy(&name));
        index += 1;
    }
    names
}

fn read_registry_string(key: HKEY, value_name: &str) -> Option<String> {
    let value_name = wide(value_name);
    let mut kind = 0;
    let mut bytes = 0;
    // SAFETY: первый вызов запрашивает размер значения, не записывая в данные.
    let status = unsafe {
        RegQueryValueExW(
            key,
            value_name.as_ptr(),
            null(),
            &mut kind,
            null_mut(),
            &mut bytes,
        )
    };
    if status != ERROR_SUCCESS
        || !matches!(kind, REG_SZ | REG_EXPAND_SZ)
        || bytes < size_of::<u16>() as u32
        || bytes % size_of::<u16>() as u32 != 0
    {
        return None;
    }
    let mut data = vec![0u8; bytes as usize];
    // SAFETY: буфер выделен по размеру, который вернул предыдущий вызов.
    let status = unsafe {
        RegQueryValueExW(
            key,
            value_name.as_ptr(),
            null(),
            &mut kind,
            data.as_mut_ptr(),
            &mut bytes,
        )
    };
    if status != ERROR_SUCCESS || !matches!(kind, REG_SZ | REG_EXPAND_SZ) {
        return None;
    }
    data.truncate(bytes as usize);
    let (pairs, _) = data.as_chunks::<2>();
    let units: Vec<u16> = pairs.iter().map(|pair| u16::from_le_bytes(*pair)).collect();
    let end = units
        .iter()
        .position(|&unit| unit == 0)
        .unwrap_or(units.len());
    let value = String::from_utf16_lossy(&units[..end]);
    (!value.trim().is_empty()).then(|| value.trim().to_string())
}

fn expand_environment(value: &str) -> String {
    let source = wide(value);
    // SAFETY: нулевой размер запрашивает необходимую длину.
    let needed = unsafe { ExpandEnvironmentStringsW(source.as_ptr(), null_mut(), 0) };
    if needed == 0 {
        return value.to_string();
    }
    let mut expanded = vec![0u16; needed as usize];
    // SAFETY: буфер выделен по длине из первого вызова.
    let written = unsafe {
        ExpandEnvironmentStringsW(
            source.as_ptr(),
            expanded.as_mut_ptr(),
            expanded.len() as u32,
        )
    };
    if written == 0 || written as usize > expanded.len() {
        return value.to_string();
    }
    expanded.truncate((written as usize).saturating_sub(1));
    String::from_utf16_lossy(&expanded)
}

fn is_executable(path: &Path) -> bool {
    path.extension()
        .is_some_and(|extension| extension.to_string_lossy().eq_ignore_ascii_case("exe"))
        && path.is_file()
}

fn existing_executable(value: &str) -> Option<PathBuf> {
    let path = PathBuf::from(value.trim().trim_matches('"'));
    is_executable(&path).then_some(path)
}

fn collect_uninstall(catalog: &mut Catalog) {
    for (root, path) in [
        (HKEY_CURRENT_USER, UNINSTALL_KEY),
        (HKEY_LOCAL_MACHINE, UNINSTALL_KEY),
        (HKEY_LOCAL_MACHINE, WOW_UNINSTALL_KEY),
    ] {
        let Some(key) = open_registry_key(root, path, KEY_QUERY_VALUE | KEY_ENUMERATE_SUB_KEYS)
        else {
            continue;
        };
        for subkey_name in registry_subkeys(key) {
            let Some(subkey) = open_registry_key(key, &subkey_name, KEY_QUERY_VALUE) else {
                continue;
            };
            if let (Some(name), Some(icon)) = (
                read_registry_string(subkey, "DisplayName"),
                read_registry_string(subkey, "DisplayIcon").and_then(|v| parse_display_icon(&v)),
            ) {
                let path = expand_environment(&icon);
                if let Some(exe) = existing_executable(&path) {
                    catalog.insert(&name, &exe.to_string_lossy(), Source::Uninstall);
                }
            }
            // SAFETY: дескриптор открыт выше и больше не используется.
            unsafe { RegCloseKey(subkey) };
        }
        // SAFETY: дескриптор открыт выше и больше не используется.
        unsafe { RegCloseKey(key) };
    }
}

fn collect_app_paths(catalog: &mut Catalog) {
    for root in [HKEY_CURRENT_USER, HKEY_LOCAL_MACHINE] {
        let Some(key) = open_registry_key(
            root,
            APP_PATHS_KEY,
            KEY_QUERY_VALUE | KEY_ENUMERATE_SUB_KEYS,
        ) else {
            continue;
        };
        for subkey_name in registry_subkeys(key) {
            let Some(subkey) = open_registry_key(key, &subkey_name, KEY_QUERY_VALUE) else {
                continue;
            };
            if let Some(value) = read_registry_string(subkey, "") {
                let path = expand_environment(&value);
                if let Some(exe) = existing_executable(&path) {
                    let name = app_name(&subkey_name);
                    catalog.insert(&name, &exe.to_string_lossy(), Source::AppPaths);
                }
            }
            // SAFETY: дескриптор открыт выше и больше не используется.
            unsafe { RegCloseKey(subkey) };
        }
        // SAFETY: дескриптор открыт выше и больше не используется.
        unsafe { RegCloseKey(key) };
    }
}

struct ComInterface(*mut c_void);

impl ComInterface {
    /// Метод с указанным индексом в таблице виртуальных функций COM.
    ///
    /// # Safety
    /// Индекс и тип функции должны соответствовать интерфейсу объекта.
    unsafe fn method<F: Copy>(&self, index: usize) -> F {
        // SAFETY: объект COM содержит указатель на действительную таблицу функций.
        unsafe {
            let table = *self.0.cast::<*const *const c_void>();
            std::mem::transmute_copy(&*table.add(index))
        }
    }
}

impl Drop for ComInterface {
    fn drop(&mut self) {
        // SAFETY: слот 2 интерфейса IUnknown — Release.
        unsafe {
            let release: unsafe extern "system" fn(*mut c_void) -> u32 = self.method(2);
            release(self.0);
        }
    }
}

const CLSID_SHELL_LINK: GUID = GUID::from_u128(0x00021401_0000_0000_c000_000000000046);
const IID_SHELL_LINK_W: GUID = GUID::from_u128(0x000214f9_0000_0000_c000_000000000046);
const IID_PERSIST_FILE: GUID = GUID::from_u128(0x0000010b_0000_0000_c000_000000000046);

type QueryInterface =
    unsafe extern "system" fn(*mut c_void, *const GUID, *mut *mut c_void) -> HRESULT;
type PersistLoad = unsafe extern "system" fn(*mut c_void, *const u16, u32) -> HRESULT;
type ShellLinkGetPath =
    unsafe extern "system" fn(*mut c_void, *mut u16, i32, *mut c_void, u32) -> HRESULT;

fn shortcut_target(path: &Path) -> Option<PathBuf> {
    // SAFETY: COM pointers are checked and released through ComInterface.
    unsafe {
        let mut link = null_mut();
        if CoCreateInstance(
            &CLSID_SHELL_LINK,
            null_mut(),
            CLSCTX_INPROC_SERVER,
            &IID_SHELL_LINK_W,
            &mut link,
        ) < 0
            || link.is_null()
        {
            return None;
        }
        let link = ComInterface(link);
        let query: QueryInterface = link.method(0);
        let mut persist = null_mut();
        if query(link.0, &IID_PERSIST_FILE, &mut persist) < 0 || persist.is_null() {
            return None;
        }
        let persist = ComInterface(persist);
        let load: PersistLoad = persist.method(5);
        let path_wide: Vec<u16> = path.as_os_str().encode_wide().chain([0]).collect();
        if load(persist.0, path_wide.as_ptr(), 0) < 0 {
            return None;
        }
        let get_path: ShellLinkGetPath = link.method(3);
        let mut target = vec![0u16; 32_768];
        if get_path(
            link.0,
            target.as_mut_ptr(),
            target.len() as i32,
            null_mut(),
            0,
        ) < 0
        {
            return None;
        }
        let end = target
            .iter()
            .position(|&unit| unit == 0)
            .unwrap_or(target.len());
        (end > 0).then(|| PathBuf::from(std::ffi::OsString::from_wide(&target[..end])))
    }
}

fn known_folder_path(folder: &GUID) -> Option<PathBuf> {
    let mut path = null_mut();
    // SAFETY: SHGetKnownFolderPath allocates the returned path, released below.
    let result = unsafe { SHGetKnownFolderPath(folder, 0, null_mut(), &mut path) };
    if result < 0 || path.is_null() {
        return None;
    }
    // SAFETY: the shell returns a NUL-terminated UTF-16 string.
    let length = unsafe {
        let mut length = 0;
        while *path.add(length) != 0 {
            length += 1;
        }
        length
    };
    // SAFETY: the path pointer came from SHGetKnownFolderPath and is freed exactly once.
    let result = unsafe {
        let value = PathBuf::from(std::ffi::OsString::from_wide(std::slice::from_raw_parts(
            path, length,
        )));
        CoTaskMemFree(path.cast());
        value
    };
    Some(result)
}

fn collect_shortcut_dir(directory: &Path, catalog: &mut Catalog) {
    let Ok(entries) = fs::read_dir(directory) else {
        return;
    };
    for entry in entries.flatten() {
        let path = entry.path();
        let Ok(file_type) = entry.file_type() else {
            continue;
        };
        if file_type.is_dir() {
            collect_shortcut_dir(&path, catalog);
            continue;
        }
        if !file_type.is_file()
            || !path
                .extension()
                .is_some_and(|extension| extension.to_string_lossy().eq_ignore_ascii_case("lnk"))
        {
            continue;
        }
        let Some(target) = shortcut_target(&path).filter(|target| is_executable(target)) else {
            continue;
        };
        let name = path
            .file_stem()
            .map(|name| name.to_string_lossy())
            .unwrap_or_default();
        catalog.insert(&name, &target.to_string_lossy(), Source::Shortcut);
    }
}

fn collect_start_menu(catalog: &mut Catalog) {
    // COM инициализируется только на время чтения ярлыков.
    if unsafe { CoInitializeEx(null(), COINIT_APARTMENTTHREADED as u32) } < 0 {
        return;
    }
    for folder in [&FOLDERID_Programs, &FOLDERID_CommonPrograms] {
        if let Some(path) = known_folder_path(folder) {
            collect_shortcut_dir(&path, catalog);
        }
    }
    // Для S_OK и S_FALSE CoInitializeEx требует парный вызов.
    unsafe { CoUninitialize() };
}

fn process_path(process_id: u32) -> Option<PathBuf> {
    // SAFETY: дескриптор процесса закрывается независимо от результата запроса пути.
    unsafe {
        let process = OpenProcess(PROCESS_QUERY_LIMITED_INFORMATION, 0, process_id);
        if process.is_null() {
            return None;
        }
        let mut path = vec![0u16; 32_768];
        let mut length = path.len() as u32;
        let ok = QueryFullProcessImageNameW(process, 0, path.as_mut_ptr(), &mut length);
        CloseHandle(process);
        if ok == 0 || length == 0 || length as usize > path.len() {
            return None;
        }
        Some(PathBuf::from(std::ffi::OsString::from_wide(
            &path[..length as usize],
        )))
    }
}

fn path_for_window(window: HWND) -> Option<PathBuf> {
    let mut process_id = 0;
    // SAFETY: запрашивается PID для окна; при исчезновении API вернёт 0.
    if unsafe { GetWindowThreadProcessId(window, &mut process_id) } == 0 || process_id == 0 {
        return None;
    }
    process_path(process_id)
}

unsafe extern "system" fn collect_window(window: HWND, data: LPARAM) -> i32 {
    // SAFETY: вызывается EnumWindows с указателем на живой Catalog.
    unsafe {
        if IsWindowVisible(window) == 0 {
            return 1;
        }
        let catalog = &mut *(data as *mut Catalog);
        if let Some(path) = path_for_window(window).filter(|path| is_executable(path)) {
            let name = path
                .file_stem()
                .map(|name| name.to_string_lossy())
                .unwrap_or_default();
            catalog.insert(&name, &path.to_string_lossy(), Source::Running);
        }
        1
    }
}

fn collect_visible_windows(catalog: &mut Catalog) {
    let callback: WNDENUMPROC = Some(collect_window);
    // SAFETY: callback receives the live Catalog pointer and does not retain it.
    unsafe { EnumWindows(callback, (catalog as *mut Catalog) as LPARAM) };
}

/// Полный путь exe активного окна как `app_key`; неизвестный и собственный процесс не игнорируется.
pub fn foreground_key() -> Option<String> {
    let window = unsafe { GetForegroundWindow() };
    if window.is_null() {
        return None;
    }
    let path = path_for_window(window)?;
    let key = app_key(&path.to_string_lossy());
    static OWN_KEY: OnceLock<Option<String>> = OnceLock::new();
    let own = OWN_KEY.get_or_init(|| {
        std::env::current_exe()
            .ok()
            .map(|path| app_key(&path.to_string_lossy()))
    });
    (own.as_ref() != Some(&key)).then_some(key)
}

/// Программы из ярлыков Start Menu, Uninstall, App Paths и видимых окон.
pub fn catalog() -> Vec<Program> {
    let mut catalog = Catalog::default();
    collect_start_menu(&mut catalog);
    collect_uninstall(&mut catalog);
    collect_app_paths(&mut catalog);
    collect_visible_windows(&mut catalog);
    catalog.finish()
}

#[derive(Debug, Clone, PartialEq, Eq, Default)]
pub struct Rules {
    pub until_reboot: bool,
    pub apps: Vec<String>,
}

impl Rules {
    /// Число выбранных ключей программ.
    pub fn app_count(&self) -> usize {
        self.apps.len()
    }

    /// Проверяет глобальный флаг и пути с нормализацией разделителей и регистра.
    pub fn ignores_key(&self, key: &str) -> bool {
        self.until_reboot || self.apps.iter().any(|app| app_key(app) == app_key(key))
    }
}

/// Фильтрует новое срабатывание и держит нажатие подавленным до отпускания.
#[derive(Debug, Default)]
pub struct Suppressor {
    suppressed: Vec<Input>,
}

impl Suppressor {
    /// Снимает старые подавления при начале захвата новой клавиши.
    pub(crate) fn clear(&mut self) {
        self.suppressed.clear();
    }

    /// Возвращает `true`, если событие не надо отдавать распознавателю.
    pub fn intercept(
        &mut self,
        input: Input,
        down: bool,
        idle: bool,
        hotkey_part: bool,
        rules: &Rules,
        foreground_ignored: impl FnOnce() -> bool,
    ) -> bool {
        if self.suppressed.contains(&input) {
            if !down {
                self.suppressed.retain(|&suppressed| suppressed != input);
            }
            return true;
        }
        if !down || !idle {
            return false;
        }

        let ignored = if rules.until_reboot {
            true
        } else if !rules.apps.is_empty() && hotkey_part {
            foreground_ignored()
        } else {
            false
        };
        if !ignored {
            return false;
        }
        if !matches!(input, Input::WheelUp | Input::WheelDown) {
            self.suppressed.push(input);
        }
        true
    }
}

/// Нормализованный ключ приложения: пробелы по краям удалены, разделитель — `\`, регистр снижен.
pub fn app_key(path: &str) -> String {
    path.trim().replace('/', r"\").to_lowercase()
}

/// Имя для отсутствующей программы — файл ключа без пути и расширения `.exe`.
pub fn app_name(key: &str) -> String {
    let file = key.rsplit(['\\', '/']).next().unwrap_or(key);
    match file.rsplit_once('.') {
        Some((stem, extension)) if extension.eq_ignore_ascii_case("exe") => stem.to_string(),
        _ => file.to_string(),
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::hotkey::{Input, MouseButton};
    use windows_sys::Win32::System::Registry::{HKEY_CURRENT_USER, RegDeleteTreeW};

    fn wide(text: &str) -> Vec<u16> {
        text.encode_utf16().chain([0]).collect()
    }

    struct TestKey(Vec<u16>);

    impl Drop for TestKey {
        fn drop(&mut self) {
            // SAFETY: this test-owned key is isolated by its process id and removed on exit.
            unsafe { RegDeleteTreeW(HKEY_CURRENT_USER, self.0.as_ptr()) };
        }
    }

    #[test]
    fn app_key_trims_normalizes_separators_and_case() {
        assert_eq!(
            app_key("  C:/Users/Danil/Apps/Voice.EXE  "),
            r"c:\users\danil\apps\voice.exe"
        );
    }

    #[test]
    fn app_name_uses_the_file_name_without_exe_extension() {
        assert_eq!(
            app_name(r"c:\program files\voice bridge\dictation.exe"),
            "dictation"
        );
    }

    #[test]
    fn app_name_keeps_unicode_names_without_an_executable_suffix() {
        assert_eq!(app_name(r"c:\apps\😀ab"), "😀ab");
    }

    #[test]
    fn rules_match_normalized_app_keys_and_the_global_flag() {
        let rules = Rules {
            until_reboot: false,
            apps: vec![app_key(r"C:\Apps\Speech.exe")],
        };
        assert_eq!(rules.app_count(), 1);
        assert!(rules.ignores_key(r"c:/apps/SPEECH.EXE"));
        assert!(!rules.ignores_key(r"C:\Apps\Other.exe"));

        let global = Rules {
            until_reboot: true,
            ..Rules::default()
        };
        assert_eq!(global.app_count(), 0);
        assert!(global.ignores_key(r"C:\Apps\Other.exe"));
    }

    #[test]
    fn suppressor_blocks_only_new_hotkey_parts_and_tracks_their_release() {
        let global = Rules {
            until_reboot: true,
            ..Rules::default()
        };
        let mut suppressor = Suppressor::default();
        let mut foreground_checks = 0;
        let key = Input::Key(0xA3);

        assert!(suppressor.intercept(key, true, true, true, &global, || {
            foreground_checks += 1;
            true
        }));
        assert_eq!(foreground_checks, 0, "global rule needs no process lookup");
        assert!(
            suppressor.intercept(key, true, true, true, &Rules::default(), || {
                panic!("auto-repeat uses the existing suppression")
            })
        );
        assert!(
            suppressor.intercept(key, false, false, true, &Rules::default(), || {
                panic!("release uses the existing suppression")
            })
        );
        assert!(
            !suppressor.intercept(key, false, true, true, &Rules::default(), || false),
            "release clears the suppression"
        );

        let apps = Rules {
            apps: vec![app_key(r"C:\Apps\Speech.exe")],
            ..Rules::default()
        };
        assert!(suppressor.intercept(key, true, true, true, &apps, || true));
        assert!(suppressor.intercept(
            Input::Key(0xA3),
            false,
            true,
            true,
            &Rules::default(),
            || false
        ));
        assert!(!suppressor.intercept(key, true, false, true, &global, || false));
        assert!(!suppressor.intercept(key, true, true, false, &apps, || {
            panic!("unrelated input does not inspect the foreground process")
        }));

        assert!(suppressor.intercept(Input::WheelUp, true, true, true, &global, || false));
        assert!(!suppressor.intercept(
            Input::WheelUp,
            false,
            true,
            true,
            &Rules::default(),
            || false
        ));
        assert!(!suppressor.intercept(
            Input::Mouse(MouseButton::X1),
            true,
            true,
            false,
            &Rules::default(),
            || false
        ));
    }

    #[test]
    fn volatile_flag_round_trips_on_an_isolated_test_key() {
        let path = format!(r"Software\VoiceBridgeIgnoreTest-{}", std::process::id());
        let cleanup = TestKey(wide(&path));
        let value = "IgnoreHotkeyTest";

        assert!(!read_flag_at(&path, value));
        set_flag_at(&path, value, true).unwrap();
        assert!(read_flag_at(&path, value));
        set_flag_at(&path, value, false).unwrap();
        assert!(!read_flag_at(&path, value));
        drop(cleanup);
    }

    #[test]
    fn catalog_parses_display_icon_and_keeps_the_highest_priority_name() {
        assert_eq!(
            parse_display_icon(r#""C:\Program Files\Speech\speech.exe",0"#),
            Some(r"C:\Program Files\Speech\speech.exe".to_string())
        );
        assert_eq!(
            parse_display_icon(r"C:\Tools\speech.exe,-1"),
            Some(r"C:\Tools\speech.exe".to_string())
        );

        let mut catalog = Catalog::default();
        catalog.insert("Running name", r"C:\Apps\voice.exe", Source::Running);
        catalog.insert("Installed name", r"c:/apps/VOICE.EXE", Source::Uninstall);
        catalog.insert("Start Menu name", r"C:\Apps\voice.exe", Source::Shortcut);
        let programs = catalog.finish();
        assert_eq!(
            programs,
            [Program {
                name: "Start Menu name".to_string(),
                key: app_key(r"C:\Apps\voice.exe"),
            }]
        );
    }
}
