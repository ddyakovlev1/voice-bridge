//! Значок в трее и его меню.

mod apps;
mod menu;
mod window;

use std::ptr::null_mut;
use std::time::Duration;

use windows_sys::Win32::Foundation::{HWND, LPARAM, RECT};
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
/// Значок выбран с клавиатуры (Win+B → Enter или Пробел): `NIN_SELECT | NINF_KEY`.
const NIN_KEYSELECT: u32 = NIN_SELECT | 1;
/// Щелчок по значку, пришедший столько после закрытия меню этим же щелчком, меню не открывает.
pub const REOPEN_GUARD_MS: u64 = 500;

#[derive(Debug, Clone, PartialEq, Eq)]
pub enum TrayCommand {
    ChangeHotkey,
    /// Назначить клавишу, открывающую меню.
    ChangeMenuHotkey,
    ToggleAutostart,
    ToggleIgnoreHotkey,
    OpenIgnoredApps,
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
            | TrayCommand::ToggleIgnoreHotkey
            | TrayCommand::SetLanguage(_) => true,
            TrayCommand::ChangeHotkey
            | TrayCommand::ChangeMenuHotkey
            | TrayCommand::OpenIgnoredApps
            | TrayCommand::Exit => false,
        }
    }

    /// Команда переключает состояние и должна срабатывать даже у уже отмеченного пункта.
    pub fn is_toggle(&self) -> bool {
        matches!(
            self,
            TrayCommand::ToggleAutostart | TrayCommand::ToggleIgnoreHotkey
        )
    }
}

/// Откуда открыто меню.
#[derive(Clone, Copy)]
pub enum MenuOrigin {
    /// У курсора, как системное контекстное меню.
    Pointer,
    /// У значка в трее (прямоугольник значка на экране); способ открытия передаётся отдельно.
    Icon(RECT),
}

/// Что сделали со значком (протокол `NOTIFYICON_VERSION_4`).
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum IconEvent {
    /// Щелчок левой или правой кнопкой: меню у курсора.
    Click,
    /// Enter/Пробел (Win+B), Shift+F10 или Apps: меню у значка.
    Keyboard,
}

#[derive(Default)]
pub(crate) struct IconEvents {
    right_button_up: bool,
}

impl IconEvents {
    pub(crate) fn read(&mut self, lparam: LPARAM) -> Option<IconEvent> {
        let event = (lparam as u32) & 0xFFFF;
        if event == WM_RBUTTONUP {
            self.right_button_up = true;
            return None;
        }

        let followed_right_button = std::mem::take(&mut self.right_button_up);
        if event == WM_CONTEXTMENU && followed_right_button {
            return Some(IconEvent::Click);
        }

        icon_event(lparam)
    }
}

/// Разбирает отдельное уведомление значка по младшему слову `lParam`.
/// `WM_CONTEXTMENU` без предшествующего `WM_RBUTTONUP` считается клавиатурным.
pub fn icon_event(lparam: LPARAM) -> Option<IconEvent> {
    match (lparam as u32) & 0xFFFF {
        NIN_SELECT => Some(IconEvent::Click),
        NIN_KEYSELECT | WM_CONTEXTMENU => Some(IconEvent::Keyboard),
        _ => None,
    }
}

/// Левый верхний угол меню размера `size` у значка `icon`: со стороны рабочей области,
/// где панель задач. `None`, если прямоугольник значка внутри рабочей области (скрытые
/// значки — вызывающая сторона ставит меню у курсора).
pub fn menu_position(icon: RECT, work: RECT, size: (i32, i32)) -> Option<(i32, i32)> {
    if icon.left >= work.left
        && icon.top >= work.top
        && icon.right <= work.right
        && icon.bottom <= work.bottom
    {
        None
    } else {
        Some(menu_position_at_icon(icon, work, size))
    }
}

