//! Подключение `onnxruntime.dll` во время работы и создание сессий.
//!
//! Загружаем библиотеку сами, а не через `ort/load-dynamic`: тот тянет `libloading`,
//! который на этой машине (windows-gnu без `as`) не собирается.

use std::ffi::{CStr, c_void};
use std::fs;
use std::os::windows::ffi::OsStrExt;
use std::path::Path;
use std::sync::{Mutex, OnceLock, PoisonError};

use ort::environment::Environment;
use ort::ep;
use ort::session::Session;
use ort::sys::{ORT_API_VERSION, OrtApiBase};

use super::{Error, Result, model_error};
use crate::lang::tr;

type GetApiBase = unsafe extern "system" fn() -> *const OrtApiBase;

const LOAD_WITH_ALTERED_SEARCH_PATH: u32 = 0x8;

#[link(name = "kernel32")]
unsafe extern "system" {
    fn LoadLibraryExW(name: *const u16, file: *mut c_void, flags: u32) -> *mut c_void;
    fn GetProcAddress(module: *mut c_void, name: *const u8) -> Option<GetApiBase>;
}

static ENVIRONMENT: OnceLock<Environment> = OnceLock::new();
static INIT: Mutex<()> = Mutex::new(());

/// Загружает ONNX Runtime из `dll` (путь должен быть абсолютным: в System32 лежит
/// своя старая копия). Повторные вызовы после успешного ничего не делают.
pub fn init_runtime(dll: &Path) -> Result<()> {
    let _guard = INIT.lock().unwrap_or_else(PoisonError::into_inner);
    if ENVIRONMENT.get().is_some() {
        return Ok(());
    }
    let failed = |why: &str| {
        Error::new(format!(
            "{why}: {}. {}",
            dll.display(),
            tr("Запустите setup.ps1", "Run setup.ps1")
        ))
    };
    if !dll.is_absolute() || !dll.is_file() {
        return Err(failed(tr(
            "не найдена библиотека распознавания",
            "recognition library not found",
        )));
    }

    let wide: Vec<u16> = dll.as_os_str().encode_wide().chain([0]).collect();
    // SAFETY: `wide` — строка с нулём на конце; библиотека не выгружается до выхода.
    let api = unsafe {
        let module = LoadLibraryExW(
            wide.as_ptr(),
            std::ptr::null_mut(),
            LOAD_WITH_ALTERED_SEARCH_PATH,
        );
        if module.is_null() {
            return Err(failed(tr(
                "не загружается библиотека распознавания",
                "cannot load the recognition library",
            )));
        }
        let name: &CStr = c"OrtGetApiBase";
        let get_api_base = GetProcAddress(module, name.as_ptr().cast())
            .ok_or_else(|| failed(tr("это не ONNX Runtime", "this is not ONNX Runtime")))?;
        let base = get_api_base();
        if base.is_null() {
            return Err(failed(tr(
                "это не ONNX Runtime",
                "this is not ONNX Runtime",
            )));
        }
        let api = ((*base).GetApi)(ORT_API_VERSION);
        if api.is_null() {
            return Err(failed(tr(
                "слишком старая библиотека распознавания",
                "the recognition library is too old",
            )));
        }
        (*api).clone()
    };
    ort::set_api(api);

    let environment = ort::init()
        .with_telemetry(false)
        .build()
        .map_err(model_error)?;
    let _ = ENVIRONMENT.set(environment);
    Ok(())
}

pub(super) fn load_session(path: &Path) -> Result<Session> {
    let environment = ENVIRONMENT.get().ok_or_else(|| {
        Error::new(tr(
            "библиотека распознавания не загружена",
            "the recognition library is not loaded",
        ))
    })?;
    let bytes = fs::read(path).map_err(|e| {
        Error::new(format!(
            "{} {}: {e}",
            tr("не прочитан файл", "cannot read file"),
            path.display()
        ))
    })?;
    // без арены и шаблона памяти она возвращается системе при выгрузке модели
    let cpu = ep::CPU::default().with_arena_allocator(false).build();
    Session::builder(environment)
        .map_err(model_error)?
        .with_execution_providers([cpu])
        .map_err(model_error)?
        .with_memory_pattern(false)
        .map_err(model_error)?
        // потоки не крутятся вхолостую в ожидании следующей фразы
        .with_config_entry("session.intra_op.allow_spinning", "0")
        .map_err(model_error)?
        .commit_from_memory(&bytes)
        .map_err(|e| {
            Error::new(format!(
                "{} {}: {e}",
                tr("не загружается модель", "cannot load model"),
                path.display()
            ))
        })
}
