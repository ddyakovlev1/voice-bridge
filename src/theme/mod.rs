//! Токены Apricot · Black Oranje: единственное место, где живут цвета, размеры и времена.
//! Имена и значения — из `styles/black-oranje/tokens/tokens.json`.

mod canvas;

pub use canvas::{Canvas, Rect, TextStyle, measure_text};

use windows_sys::Win32::UI::WindowsAndMessaging::{
    SPI_GETCLIENTAREAANIMATION, SystemParametersInfoW,
};

/// Цвет с прозрачностью, 0–255.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct Color {
    pub r: u8,
    pub g: u8,
    pub b: u8,
    pub a: u8,
}

impl Color {
    pub const fn rgb(r: u8, g: u8, b: u8) -> Color {
        Color { r, g, b, a: 255 }
    }

    pub const fn rgba(r: u8, g: u8, b: u8, a: u8) -> Color {
        Color { r, g, b, a }
    }

    /// Тот же цвет, прозрачность умножена на `factor` (0..=1).
    pub fn faded(self, factor: f32) -> Color {
        Color {
            a: (f32::from(self.a) * factor.clamp(0.0, 1.0)).round() as u8,
            ..self
        }
    }

    /// Смесь двух цветов: 0 — `self`, 1 — `other`.
    pub fn mix(self, other: Color, t: f32) -> Color {
        let t = t.clamp(0.0, 1.0);
        let lerp = |a: u8, b: u8| (f32::from(a) + (f32::from(b) - f32::from(a)) * t).round() as u8;
        Color {
            r: lerp(self.r, other.r),
            g: lerp(self.g, other.g),
            b: lerp(self.b, other.b),
            a: lerp(self.a, other.a),
        }
    }
}

// Цвета (только тёмная тема)
pub const BG: Color = Color::rgb(0x0f, 0x0f, 0x10);
pub const SURFACE: Color = Color::rgb(0x1c, 0x1c, 0x1e);
pub const SURFACE_2: Color = Color::rgb(0x2c, 0x2c, 0x2e);
pub const SURFACE_3: Color = Color::rgb(0x3a, 0x3a, 0x3c);
pub const LINE: Color = Color::rgb(0x38, 0x38, 0x3a);
pub const CONTROL_BORDER: Color = Color::rgb(0x8a, 0x8a, 0x8e);
pub const TRACK_OFF: Color = Color::rgb(0x48, 0x48, 0x4c);
pub const KNOB: Color = Color::rgb(0xff, 0xff, 0xff);
pub const INK: Color = Color::rgb(0xf5, 0xf5, 0xf7);
pub const INK_2: Color = Color::rgb(0xa1, 0xa1, 0xa6);
pub const INK_3: Color = Color::rgb(0x8a, 0x8a, 0x8e);
pub const ACCENT: Color = Color::rgb(0xff, 0x7a, 0x1a);
pub const ACCENT_HOVER: Color = Color::rgb(0xff, 0x8c, 0x3a);
pub const ACCENT_FILL: Color = Color::rgb(0xc4, 0x50, 0x0a);
pub const ACCENT_FILL_HOVER: Color = Color::rgb(0xa8, 0x42, 0x0a);
pub const ON_ACCENT: Color = Color::rgb(0xff, 0xff, 0xff);
pub const ACCENT_TEXT: Color = Color::rgb(0xff, 0x9a, 0x4d);
pub const ACCENT_SOFT: Color = Color::rgb(0x3a, 0x24, 0x14);
/// rgba(255, 122, 26, 0.55)
pub const FOCUS_RING: Color = Color::rgba(0xff, 0x7a, 0x1a, 140);
pub const DANGER: Color = Color::rgb(0xff, 0x6b, 0x61);
pub const SUCCESS: Color = Color::rgb(0x3d, 0xd1, 0x6a);
pub const WARNING: Color = Color::rgb(0xff, 0xcc, 0x33);

// Отступы и скругления, px при 96 DPI
pub const SPACE_1: i32 = 4;
pub const SPACE_2: i32 = 8;
pub const SPACE_3: i32 = 12;
pub const SPACE_4: i32 = 16;
pub const SPACE_6: i32 = 24;
pub const SPACE_8: i32 = 32;
pub const SPACE_ICON_GAP: i32 = 10;
pub const RADIUS_SM: i32 = 6;
pub const RADIUS_MD: i32 = 10;
pub const RADIUS_LG: i32 = 14;
pub const RADIUS_XL: i32 = 20;
pub const RADIUS_FULL: i32 = 999;

// Длительности, мс
pub const DURATION_HOVER: u32 = 140;
pub const DURATION_CHECK: u32 = 150;
pub const DURATION_TRACK: u32 = 200;
pub const DURATION_SWITCH: u32 = 220;
pub const DURATION_APPEAR: u32 = 320;
pub const DURATION_FLIP: u32 = 380;
pub const DURATION_SPIN: u32 = 750;

// Кривые: cubic-bezier(x1, y1, x2, y2)
pub const EASE_OUT: [f32; 4] = [0.5, 1.0, 0.89, 1.0];
pub const EASE_IN_OUT: [f32; 4] = [0.65, 0.0, 0.35, 1.0];
pub const EASE_SWITCH: [f32; 4] = [0.3, 0.7, 0.4, 1.0];