fn menu_position_at_icon(icon: RECT, work: RECT, size: (i32, i32)) -> (i32, i32) {
    let (width, height) = size;
    let fit_x = |x: i32| x.min(work.right - width).max(work.left);
    let fit_y = |y: i32| y.min(work.bottom - height).max(work.top);
    if icon.top >= work.bottom {
        (fit_x(icon.left), fit_y(work.bottom - height))
    } else if icon.bottom <= work.top {
        (fit_x(icon.left), fit_y(work.top))
    } else if icon.right <= work.left {
        (fit_x(work.left), fit_y(icon.top))
    } else if icon.left >= work.right {
        (fit_x(work.right - width), fit_y(icon.top))
    } else if icon.top - height >= work.top {
        (fit_x(icon.left), icon.top - height)
    } else {
        (fit_x(icon.left), fit_y(icon.bottom))
    }
}

/// Щелчок по значку — тот самый, что закрыл меню (щелчок мимо меню пришёлся на значок
/// и не позже [`REOPEN_GUARD_MS`]): меню снова не открывается.
pub fn reopen_is_ignored(
    closed_by_click_at: (i32, i32),
    since_close: Duration,
    icon: RECT,
) -> bool {
    let (x, y) = closed_by_click_at;
    since_close <= Duration::from_millis(REOPEN_GUARD_MS)
        && x >= icon.left
        && x < icon.right
        && y >= icon.top
        && y < icon.bottom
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
    pub ignore_until_reboot: bool,
    pub ignored_apps: usize,
}

fn copy_into(target: &mut [u16], text: &str) {
    let (room, mut length) = (target.len() - 1, 0);
    for (slot, unit) in target.iter_mut().zip(text.encode_utf16().take(room)) {
        *slot = unit;
        length += 1;
    }
    target[length] = 0;
}

/// Значок трея: свой (`CreateIconIndirect`, освобождается) или общий системный.
struct IconHandle {
    handle: HICON,
    owned: bool,
}

impl IconHandle {
    /// Значок из холста; не удалось создать — общий значок приложения системы.
    fn new(size: usize, glyph: Color) -> IconHandle {
        match make_icon(size, glyph) {
            Some(handle) => IconHandle {
                handle,
                owned: true,
            },
            None => IconHandle {
                // SAFETY: общий системный значок, освобождать его не нужно.
                handle: unsafe { LoadIconW(null_mut(), IDI_APPLICATION) },
                owned: false,
            },
        }
    }
}

impl Drop for IconHandle {
    fn drop(&mut self) {
        if self.owned {
            // SAFETY: значок создан `CreateIconIndirect` и больше не используется.
            unsafe { DestroyIcon(self.handle) };
        }
    }
}

