//! Отрисовка пилюли-индикатора на холсте: одна и та же для окна и для картинок в тестах.

use super::OverlayState;
use crate::icons::{self, Icon};
use crate::lang::tr;
use crate::theme::{self, Canvas, Color, Rect, TextStyle, measure_text};

/// Столбиков громкости в записи: короткая история «сейчас», а не всей записи.
pub const BARS: usize = 8;
const BAR_WIDTH: i32 = 3;
const BAR_GAP: i32 = 3;
const BAR_MAX_HEIGHT: i32 = 24;
const BAR_MIN_HEIGHT: i32 = 3;
const KEYCAP_PADDING: i32 = 10;

/// Всё, что нужно для одного кадра.
pub struct Frame<'a> {
    pub state: &'a OverlayState,
    /// Громкость последних кадров, новое — справа.
    pub levels: &'a [f32; BARS],
    /// Названия зажатых сейчас клавиш (для захвата).
    pub keys: &'a [String],
    /// Угол поворота знака «загрузка», радианы.
    pub spin: f32,
    pub dpi: i32,
    /// Самая большая допустимая ширина пилюли, px.
    pub max_width: i32,
}

/// Окраска сообщения: ошибки — `danger`, остальное — спокойно.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Tone {
    Error,
    Notice,
}

/// Сообщения приложения не несут признака; обычные известны по началу фразы.
pub fn tone_of(text: &str) -> Tone {
    // оба языка: сообщение могли составить до переключения
    let calm = [
        "Горячая клавиша:",
        "Клавиша диктовки:",
        "Скопировано",
        "скопировано",
        "Выбранный микрофон отключён",
        "Клавиша меню",
        "Hotkey:",
        "Dictation key:",
        "Menu key",
        "Copied",
        "The selected microphone is disconnected",
    ]
    .iter()
    .any(|start| text.starts_with(start));
    if calm { Tone::Notice } else { Tone::Error }
}

pub fn scale(value: i32, dpi: i32) -> i32 {
    (value * dpi + 48) / 96
}

/// Поле вокруг пилюли под тень.
pub fn margin(dpi: i32) -> i32 {
    scale(theme::SPACE_6, dpi)
}

pub fn text_of(state: &OverlayState) -> &str {
    match state {
        OverlayState::Processing => tr("Распознаю…", "Recognizing…"),
        OverlayState::Loading => tr("Загружаю модель…", "Loading model…"),
        OverlayState::Capture => tr("Зажмите клавиши и отпустите", "Hold keys, then release"),
        OverlayState::CaptureMenu => tr(
            "Клавиша меню: зажмите и отпустите · Delete — снять",
            "Menu key: hold, then release · Delete to clear",
        ),
        OverlayState::Message(text) => text,
        OverlayState::Hidden | OverlayState::Recording { .. } => "",
    }
}

fn caption(dpi: i32) -> TextStyle {
    TextStyle::sans(scale(theme::FONT_SIZE_CALLOUT, dpi))
}

fn keycap_text(dpi: i32) -> TextStyle {
    TextStyle::mono(scale(theme::FONT_SIZE_CALLOUT, dpi))
}

/// Размер пилюли без тени, px.
pub fn pill_size(frame: &Frame) -> (i32, i32) {
    let s = |v: i32| scale(v, frame.dpi);
    let height = s(theme::PILL_HEIGHT);
    let icon = s(theme::ICON_SIZE_ROW);
    let pad = s(theme::SPACE_4);
    let gap = s(theme::SPACE_ICON_GAP);
    let content = match frame.state {
        OverlayState::Recording { .. } => {
            icon + gap + BARS as i32 * s(BAR_WIDTH + BAR_GAP) - s(BAR_GAP)
        }
        OverlayState::Capture | OverlayState::CaptureMenu if !frame.keys.is_empty() => {
            let chips: i32 = frame
                .keys
                .iter()
                .map(|key| keycap_width(key, frame.dpi) + s(theme::SPACE_1))
                .sum();
            icon + gap + chips - s(theme::SPACE_1)
        }
        state => {
            let (width, _) = measure_text(text_of(state), caption(frame.dpi));
            icon + gap + width
        }
    };
    let content = content + 2 * pad;
    // по содержимому; только захват клавиш держит минимум, чтобы не прыгать
    let width = if frame.state.is_capture() {
        content.max(s(theme::PILL_MIN_WIDTH)).min(frame.max_width)
    } else {
        content.min(frame.max_width)
    };
    (width, height)
}

fn keycap_width(key: &str, dpi: i32) -> i32 {
    measure_text(key, keycap_text(dpi)).0 + 2 * scale(KEYCAP_PADDING, dpi)
}

