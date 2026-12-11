//! Холст в памяти: премультиплицированный ARGB, сглаженные фигуры и текст через GDI.
//! На нём рисуется всё — меню, индикатор, значок, — поэтому те же картинки можно сохранить в PNG.

use std::ptr::null_mut;

use windows_sys::Win32::Foundation::{HWND, POINT, SIZE};
use windows_sys::Win32::Graphics::Gdi::*;
use windows_sys::Win32::UI::WindowsAndMessaging::{ULW_ALPHA, UpdateLayeredWindow};

use super::{Color, FONT_MONO, FONT_MONO_FALLBACK, FONT_SANS, FONT_SANS_FALLBACK};

#[derive(Debug, Clone, Copy, PartialEq)]
pub struct Rect {
    pub x: f32,
    pub y: f32,
    pub w: f32,
    pub h: f32,
}

impl Rect {
    pub fn new(x: f32, y: f32, w: f32, h: f32) -> Rect {
        Rect { x, y, w, h }
    }

    pub fn right(&self) -> f32 {
        self.x + self.w
    }

    pub fn bottom(&self) -> f32 {
        self.y + self.h
    }

    pub fn offset(self, dx: f32, dy: f32) -> Rect {
        Rect {
            x: self.x + dx,
            y: self.y + dy,
            ..self
        }
    }

    pub fn inset(self, d: f32) -> Rect {
        Rect {
            x: self.x + d,
            y: self.y + d,
            w: self.w - 2.0 * d,
            h: self.h - 2.0 * d,
        }
    }
}

/// Шрифт для текста: размер в физических пикселях (уже с учётом DPI).
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct TextStyle {
    pub px: i32,
    pub weight: i32,
    pub mono: bool,
}

impl TextStyle {
    pub fn sans(px: i32) -> TextStyle {
        TextStyle {
            px,
            weight: FW_NORMAL as i32,
            mono: false,
        }
    }

    pub fn mono(px: i32) -> TextStyle {
        TextStyle {
            px,
            weight: FW_NORMAL as i32,
            mono: true,
        }
    }
}

#[derive(Clone)]
pub struct Canvas {
    pub width: usize,
    pub height: usize,
    /// 0xAARRGGBB, цвет умножен на прозрачность; строки сверху вниз.
    pub pixels: Vec<u32>,
}

fn wide(text: &str) -> Vec<u16> {
    text.encode_utf16().chain([0]).collect()
}

/// Расстояние до скруглённого прямоугольника: отрицательное внутри.
fn round_rect_distance(rect: Rect, radius: f32, px: f32, py: f32) -> f32 {
    let radius = radius.min(rect.w / 2.0).min(rect.h / 2.0).max(0.0);
    let (cx, cy) = (rect.x + rect.w / 2.0, rect.y + rect.h / 2.0);
    let qx = (px - cx).abs() - (rect.w / 2.0 - radius);
    let qy = (py - cy).abs() - (rect.h / 2.0 - radius);
    qx.max(0.0).hypot(qy.max(0.0)) + qx.max(qy).min(0.0) - radius
}

fn unpremultiply(pixel: u32) -> [u8; 4] {
    let a = pixel >> 24;
    let straight = |shift: u32| -> u8 {
        let c = (pixel >> shift) & 0xFF;
        (c * 255 + a / 2).checked_div(a).unwrap_or(0).min(255) as u8
    };
    [straight(16), straight(8), straight(0), a as u8]
}

/// Погрешность гауссова интеграла (Абрамовиц и Стиган).
fn erf(x: f32) -> f32 {
    let t = 1.0 / (1.0 + 0.327_591_1 * x.abs());
    let poly = t
        * (0.254_829_6
            + t * (-0.284_496_74 + t * (1.421_413_8 + t * (-1.453_152_1 + t * 1.061_405_4))));
    let y = 1.0 - poly * (-x * x).exp();
    if x >= 0.0 { y } else { -y }
}