/// Толщина линии иконок Lucide на сетке 24×24.
pub const ICON_STROKE: f32 = 1.75;
/// Размеры иконок: в кнопках, в строках и меню, в пустых состояниях.
pub const ICON_SIZE_BUTTON: i32 = 16;
pub const ICON_SIZE_ROW: i32 = 20;
pub const ICON_SIZE_EMPTY: i32 = 24;

// Шрифты
pub const FONT_SANS: &str = "Segoe UI Variable Text";
pub const FONT_SANS_FALLBACK: &str = "Segoe UI";
pub const FONT_MONO: &str = "Cascadia Code";
pub const FONT_MONO_FALLBACK: &str = "Consolas";
/// callout: подписи пунктов меню и индикатора
pub const FONT_SIZE_CALLOUT: i32 = 13;
/// caption: подсказки справа
pub const FONT_SIZE_CAPTION: i32 = 12;

/// Тень shadow-md: `0 4px 16px rgba(0,0,0,.5)` и кольцо `0 0 0 .5px rgba(255,255,255,.06)`.
pub const SHADOW_OFFSET_Y: i32 = 4;
pub const SHADOW_BLUR: i32 = 16;
pub const SHADOW_COLOR: Color = Color::rgba(0, 0, 0, 128);
pub const SHADOW_RING: Color = Color::rgba(255, 255, 255, 15);

// Размеры компонентов, px при 96 DPI
/// ContextMenu: высота пункта, колонка под отметку (справа), наименьшая ширина.
pub const MENU_ITEM_HEIGHT: i32 = 30;
pub const MENU_MARK_COLUMN: i32 = 16;
pub const MENU_MIN_WIDTH: i32 = 220;
/// Колонка порядкового номера пункта: вмещает две цифры подписи-подсказки.
pub const MENU_NUMBER_COLUMN: i32 = 16;
/// Стрелка подменю слева от номера: путь шеврона `m15 18-6-6 6-6` занимает на сетке значка 24×24
/// только x 9–15, по этим краям «чернил» (а не по границам значка) выравниваются зазоры.
pub const MENU_ARROW_GRID: i32 = 24;
pub const MENU_ARROW_INK_LEFT: i32 = 9;
pub const MENU_ARROW_INK_RIGHT: i32 = 15;
/// Индикатор: высота пилюли и её наименьшая ширина.
pub const PILL_HEIGHT: i32 = 44;
pub const PILL_MIN_WIDTH: i32 = 220;
/// Плашка клавиши в захвате.
pub const KEYCAP_HEIGHT: i32 = 26;
/// Скругление плитки значка приложения — 22% стороны.
pub const APP_ICON_RADIUS_PERCENT: f32 = 22.0;
/// Знак на плитке занимает 58% стороны; на мелких размерах крупнее и с линией не тоньше
/// полутора пикселей, иначе знак расплывается: (размер плитки не больше, доля знака %, линия px).
/// Линия — толщина 2 на сетке 24 (на 16 px 2,5), пересчитанная в пиксели, но не меньше нижнего предела.
pub const APP_ICON_GLYPH_PERCENT: f32 = 58.0;
pub const APP_ICON_SMALL_SIZES: [(usize, f32, f32); 3] =
    [(16, 82.0, 1.5), (20, 74.0, 1.5), (24, 70.0, 1.6)];
/// Линия знака на плитке: 2 на сетке 24, на 16 px — 2,5.
pub const APP_ICON_STROKE: f32 = 2.0;
pub const APP_ICON_STROKE_SMALL: f32 = 2.5;

/// Кубическая кривая Безье как функция времени: `t` и результат — от 0 до 1.
pub fn cubic_bezier(curve: [f32; 4], t: f32) -> f32 {
    let [x1, y1, x2, y2] = curve;
    let t = t.clamp(0.0, 1.0);
    let at = |a: f32, b: f32, s: f32| {
        let u = 1.0 - s;
        3.0 * u * u * s * a + 3.0 * u * s * s * b + s * s * s
    };
    // по времени x находим параметр кривой делением пополам
    let (mut low, mut high) = (0.0f32, 1.0f32);
    for _ in 0..32 {
        let mid = (low + high) / 2.0;
        if at(x1, x2, mid) < t {
            low = mid;
        } else {
            high = mid;
        }
    }
    at(y1, y2, (low + high) / 2.0)
}

pub fn ease_out(t: f32) -> f32 {
    cubic_bezier(EASE_OUT, t)
}

pub fn ease_in_out(t: f32) -> f32 {
    cubic_bezier(EASE_IN_OUT, t)
}

/// Включены ли в Windows анимации (параметр «показывать анимации»).
pub fn animations_enabled() -> bool {
    let mut enabled: i32 = 1;
    // SAFETY: выходное значение — BOOL по указанному адресу.
    let ok = unsafe {
        SystemParametersInfoW(
            SPI_GETCLIENTAREAANIMATION,
            0,
            std::ptr::addr_of_mut!(enabled).cast(),
            0,
        )
    };
    ok == 0 || enabled != 0
}
