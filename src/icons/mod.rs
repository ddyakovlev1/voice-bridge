//! Иконки Lucide (lucide.dev, лицензия ISC): пути на сетке 24×24, рисуются линией
//! `1.75 × размер / 24` со скруглёнными концами и стыками, со сглаживанием.
//! Пути записаны так же, как в SVG Lucide, и разбираются здесь же.

use crate::theme::{self, Canvas, Color, Rect};

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Icon {
    Mic,
    Check,
    ChevronRight,
    LoaderCircle,
    Keyboard,
    CircleAlert,
}

/// Пути иконки, как в `d` из SVG Lucide.
fn paths(icon: Icon) -> &'static [&'static str] {
    match icon {
        Icon::Mic => &[
            "M12 2a3 3 0 0 0-3 3v7a3 3 0 0 0 6 0V5a3 3 0 0 0-3-3Z",
            "M19 10v2a7 7 0 0 1-14 0v-2",
            "M12 19v3",
        ],
        Icon::Check => &["M20 6 9 17l-5-5"],
        Icon::ChevronRight => &["m9 18 6-6-6-6"],
        Icon::LoaderCircle => &["M21 12a9 9 0 1 1-6.219-8.56"],
        Icon::Keyboard => &[
            "M10 8h.01M12 12h.01M14 8h.01M16 12h.01M18 8h.01M6 8h.01M7 16h10M8 12h.01",
            "M4 4h16a2 2 0 0 1 2 2v12a2 2 0 0 1-2 2H4a2 2 0 0 1-2-2V6a2 2 0 0 1 2-2Z",
        ],
        Icon::CircleAlert => &[
            "M2 12a10 10 0 1 0 20 0a10 10 0 1 0-20 0",
            "M12 8v4",
            "M12 16h.01",
        ],
    }
}

type Point = (f32, f32);

struct Scanner<'a> {
    bytes: &'a [u8],
    at: usize,
}

impl Scanner<'_> {
    fn skip_separators(&mut self) {
        while self.at < self.bytes.len() && matches!(self.bytes[self.at], b' ' | b',' | b'\n') {
            self.at += 1;
        }
    }

    fn peek_command(&mut self) -> Option<u8> {
        self.skip_separators();
        self.bytes
            .get(self.at)
            .copied()
            .filter(u8::is_ascii_alphabetic)
    }

    fn number(&mut self) -> f32 {
        self.skip_separators();
        let start = self.at;
        if matches!(self.bytes.get(self.at), Some(b'-' | b'+')) {
            self.at += 1;
        }
        let mut seen_dot = false;
        while let Some(&c) = self.bytes.get(self.at) {
            if c.is_ascii_digit() {
                self.at += 1;
            } else if c == b'.' && !seen_dot {
                seen_dot = true;
                self.at += 1;
            } else {
                break;
            }
        }
        std::str::from_utf8(&self.bytes[start..self.at])
            .ok()
            .and_then(|text| text.parse().ok())
            .unwrap_or(0.0)
    }

    /// Флаг дуги — одна цифра, может стоять вплотную к следующему числу.
    fn flag(&mut self) -> bool {
        self.skip_separators();
        let on = self.bytes.get(self.at) == Some(&b'1');
        self.at += 1;
        on
    }

    fn has_number(&mut self) -> bool {
        self.skip_separators();
        matches!(self.bytes.get(self.at), Some(c) if c.is_ascii_digit() || matches!(c, b'-' | b'+' | b'.'))
    }
}