/// Шрифт нужного семейства; если установлен не он, берётся запасной.
///
/// # Safety
/// `dc` — действительный контекст устройства. Шрифт освобождает вызывающий.
unsafe fn open_font(dc: HDC, style: TextStyle) -> HFONT {
    let faces = if style.mono {
        [FONT_MONO, FONT_MONO_FALLBACK]
    } else {
        [FONT_SANS, FONT_SANS_FALLBACK]
    };
    for face in faces {
        let name = wide(face);
        // SAFETY: строка с нулём на конце; шрифт выбирается и проверяется здесь же.
        unsafe {
            let font = CreateFontW(
                -style.px,
                0,
                0,
                0,
                style.weight,
                0,
                0,
                0,
                DEFAULT_CHARSET.into(),
                OUT_DEFAULT_PRECIS.into(),
                CLIP_DEFAULT_PRECIS.into(),
                ANTIALIASED_QUALITY.into(),
                0,
                name.as_ptr(),
            );
            let previous = SelectObject(dc, font);
            let mut got = [0u16; 64];
            let length = GetTextFaceW(dc, got.len() as i32, got.as_mut_ptr()) as usize;
            let same = String::from_utf16_lossy(&got[..length.saturating_sub(1)])
                .eq_ignore_ascii_case(face);
            SelectObject(dc, previous);
            if same || face == faces[1] {
                return font;
            }
            DeleteObject(font);
        }
    }
    null_mut()
}

/// Ширина и высота строки в пикселях.
pub fn measure_text(text: &str, style: TextStyle) -> (i32, i32) {
    if text.is_empty() {
        return (0, 0);
    }
    let wide_text = wide(text);
    // SAFETY: всё созданное освобождается здесь же.
    unsafe {
        let dc = CreateCompatibleDC(null_mut());
        let font = open_font(dc, style);
        let previous = SelectObject(dc, font);
        let mut metrics: TEXTMETRICW = std::mem::zeroed();
        GetTextMetricsW(dc, &mut metrics);
        let mut size = std::mem::zeroed();
        GetTextExtentPoint32W(
            dc,
            wide_text.as_ptr(),
            wide_text.len() as i32 - 1,
            &mut size,
        );
        SelectObject(dc, previous);
        DeleteObject(font);
        DeleteDC(dc);
        (size.cx, metrics.tmHeight)
    }
}

impl Canvas {
    pub fn new(width: usize, height: usize) -> Canvas {
        Canvas {
            width,
            height,
            pixels: vec![0; width * height],
        }
    }

    /// Кладёт цвет с долей покрытия поверх того, что уже есть.
    pub fn blend(&mut self, x: i32, y: i32, color: Color, coverage: f32) {
        if x < 0 || y < 0 || x as usize >= self.width || y as usize >= self.height {
            return;
        }
        let alpha = f32::from(color.a) / 255.0 * coverage.clamp(0.0, 1.0);
        if alpha <= 0.0 {
            return;
        }
        let slot = &mut self.pixels[y as usize * self.width + x as usize];
        let back = 1.0 - alpha;
        let mix = |source: u8, shift: u32| -> u32 {
            let old = ((*slot >> shift) & 0xFF) as f32;
            ((f32::from(source) * alpha + old * back).round() as u32).min(255)
        };
        let a = (alpha * 255.0 + ((*slot >> 24) as f32) * back).round() as u32;
        *slot = a.min(255) << 24 | mix(color.r, 16) << 16 | mix(color.g, 8) << 8 | mix(color.b, 0);
    }

    fn paint(&mut self, bounds: Rect, mut coverage: impl FnMut(f32, f32) -> f32, color: Color) {
        let x0 = (bounds.x.floor() as i32).max(0);
        let y0 = (bounds.y.floor() as i32).max(0);
        let x1 = (bounds.right().ceil() as i32).min(self.width as i32);
        let y1 = (bounds.bottom().ceil() as i32).min(self.height as i32);
        for y in y0..y1 {
            for x in x0..x1 {
                let c = coverage(x as f32 + 0.5, y as f32 + 0.5);
                self.blend(x, y, color, c);
            }
        }
    }

    pub fn fill_round_rect(&mut self, rect: Rect, radius: f32, color: Color) {
        self.paint(
            rect.inset(-1.0),
            |x, y| (0.5 - round_rect_distance(rect, radius, x, y)).clamp(0.0, 1.0),
            color,
        );
    }

