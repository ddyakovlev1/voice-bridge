#![cfg_attr(windows, windows_subsystem = "windows")]

use std::env;
use std::ffi::OsString;
use std::path::Path;
use std::process::ExitCode;

use voice_bridge::config::Settings;
use voice_bridge::lang::{self, tr};
use voice_bridge::{app, asr, cleanup};

const USAGE: (&str, &str) = (
    "Использование: voice-bridge.exe [--transcribe <файл.wav>]",
    "Usage: voice-bridge.exe [--transcribe <file.wav>]",
);

/// У программы без консоли вывод пропадает, пока она не подключится к консоли
/// запустившего. Перенаправленный вывод при этом остаётся перенаправленным.
fn attach_console() {
    const ATTACH_PARENT_PROCESS: u32 = u32::MAX;
    #[link(name = "kernel32")]
    unsafe extern "system" {
        fn AttachConsole(process_id: u32) -> i32;
    }
    // SAFETY: вызов без указателей; неудача (нет консоли) безвредна.
    unsafe { AttachConsole(ATTACH_PARENT_PROCESS) };
}

fn transcribe(wav: &Path) -> Result<String, String> {
    // все пути — от exe, не от текущего каталога
    let exe = env::current_exe().map_err(|e| {
        format!(
            "{}: {e}",
            tr("не определён путь программы", "program path not found")
        )
    })?;
    let home = exe.parent().ok_or(tr(
        "не определена папка программы",
        "program folder not found",
    ))?;
    let samples = asr::wav::read_16k(wav).map_err(|e| e.to_string())?;
    asr::init_runtime(&home.join("onnxruntime.dll")).map_err(|e| e.to_string())?;
    let mut engine = asr::Engine::load(&home.join("model")).map_err(|e| e.to_string())?;
    let text = engine.transcribe(&samples).map_err(|e| e.to_string())?;
    Ok(cleanup::clean(&text))
}

/// `println!` паникует, если выводить некуда, поэтому пишем и игнорируем неудачу.
fn print(mut to: impl std::io::Write, line: &str) {
    let _ = writeln!(to, "{line}");
}

fn main() -> ExitCode {
    let args: Vec<OsString> = env::args_os().skip(1).collect();
    if args.is_empty() {
        return app::run();
    }
    attach_console();
    // язык — из настроек рядом с exe, как у программы в трее
    if let Some(home) = env::current_exe()
        .ok()
        .and_then(|exe| exe.parent().map(Path::to_path_buf))
    {
        lang::set(Settings::load(&home.join("settings.json")).language);
    }
    let usage = tr(USAGE.0, USAGE.1);
    let [command, wav] = args.as_slice() else {
        print(std::io::stderr(), usage);
        return ExitCode::from(2);
    };
    if command != "--transcribe" {
        print(std::io::stderr(), usage);
        return ExitCode::from(2);
    }
    match transcribe(Path::new(wav)) {
        Ok(text) => {
            print(std::io::stdout(), &text);
            ExitCode::SUCCESS
        }
        Err(message) => {
            print(
                std::io::stderr(),
                &format!("{}: {message}", tr("Ошибка", "Error")),
            );
            ExitCode::FAILURE
        }
    }
}