/// Значок из холста: графитовая плитка и микрофон `glyph` на нужный размер. `None`, если
/// система не создала битовые карты или сам значок; созданные при этом объекты освобождены.
fn make_icon(size: usize, glyph: Color) -> Option<HICON> {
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
        if image.is_null() || bits.is_null() {
            if !image.is_null() {
                DeleteObject(image);
            }
            return None;
        }
        std::ptr::copy_nonoverlapping(canvas.pixels.as_ptr(), bits.cast::<u32>(), size * size);
        let zeros = vec![0u8; size * size.div_ceil(16) * 2];
        let mask = CreateBitmap(size as i32, size as i32, 1, 1, zeros.as_ptr().cast());
        let icon = if mask.is_null() {
            null_mut()
        } else {
            let icon_info = ICONINFO {
                fIcon: 1,
                xHotspot: 0,
                yHotspot: 0,
                hbmMask: mask,
                hbmColor: image,
            };
            CreateIconIndirect(&icon_info)
        };
        DeleteObject(image);
        if !mask.is_null() {
            DeleteObject(mask);
        }
        (!icon.is_null()).then_some(icon)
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

/// Окно выбора программ для игнорирования нажатий.
pub fn pick_ignored_apps(programs: &[crate::ignore::Program], selected: &[String]) -> Vec<String> {
    apps::pick_ignored_apps(programs, selected)
}

/// Окно выбора программ без Win32 — для скриншотов и тестов.
pub fn ignore_apps_preview(
    programs: &[crate::ignore::Program],
    selected: &[String],
    hover: Option<usize>,
    first: usize,
    dpi: i32,
) -> Canvas {
    apps::preview(programs, selected, hover, first, dpi)
}

pub struct Tray {
    window: HWND,
    normal: IconHandle,
    broken: IconHandle,
    error: bool,
}

impl Tray {
    pub fn new(window: HWND) -> Tray {
        // SAFETY: простой запрос разрешения системы.
        let size = icon_size_for_dpi(unsafe { GetDpiForSystem() });
        let tray = Tray {
            window,
            normal: IconHandle::new(size, theme::ACCENT),
            broken: IconHandle::new(size, theme::DANGER),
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
        // с версией 4 подсказка без NIF_SHOWTIP не показывается
        data.uFlags = NIF_MESSAGE | NIF_ICON | NIF_TIP | NIF_SHOWTIP;
        data.uCallbackMessage = WM_TRAY;
        data.hIcon = if self.error {
            self.broken.handle
        } else {
            self.normal.handle
        };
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
        // только с версией 4 оболочка сообщает о выборе значка с клавиатуры
        let mut data = self.data();
        data.Anonymous.uVersion = NOTIFYICON_VERSION_4;
        // SAFETY: структура заполнена.
        unsafe { Shell_NotifyIconW(NIM_SETVERSION, &data) };
    }

    /// Прямоугольник значка на экране; `None`, если оболочка его не знает.
    pub fn icon_rect(&self) -> Option<RECT> {
        // SAFETY: структура из чисел, нули допустимы.
        let mut id: NOTIFYICONIDENTIFIER = unsafe { std::mem::zeroed() };
        id.cbSize = size_of::<NOTIFYICONIDENTIFIER>() as u32;
        id.hWnd = self.window;
        id.uID = ICON_ID;
        let mut rect = RECT {
            left: 0,
            top: 0,
            right: 0,
            bottom: 0,
        };
        // SAFETY: обе структуры своего размера.
        let result = unsafe { Shell_NotifyIconGetRect(&id, &mut rect) };
        (result >= 0 && rect.right > rect.left && rect.bottom > rect.top).then_some(rect)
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
    from_keyboard: bool,
    apply: &mut dyn FnMut(TrayCommand) -> MenuState,
) -> MenuOutcome {
    window::run(window, state, origin, from_keyboard, apply)
}

/// Закрывает открытое меню извне (повторное нажатие клавиши меню). Меню не открыто — ничего.
pub fn close_open_menu() {
    window::close_open();
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::time::Duration;

    #[test]
    fn tray_icons_are_created_at_every_size_and_released_on_drop() {
        for size in ICON_SIZES {
            let icon = make_icon(size, theme::ACCENT).expect("значок создан");
            // SAFETY: значок только что создан и больше не нужен.
            assert_ne!(unsafe { DestroyIcon(icon) }, 0, "размер {size}");
        }
        let handle = IconHandle::new(16, theme::DANGER);
        assert!(handle.owned && !handle.handle.is_null());
    }

    #[test]
    fn settings_keep_menu_open_and_key_capture_or_exit_close_it() {
        for command in [
            TrayCommand::SetMicrophone(None),
            TrayCommand::SetMicrophone(Some("Гарнитура".into())),
            TrayCommand::SetMemoryMode(MemoryMode::UnloadIdle),
            TrayCommand::ToggleAutostart,
            TrayCommand::ToggleIgnoreHotkey,
            TrayCommand::SetLanguage(Language::En),
        ] {
            assert!(command.keeps_menu_open(), "{command:?}");
        }
        for command in [
            TrayCommand::ChangeHotkey,
            TrayCommand::ChangeMenuHotkey,
            TrayCommand::OpenIgnoredApps,
            TrayCommand::Exit,
        ] {
            assert!(!command.keeps_menu_open(), "{command:?}");
        }
        assert!(TrayCommand::ToggleAutostart.is_toggle());
        assert!(TrayCommand::ToggleIgnoreHotkey.is_toggle());
        assert!(!TrayCommand::OpenIgnoredApps.is_toggle());
    }

    fn rect(left: i32, top: i32, right: i32, bottom: i32) -> RECT {
        RECT {
            left,
            top,
            right,
            bottom,
        }
    }

    const SIZE: (i32, i32) = (240, 300);

    #[test]
    fn menu_sits_by_the_icon_on_the_side_of_the_work_area() {
        // панель задач снизу: над значком, левым краем у значка
        let work = rect(0, 0, 1920, 1032);
        assert_eq!(
            menu_position(rect(1500, 1040, 1524, 1072), work, SIZE),
            Some((1500, 732))
        );
        // у правого края экрана — не вылезает
        assert_eq!(
            menu_position(rect(1880, 1040, 1904, 1072), work, SIZE),
            Some((1680, 732))
        );
        // сверху: под панелью
        let work = rect(0, 48, 1920, 1080);
        assert_eq!(
            menu_position(rect(1500, 8, 1524, 40), work, SIZE),
            Some((1500, 48))
        );
        // слева: справа от панели, на высоте значка, в пределах экрана
        let work = rect(48, 0, 1920, 1080);
        assert_eq!(
            menu_position(rect(8, 600, 40, 624), work, SIZE),
            Some((48, 600))
        );
        assert_eq!(
            menu_position(rect(8, 1000, 40, 1024), work, SIZE),
            Some((48, 780))
        );
        // справа: левее панели
        let work = rect(0, 0, 1872, 1080);
        assert_eq!(
            menu_position(rect(1880, 600, 1912, 624), work, SIZE),
            Some((1632, 600))
        );
    }

    #[test]
    fn icon_in_the_hidden_icons_window_puts_the_menu_at_the_pointer() {
        // окно скрытых значков стоит над панелью задач — внутри рабочей области
        let work = rect(0, 0, 1920, 1032);
        assert_eq!(menu_position(rect(1400, 900, 1424, 924), work, SIZE), None);
        assert_eq!(menu_position(rect(1400, 100, 1424, 124), work, SIZE), None);
        // значок на панели задач — у значка
        assert!(menu_position(rect(1500, 1040, 1524, 1072), work, SIZE).is_some());
    }

    #[test]
    fn icon_events_of_version_4_are_read_from_the_low_word() {
        // в старшем слове — номер значка
        let with_id = |event: u32| ((ICON_ID << 16) | event) as LPARAM;
        let mut events = IconEvents::default();
        assert_eq!(events.read(with_id(0x400)), Some(IconEvent::Click));
        assert_eq!(events.read(with_id(0x401)), Some(IconEvent::Keyboard));
        // мышиные сообщения приходят и с версией 4 — по ним меню не открывается дважды
        assert_eq!(events.read(with_id(WM_LBUTTONUP)), None);
    }

    #[test]
    fn context_menu_after_right_button_is_a_click_and_without_it_keyboard() {
        let with_id = |event: u32| ((ICON_ID << 16) | event) as LPARAM;
        let mut events = IconEvents::default();
        // правая кнопка мыши: WM_RBUTTONUP, затем WM_CONTEXTMENU — меню у курсора
        assert_eq!(events.read(with_id(WM_RBUTTONUP)), None);
        assert_eq!(events.read(with_id(WM_CONTEXTMENU)), Some(IconEvent::Click));
        // Shift+F10 или Apps на значке: один WM_CONTEXTMENU — как Enter (NIN_KEYSELECT)
        assert_eq!(
            events.read(with_id(WM_CONTEXTMENU)),
            Some(IconEvent::Keyboard)
        );
        // щелчок левой не оставляет следа для следующего WM_CONTEXTMENU
        assert_eq!(events.read(with_id(0x400)), Some(IconEvent::Click));
        assert_eq!(
            events.read(with_id(WM_CONTEXTMENU)),
            Some(IconEvent::Keyboard)
        );
    }

    #[test]
    fn icon_click_right_after_closing_the_menu_by_it_is_ignored() {
        let icon = rect(1700, 1040, 1724, 1072);
        let ms = Duration::from_millis;
        assert!(reopen_is_ignored((1710, 1050), ms(0), icon));
        assert!(reopen_is_ignored((1710, 1050), ms(500), icon));
        assert!(
            !reopen_is_ignored((1710, 1050), ms(501), icon),
            "позже — новое открытие"
        );
        assert!(
            !reopen_is_ignored((1000, 500), ms(100), icon),
            "щёлкнули мимо значка"
        );
        assert!(
            !reopen_is_ignored((1724, 1050), ms(100), icon),
            "правый край не внутри"
        );
    }
}