/// Дуга SVG (`A`) из конечных точек в центр и обратно, разбитая на отрезки.
fn arc(
    from: Point,
    radii: Point,
    rotation: f32,
    large: bool,
    sweep: bool,
    to: Point,
    out: &mut Vec<Point>,
) {
    let (mut rx, mut ry) = (radii.0.abs(), radii.1.abs());
    if from == to || rx == 0.0 || ry == 0.0 {
        out.push(to);
        return;
    }
    let (sin, cos) = rotation.to_radians().sin_cos();
    let (dx, dy) = ((from.0 - to.0) / 2.0, (from.1 - to.1) / 2.0);
    let (x1, y1) = (cos * dx + sin * dy, -sin * dx + cos * dy);
    let scale = (x1 * x1) / (rx * rx) + (y1 * y1) / (ry * ry);
    if scale > 1.0 {
        rx *= scale.sqrt();
        ry *= scale.sqrt();
    }
    let numerator = rx * rx * ry * ry - rx * rx * y1 * y1 - ry * ry * x1 * x1;
    let denominator = rx * rx * y1 * y1 + ry * ry * x1 * x1;
    let mut factor = (numerator / denominator).max(0.0).sqrt();
    if large == sweep {
        factor = -factor;
    }
    let (cx1, cy1) = (factor * rx * y1 / ry, -factor * ry * x1 / rx);
    let (cx, cy) = (
        cos * cx1 - sin * cy1 + (from.0 + to.0) / 2.0,
        sin * cx1 + cos * cy1 + (from.1 + to.1) / 2.0,
    );
    let angle = |ux: f32, uy: f32, vx: f32, vy: f32| {
        let dot = ux * vx + uy * vy;
        let length = (ux.hypot(uy)) * (vx.hypot(vy));
        let mut a = (dot / length).clamp(-1.0, 1.0).acos();
        if ux * vy - uy * vx < 0.0 {
            a = -a;
        }
        a
    };
    let start = angle(1.0, 0.0, (x1 - cx1) / rx, (y1 - cy1) / ry);
    let mut delta = angle(
        (x1 - cx1) / rx,
        (y1 - cy1) / ry,
        (-x1 - cx1) / rx,
        (-y1 - cy1) / ry,
    );
    if !sweep && delta > 0.0 {
        delta -= std::f32::consts::TAU;
    } else if sweep && delta < 0.0 {
        delta += std::f32::consts::TAU;
    }
    let steps = ((delta.abs() * rx.max(ry)).ceil() as usize * 2).clamp(8, 96);
    for i in 1..=steps {
        let a = start + delta * i as f32 / steps as f32;
        let (ex, ey) = (rx * a.cos(), ry * a.sin());
        out.push((cos * ex - sin * ey + cx, sin * ex + cos * ey + cy));
    }
}

/// Путь SVG как ломаные: каждая — список точек подряд.
fn flatten(path: &str) -> Vec<Vec<Point>> {
    let mut scanner = Scanner {
        bytes: path.as_bytes(),
        at: 0,
    };
    let mut lines: Vec<Vec<Point>> = Vec::new();
    let (mut current, mut start) = ((0.0f32, 0.0f32), (0.0f32, 0.0f32));
    let mut command = b'M';
    while scanner.at < scanner.bytes.len() {
        if let Some(c) = scanner.peek_command() {
            scanner.at += 1;
            command = c;
        } else if !scanner.has_number() {
            break;
        }
        let relative = command.is_ascii_lowercase();
        let base = |p: Point| {
            if relative {
                (current.0 + p.0, current.1 + p.1)
            } else {
                p
            }
        };
        match command.to_ascii_uppercase() {
            b'M' => {
                let p = base((scanner.number(), scanner.number()));
                current = p;
                start = p;
                lines.push(vec![p]);
                // следующие пары после первой — линии
                command = if relative { b'l' } else { b'L' };
            }
            b'L' => {
                let p = base((scanner.number(), scanner.number()));
                current = p;
                if let Some(line) = lines.last_mut() {
                    line.push(p);
                }
            }
            b'H' => {
                let x = scanner.number();
                current.0 = if relative { current.0 + x } else { x };
                if let Some(line) = lines.last_mut() {
                    line.push(current);
                }
            }
            b'V' => {
                let y = scanner.number();
                current.1 = if relative { current.1 + y } else { y };
                if let Some(line) = lines.last_mut() {
                    line.push(current);
                }
            }
            b'A' => {
                let radii = (scanner.number(), scanner.number());
                let rotation = scanner.number();
                let large = scanner.flag();
                let sweep = scanner.flag();
                let to = base((scanner.number(), scanner.number()));
                if let Some(line) = lines.last_mut() {
                    arc(current, radii, rotation, large, sweep, to, line);
                }
                current = to;
            }
            b'Z' => {
                if let Some(line) = lines.last_mut() {
                    line.push(start);
                }
                current = start;
            }
            _ => break,
        }
    }
    lines
}

