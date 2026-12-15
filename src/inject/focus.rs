//! Есть ли куда печатать: спрашиваем у UI Automation, что сейчас в фокусе.
//! Уверенно отказываем только там, где поля точно нет; в остальном печатаем.

use std::ffi::c_void;
use std::ptr::{null, null_mut};
use std::sync::mpsc;
use std::thread;
use std::time::Duration;

use windows_sys::Win32::System::Com::{
    CLSCTX_INPROC_SERVER, COINIT_MULTITHREADED, CoCreateInstance, CoInitializeEx, CoUninitialize,
};
use windows_sys::Win32::UI::WindowsAndMessaging::{GetClassNameW, GetForegroundWindow};
use windows_sys::core::{GUID, HRESULT};

const CLSID_AUTOMATION: GUID = GUID::from_u128(0xff48dba4_60ef_4201_aa87_54103eef594e);
const IID_AUTOMATION: GUID = GUID::from_u128(0x30cbe57d_d9d0_452a_ab13_7ac5ac4825ee);
const VALUE_PATTERN: i32 = 10002;

const EDIT: i32 = 50004;
const DOCUMENT: i32 = 50030;
/// Кнопки, ссылки, списки, деревья, меню и прочее, куда текст не вводят.
const NOT_FOR_TEXT: &[i32] = &[
    50000, 50001, 50002, 50005, 50006, 50007, 50008, 50009, 50010, 50011, 50012, 50013, 50014,
    50015, 50017, 50019, 50023, 50024, 50031, 50037,
];

/// `shell` — впереди рабочий стол или панель задач; `control` — тип элемента
/// в фокусе; `read_only` — что он сам говорит о своём значении.
pub fn accepts_text(shell: bool, control: Option<i32>, read_only: Option<bool>) -> bool {
    match control {
        Some(EDIT) => read_only != Some(true),
        _ if shell => false,
        // страница в браузере без выбранного поля — документ только для чтения
        Some(DOCUMENT) => read_only != Some(true),
        Some(other) => !NOT_FOR_TEXT.contains(&other),
        None => true,
    }
}

/// Указатель на объект COM; освобождается сам.
struct Com(*mut c_void);

impl Com {
    /// Метод номер `index` таблицы виртуальных функций.
    ///
    /// # Safety
    /// `F` должен совпадать с сигнатурой этого метода у интерфейса объекта.
    unsafe fn method<F: Copy>(&self, index: usize) -> F {
        // SAFETY: объект жив; первое поле объекта COM — указатель на таблицу.
        unsafe {
            let table = *self.0.cast::<*const *const c_void>();
            std::mem::transmute_copy(&*table.add(index))
        }
    }
}

impl Drop for Com {
    fn drop(&mut self) {
        // SAFETY: метод 2 любого интерфейса — Release.
        unsafe {
            let release: unsafe extern "system" fn(*mut c_void) -> u32 = self.method(2);
            release(self.0);
        }
    }
}

type Get<T> = unsafe extern "system" fn(*mut c_void, *mut T) -> HRESULT;

/// Тип элемента в фокусе и признак «только для чтения».
///
/// # Safety
/// COM на этой нити уже запущен.
unsafe fn focused() -> (Option<i32>, Option<bool>) {
    // SAFETY: номера методов и сигнатуры — из UIAutomationClient.h; выходные
    // указатели действительны, каждый полученный объект освобождается в `Com`.
    unsafe {
        let mut raw = null_mut();
        if CoCreateInstance(
            &CLSID_AUTOMATION,
            null_mut(),
            CLSCTX_INPROC_SERVER,
            &IID_AUTOMATION,
            &mut raw,
        ) < 0
        {
            return (None, None);
        }
        let automation = Com(raw);
        // IUIAutomation::GetFocusedElement
        let get_focused: Get<*mut c_void> = automation.method(8);
        let mut element = null_mut();
        if get_focused(automation.0, &mut element) < 0 || element.is_null() {
            return (None, None);
        }
        let element = Com(element);
        // IUIAutomationElement::get_CurrentControlType
        let get_type: Get<i32> = element.method(21);
        let mut control = 0;
        if get_type(element.0, &mut control) < 0 {
            return (None, None);
        }
        // IUIAutomationElement::GetCurrentPattern
        let get_pattern: unsafe extern "system" fn(*mut c_void, i32, *mut *mut c_void) -> HRESULT =
            element.method(16);
        let mut pattern = null_mut();
        if get_pattern(element.0, VALUE_PATTERN, &mut pattern) < 0 || pattern.is_null() {
            return (Some(control), None);
        }
        let pattern = Com(pattern);
        // IUIAutomationValuePattern::get_CurrentIsReadOnly
        let get_read_only: Get<i32> = pattern.method(5);
        let mut read_only = 0;
        let ok = get_read_only(pattern.0, &mut read_only) >= 0;
        (Some(control), ok.then_some(read_only != 0))
    }
}

fn shell_in_front() -> bool {
    let mut name = [0u16; 64];
    // SAFETY: буфер своей длины; пустое окно даст длину 0.
    let length = unsafe { GetClassNameW(GetForegroundWindow(), name.as_mut_ptr(), 64) };
    let name = String::from_utf16_lossy(&name[..length.max(0) as usize]);
    matches!(
        name.as_str(),
        "" | "Progman" | "WorkerW" | "Shell_TrayWnd" | "Shell_SecondaryTrayWnd"
    )
}

/// Сколько ждём ответа UI Automation, прежде чем решить «печатаем».
const PROBE_TIMEOUT: Duration = Duration::from_secs(1);

/// Выполняет `probe` в отдельной нити; не дождались за `timeout` — `on_timeout`.
/// Зависшая нить остаётся доживать своё, рабочая нить не стоит.
fn run_with_timeout<T: Send + 'static>(
    timeout: Duration,
    on_timeout: T,
    probe: impl FnOnce() -> T + Send + 'static,
) -> T {
    let (sender, receiver) = mpsc::channel();
    thread::spawn(move || {
        let _ = sender.send(probe());
    });
    receiver.recv_timeout(timeout).unwrap_or(on_timeout)
}

/// Звать не из нити, которая крутит окна программы: ответ может идти от них же.
/// Окно не ответило за секунду — считаем, что печатать можно.
pub fn has_text_target() -> bool {
    run_with_timeout(PROBE_TIMEOUT, true, probe_text_target)
}

fn probe_text_target() -> bool {
    // SAFETY: запуск и остановка COM парные; все объекты умирают внутри `focused`.
    let (control, read_only) = unsafe {
        let started = CoInitializeEx(null(), COINIT_MULTITHREADED as u32);
        let answer = focused();
        if started >= 0 {
            CoUninitialize();
        }
        answer
    };
    accepts_text(shell_in_front(), control, read_only)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn hung_probe_gives_the_fallback_without_waiting_for_it() {
        let started = std::time::Instant::now();
        let answer = run_with_timeout(Duration::from_millis(50), "fallback", || {
            thread::sleep(Duration::from_secs(5));
            "late"
        });
        assert_eq!(answer, "fallback");
        assert!(started.elapsed() < Duration::from_secs(2));
        assert_eq!(
            run_with_timeout(Duration::from_secs(1), "fallback", || "fast"),
            "fast"
        );
    }
}