/// Кадр целиком вместе с полем под тень: размер `pill_size + 2 × margin`.
pub fn render(frame: &Frame) -> Canvas {
    let s = |v: i32| scale(v, frame.dpi);
    let (width, height) = pill_size(frame);
    let m = margin(frame.dpi);
    let mut canvas = Canvas::new((width + 2 * m) as usize, (height + 2 * m) as usize);
    let pill = Rect::new(m as f32, m as f32, width as f32, height as f32);
    let radius = height as f32 / 2.0;

    canvas.shadow_round_rect(
        pill,
        radius,
        s(theme::SHADOW_OFFSET_Y) as f32,
        s(theme::SHADOW_BLUR) as f32,
        theme::SHADOW_COLOR,
    );
    canvas.fill_round_rect(pill, radius, theme::SURFACE);
    canvas.stroke_round_rect(
        pill,
        radius,
        1.0_f32.max(frame.dpi as f32 / 192.0),
        theme::SHADOW_RING,
    );

    let icon = s(theme::ICON_SIZE_ROW) as f32;
    let left = m as f32 + s(theme::SPACE_4) as f32;
    let middle = m as f32 + height as f32 / 2.0;
    let icon_top = middle - icon / 2.0;
    let text_x = left + icon + s(theme::SPACE_ICON_GAP) as f32;
    let max_text = (m + width - s(theme::SPACE_4)) - text_x as i32;

    match frame.state {
        OverlayState::Hidden => {}
        OverlayState::Recording { .. } => {
            icons::draw(&mut canvas, Icon::Mic, left, icon_top, icon, theme::ACCENT);
            let step = s(BAR_WIDTH + BAR_GAP);
            for (i, level) in frame.levels.iter().enumerate() {
                let h = (s(BAR_MIN_HEIGHT) as f32
                    + level.clamp(0.0, 1.0) * (s(BAR_MAX_HEIGHT - BAR_MIN_HEIGHT)) as f32)
                    .round();
                let x = text_x + (i as i32 * step) as f32;
                // старые столбики бледнее, новые — яркий accent
                let age = (i + 1) as f32 / BARS as f32;
                let bar = Rect::new(x, middle - h / 2.0, s(BAR_WIDTH) as f32, h);
                canvas.fill_round_rect(
                    bar,
                    s(BAR_WIDTH) as f32 / 2.0,
                    theme::ACCENT.faded(0.35 + 0.65 * age),
                );
            }
        }
        OverlayState::Processing | OverlayState::Loading => {
            // приглушённо: ink-2, без оранжевого
            icons::draw_with(
                &mut canvas,
                Icon::LoaderCircle,
                left,
                icon_top,
                icon,
                theme::ICON_STROKE * icon / 24.0,
                frame.spin,
                theme::INK_2,
            );
            text_row(&mut canvas, frame, text_x, middle, max_text, theme::INK_2);
        }
        OverlayState::Message(text) => {
            let (glyph, glyph_color, text_color) = match tone_of(text) {
                Tone::Error => (Icon::CircleAlert, theme::DANGER, theme::DANGER),
                Tone::Notice => (Icon::Check, theme::SUCCESS, theme::INK),
            };
            icons::draw(&mut canvas, glyph, left, icon_top, icon, glyph_color);
            text_row(&mut canvas, frame, text_x, middle, max_text, text_color);
        }
        OverlayState::Capture | OverlayState::CaptureMenu => {
            icons::draw(
                &mut canvas,
                Icon::Keyboard,
                left,
                icon_top,
                icon,
                theme::INK_2,
            );
            if frame.keys.is_empty() {
                text_row(&mut canvas, frame, text_x, middle, max_text, theme::INK);
            } else {
                let mut x = text_x;
                for key in frame.keys {
                    let w = keycap_width(key, frame.dpi) as f32;
                    let h = s(theme::KEYCAP_HEIGHT) as f32;
                    let cap = Rect::new(x, middle - h / 2.0, w, h);
                    canvas.fill_round_rect(cap, s(theme::RADIUS_SM) as f32, theme::SURFACE_2);
                    canvas.draw_text(
                        key,
                        keycap_text(frame.dpi),
                        x + s(KEYCAP_PADDING) as f32,
                        middle,
                        None,
                        theme::INK,
                    );
                    x += w + s(theme::SPACE_1) as f32;
                }
            }
        }
    }
    canvas
}

fn text_row(canvas: &mut Canvas, frame: &Frame, x: f32, middle: f32, max_width: i32, color: Color) {
    canvas.draw_text(
        text_of(frame.state),
        caption(frame.dpi),
        x,
        middle,
        Some(max_width),
        color,
    );
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn dictation_key_messages_are_notices() {
        for text in ["Клавиша диктовки: Правый Ctrl", "Dictation key: Right Ctrl"]
        {
            assert_eq!(tone_of(text), Tone::Notice, "{text}");
        }
    }
}