/// Расстояние от точки до отрезка.
fn segment_distance(p: Point, a: Point, b: Point) -> f32 {
    let (abx, aby) = (b.0 - a.0, b.1 - a.1);
    let length_squared = abx * abx + aby * aby;
    let t = if length_squared == 0.0 {
        0.0
    } else {
        (((p.0 - a.0) * abx + (p.1 - a.1) * aby) / length_squared).clamp(0.0, 1.0)
    };
    (p.0 - (a.0 + abx * t)).hypot(p.1 - (a.1 + aby * t))
}

/// Рисует иконку в квадрате `size` с левым верхним углом `(x, y)`; линия — `ICON_STROKE × size / 24`.
pub fn draw(canvas: &mut Canvas, icon: Icon, x: f32, y: f32, size: f32, color: Color) {
    draw_with(
        canvas,
        icon,
        x,
        y,
        size,
        theme::ICON_STROKE * size / 24.0,
        0.0,
        color,
    );
}

/// То же с заданной толщиной линии (в пикселях) и поворотом вокруг центра, в радианах.
#[allow(clippy::too_many_arguments)]
pub fn draw_with(
    canvas: &mut Canvas,
    icon: Icon,
    x: f32,
    y: f32,
    size: f32,
    stroke: f32,
    rotation: f32,
    color: Color,
) {
    let scale = size / 24.0;
    let (sin, cos) = rotation.sin_cos();
    let place = |p: Point| -> Point {
        let (dx, dy) = ((p.0 - 12.0) * scale, (p.1 - 12.0) * scale);
        (
            x + size / 2.0 + dx * cos - dy * sin,
            y + size / 2.0 + dx * sin + dy * cos,
        )
    };
    let mut segments: Vec<(Point, Point)> = Vec::new();
    for path in paths(icon) {
        for line in flatten(path) {
            let points: Vec<Point> = line.into_iter().map(place).collect();
            if points.len() == 1 {
                segments.push((points[0], points[0]));
            }
            segments.extend(points.windows(2).map(|w| (w[0], w[1])));
        }
    }
    let half = stroke / 2.0;
    let (x0, y0) = (
        (x - stroke - size * 0.5).floor().max(0.0) as i32,
        (y - stroke - size * 0.5).floor().max(0.0) as i32,
    );
    let (x1, y1) = (
        ((x + size * 1.5 + stroke).ceil() as i32).min(canvas.width as i32),
        ((y + size * 1.5 + stroke).ceil() as i32).min(canvas.height as i32),
    );
    for py in y0..y1 {
        for px in x0..x1 {
            let p = (px as f32 + 0.5, py as f32 + 0.5);
            let distance = segments
                .iter()
                .map(|&(a, b)| segment_distance(p, a, b))
                .fold(f32::MAX, f32::min);
            canvas.blend(px, py, color, (half + 0.5 - distance).clamp(0.0, 1.0));
        }
    }
}

/// Значок приложения: графитовая плитка `surface-2` и линейный микрофон цвета `glyph`.
/// Размер — любой, рассчитан на 16, 20, 24, 32, 48.
pub fn app_icon(size: usize, glyph: Color) -> Canvas {
    let mut canvas = Canvas::new(size, size);
    let side = size as f32;
    let radius = side * theme::APP_ICON_RADIUS_PERCENT / 100.0;
    canvas.fill_round_rect(Rect::new(0.0, 0.0, side, side), radius, theme::SURFACE_2);
    let small = theme::APP_ICON_SMALL_SIZES
        .iter()
        .find(|(limit, _, _)| size <= *limit);
    let (percent, stroke) = match small {
        Some(&(_, percent, floor)) => {
            let grid = if size <= 16 {
                theme::APP_ICON_STROKE_SMALL
            } else {
                theme::APP_ICON_STROKE
            };
            (percent, (grid * side * percent / 100.0 / 24.0).max(floor))
        }
        None => {
            let glyph = side * theme::APP_ICON_GLYPH_PERCENT / 100.0;
            (
                theme::APP_ICON_GLYPH_PERCENT,
                theme::APP_ICON_STROKE * glyph / 24.0,
            )
        }
    };
    let glyph_size = side * percent / 100.0;
    let offset = (side - glyph_size) / 2.0;
    draw_with(
        &mut canvas,
        Icon::Mic,
        offset,
        offset,
        glyph_size,
        stroke,
        0.0,
        glyph,
    );
    canvas
}