    /// Тонкая рамка внутри прямоугольника.
    pub fn stroke_round_rect(&mut self, rect: Rect, radius: f32, width: f32, color: Color) {
        self.paint(
            rect.inset(-1.0),
            |x, y| {
                let d = round_rect_distance(rect, radius, x, y);
                (0.5 - (d + width / 2.0).abs() + width / 2.0).clamp(0.0, 1.0)
            },
            color,
        );
    }

    /// Мягкая тень: гауссово размытие края со смещением вниз.
    pub fn shadow_round_rect(
        &mut self,
        rect: Rect,
        radius: f32,
        offset_y: f32,
        blur: f32,
        color: Color,
    ) {
        let shifted = rect.offset(0.0, offset_y);
        let sigma = (blur / 2.0).max(0.5);
        self.paint(
            shifted.inset(-blur * 1.5),
            |x, y| {
                let d = round_rect_distance(shifted, radius, x, y);
                0.5 * (1.0 - erf(d / (sigma * std::f32::consts::SQRT_2)))
            },
            color,
        );
    }

    pub fn fill_circle(&mut self, cx: f32, cy: f32, radius: f32, color: Color) {
        self.fill_round_rect(
            Rect::new(cx - radius, cy - radius, radius * 2.0, radius * 2.0),
            radius,
            color,
        );
    }

    /// Рисует строку так, чтобы её середина по высоте легла на `y_mid`. Возвращает ширину.
    pub fn draw_text(
        &mut self,
        text: &str,
        style: TextStyle,
        x: f32,
        y_mid: f32,
        max_width: Option<i32>,
        color: Color,
    ) -> i32 {
        if text.is_empty() {
            return 0;
        }
        let (full, height) = measure_text(text, style);
        let width = max_width.map_or(full, |max| full.min(max));
        let (mw, mh) = (width as usize + 2, height as usize + 2);
        let wide_text = wide(text);
        let mut coverage = vec![0u8; mw * mh];
        // SAFETY: DIB имеет mw*mh пикселей; объекты GDI освобождаются здесь же.
        unsafe {
            let dc = CreateCompatibleDC(null_mut());
            let mut info: BITMAPINFO = std::mem::zeroed();
            info.bmiHeader.biSize = size_of::<BITMAPINFOHEADER>() as u32;
            info.bmiHeader.biWidth = mw as i32;
            info.bmiHeader.biHeight = -(mh as i32);
            info.bmiHeader.biPlanes = 1;
            info.bmiHeader.biBitCount = 32;
            let mut bits = null_mut();
            let bitmap = CreateDIBSection(dc, &info, DIB_RGB_COLORS, &mut bits, null_mut(), 0);
            if !bitmap.is_null() {
                let previous_bitmap = SelectObject(dc, bitmap);
                let font = open_font(dc, style);
                let previous_font = SelectObject(dc, font);
                SetBkMode(dc, TRANSPARENT as i32);
                SetTextColor(dc, 0x00FF_FFFF);
                let mut rect = windows_sys::Win32::Foundation::RECT {
                    left: 0,
                    top: 0,
                    right: width,
                    bottom: height,
                };
                let ellipsis = if width < full { DT_END_ELLIPSIS } else { 0 };
                DrawTextW(
                    dc,
                    wide_text.as_ptr(),
                    -1,
                    &mut rect,
                    DT_LEFT | DT_TOP | DT_SINGLELINE | DT_NOPREFIX | DT_NOCLIP | ellipsis,
                );
                let pixels = std::slice::from_raw_parts(bits.cast::<u32>(), mw * mh);
                for (slot, pixel) in coverage.iter_mut().zip(pixels) {
                    *slot = (*pixel & 0xFF) as u8;
                }
                SelectObject(dc, previous_font);
                DeleteObject(font);
                SelectObject(dc, previous_bitmap);
                DeleteObject(bitmap);
            }
            DeleteDC(dc);
        }
        let left = x.round() as i32;
        let top = (y_mid - height as f32 / 2.0).round() as i32;
        for row in 0..mh {
            for col in 0..mw {
                let c = f32::from(coverage[row * mw + col]) / 255.0;
                self.blend(left + col as i32, top + row as i32, color, c);
            }
        }
        width
    }

    /// Умножает прозрачность всего холста.
    pub fn fade(&mut self, factor: f32) {
        let factor = factor.clamp(0.0, 1.0);
        for pixel in &mut self.pixels {
            let channel =
                |shift: u32| ((((*pixel >> shift) & 0xFF) as f32) * factor).round() as u32;
            *pixel = channel(24) << 24 | channel(16) << 16 | channel(8) << 8 | channel(0);
        }
    }

    /// Кладёт другой холст поверх (оба премультиплицированы) в точку `(x, y)`.
    pub fn draw_canvas(&mut self, other: &Canvas, x: i32, y: i32) {
        for row in 0..other.height {
            for col in 0..other.width {
                let source = other.pixels[row * other.width + col];
                let alpha = source >> 24;
                if alpha == 0 {
                    continue;
                }
                let (tx, ty) = (x + col as i32, y + row as i32);
                if tx < 0 || ty < 0 || tx as usize >= self.width || ty as usize >= self.height {
                    continue;
                }
                let slot = &mut self.pixels[ty as usize * self.width + tx as usize];
                let back = 255 - alpha;
                let channel = |shift: u32| {
                    let s = (source >> shift) & 0xFF;
                    let d = (*slot >> shift) & 0xFF;
                    (s + (d * back + 127) / 255).min(255)
                };
                *slot = channel(24) << 24 | channel(16) << 16 | channel(8) << 8 | channel(0);
            }
        }
    }

    /// Цвета без умножения на прозрачность (R, G, B, A подряд), как нужно PNG и значкам.
    pub fn to_rgba(&self) -> Vec<u8> {
        self.pixels.iter().flat_map(|&p| unpremultiply(p)).collect()
    }

    /// Цвет пикселя без умножения на прозрачность.
    pub fn pixel(&self, x: usize, y: usize) -> Color {
        let [r, g, b, a] = unpremultiply(self.pixels[y * self.width + x]);
        Color::rgba(r, g, b, a)
    }

    /// Выводит холст в окно с `WS_EX_LAYERED`: попиксельная прозрачность плюс общая `alpha`.
    ///
    /// # Safety
    /// `window` — действительное окно этого потока.
    pub unsafe fn present(&self, window: HWND, x: i32, y: i32, alpha: u8) {
        // SAFETY: DIB имеет width*height пикселей; объекты GDI освобождаются здесь же.
        unsafe {
            let screen = GetDC(null_mut());
            let dc = CreateCompatibleDC(screen);
            let mut info: BITMAPINFO = std::mem::zeroed();
            info.bmiHeader.biSize = size_of::<BITMAPINFOHEADER>() as u32;
            info.bmiHeader.biWidth = self.width as i32;
            info.bmiHeader.biHeight = -(self.height as i32);
            info.bmiHeader.biPlanes = 1;
            info.bmiHeader.biBitCount = 32;
            let mut bits = null_mut();
            let bitmap = CreateDIBSection(dc, &info, DIB_RGB_COLORS, &mut bits, null_mut(), 0);
            if !bitmap.is_null() {
                let previous = SelectObject(dc, bitmap);
                std::ptr::copy_nonoverlapping(
                    self.pixels.as_ptr(),
                    bits.cast::<u32>(),
                    self.pixels.len(),
                );
                let size = SIZE {
                    cx: self.width as i32,
                    cy: self.height as i32,
                };
                let position = POINT { x, y };
                let origin = POINT { x: 0, y: 0 };
                let blend = BLENDFUNCTION {
                    BlendOp: AC_SRC_OVER as u8,
                    BlendFlags: 0,
                    SourceConstantAlpha: alpha,
                    AlphaFormat: AC_SRC_ALPHA as u8,
                };
                UpdateLayeredWindow(
                    window, screen, &position, &size, dc, &origin, 0, &blend, ULW_ALPHA,
                );
                SelectObject(dc, previous);
                DeleteObject(bitmap);
            }
            DeleteDC(dc);
            ReleaseDC(null_mut(), screen);
        }
    }
}
