//! Меню трея: модель пунктов, раскладка и отрисовка на холсте (по `components/ContextMenu.md`).

use std::time::Duration;

use super::{MenuState, TrayCommand};
use crate::config::MemoryMode;
use crate::icons::{self, Icon};
use crate::lang::{Language, tr};
use crate::theme::{self, Canvas, Rect, TextStyle, measure_text};

#[derive(Debug, Clone, PartialEq, Eq)]
pub enum Kind {
    Item,
    Submenu,
    Separator,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Entry {
    pub kind: Kind,
    pub label: String,
    /// Подсказка справа, `ink-2`.
    pub hint: Option<String>,
    pub checked: bool,
    pub enabled: bool,
    pub action: Option<TrayCommand>,
    pub children: Vec<Entry>,
}

impl Entry {
    fn item(label: &str, action: TrayCommand) -> Entry {
        Entry {
            kind: Kind::Item,
            label: label.to_string(),
            hint: None,
            checked: false,
            enabled: true,
            action: Some(action),
            children: Vec::new(),
        }
    }

    fn checked(mut self, checked: bool) -> Entry {
        self.checked = checked;
        self
    }

    fn hint(mut self, hint: String) -> Entry {
        self.hint = Some(hint);
        self
    }

    fn separator() -> Entry {
        Entry {
            kind: Kind::Separator,
            label: String::new(),
            hint: None,
            checked: false,
            enabled: false,
            action: None,
            children: Vec::new(),
        }
    }

    fn submenu(label: &str, children: Vec<Entry>) -> Entry {
        Entry {
            kind: Kind::Submenu,
            label: label.to_string(),
            hint: None,
            checked: false,
            enabled: true,
            action: None,
            children,
        }
    }

    /// Можно ли навести и выбрать пункт.
    pub fn selectable(&self) -> bool {
        self.kind != Kind::Separator && self.enabled
    }
}

/// Пункты меню в порядке показа. Подписи — глаголы, на языке интерфейса.
pub fn entries(state: &MenuState) -> Vec<Entry> {
    // выбранный, но отключённый микрофон остаётся в списке
    let missing = state
        .microphone
        .as_ref()
        .filter(|chosen| !state.devices.contains(chosen));

    let mut microphones = vec![
        Entry::item(
            tr("Системный по умолчанию", "System default"),
            TrayCommand::SetMicrophone(None),
        )
        .checked(state.microphone.is_none()),
    ];
    for name in &state.devices {
        microphones.push(
            Entry::item(name, TrayCommand::SetMicrophone(Some(name.clone())))
                .checked(state.microphone.as_deref() == Some(name)),
        );
    }
    if let Some(name) = missing {
        let mut gone = Entry::item(
            &format!("{name} ({})", tr("отключён", "disconnected")),
            TrayCommand::Exit,
        )
        .checked(true);
        gone.action = None;
        gone.enabled = false;
        microphones.push(gone);
    }

    let memory = vec![
        Entry::item(
            tr("Держать модель всегда", "Keep the model loaded"),
            TrayCommand::SetMemoryMode(MemoryMode::KeepLoaded),
        )
        .checked(state.memory_mode == MemoryMode::KeepLoaded),
        Entry::item(
            tr("Выгружать в простое", "Unload when idle"),
            TrayCommand::SetMemoryMode(MemoryMode::UnloadIdle),
        )
        .checked(state.memory_mode == MemoryMode::UnloadIdle)
        .hint(tr("10 минут", "10 minutes").to_string()),
    ];

    // названия языков не переводятся: свой найдёт каждый
    let languages = [("Русский", Language::Ru), ("English", Language::En)]
        .into_iter()
        .map(|(name, language)| {
            Entry::item(name, TrayCommand::SetLanguage(language))
                .checked(state.language == language)
        })
        .collect();

    let keys = vec![
        Entry::item(
            tr("Клавиша диктовки…", "Dictation key…"),
            TrayCommand::ChangeHotkey,
        )
        .hint(state.hotkey.clone()),
        Entry::item(
            tr("Клавиша меню…", "Menu key…"),
            TrayCommand::ChangeMenuHotkey,
        )
        .hint(
            state
                .menu_hotkey
                .clone()
                .unwrap_or_else(|| tr("не задана", "not set").to_string()),
        ),
    ];

    vec![
        Entry::submenu(tr("Микрофон", "Microphone"), microphones),
        Entry::submenu(tr("Режим памяти", "Memory mode"), memory),
        Entry::item(
            tr("Запускать вместе с Windows", "Start with Windows"),
            TrayCommand::ToggleAutostart,
        )
        .checked(state.autostart),
        Entry::submenu(tr("Язык (Language)", "Language"), languages),
        Entry::submenu(tr("Настройки", "Settings"), keys),
        Entry::separator(),
        Entry::item(tr("Выход", "Exit"), TrayCommand::Exit),
    ]
}

pub fn scale(value: i32, dpi: i32) -> i32 {
    (value * dpi + 48) / 96
}

/// Поле вокруг меню под тень.
pub fn margin(dpi: i32) -> i32 {
    scale(theme::SPACE_6, dpi)
}

/// Какой пункт подсвечен и чьё подменю открыто: подсветка ставится сразу, без перехода.
#[derive(Debug, Clone, Copy, Default, PartialEq)]
pub struct Hover {
    pub current: Option<usize>,
    /// Пункт, чьё подменю открыто: подсвечен постоянно.
    pub open: Option<usize>,
}

pub struct Panel {
    pub entries: Vec<Entry>,
    pub dpi: i32,
    /// Размер самого меню без поля под тень.
    pub width: i32,
    pub height: i32,
    rows: Vec<(i32, i32)>,
}

fn label_style(dpi: i32) -> TextStyle {
    TextStyle::sans(scale(theme::FONT_SIZE_CALLOUT, dpi))
}

fn hint_style(dpi: i32) -> TextStyle {
    TextStyle::sans(scale(theme::FONT_SIZE_CAPTION, dpi))
}

impl Panel {
    pub fn new(entries: Vec<Entry>, dpi: i32, max_width: i32) -> Panel {
        let s = |v: i32| scale(v, dpi);
        let pad = s(theme::SPACE_1);
        let mut rows = Vec::new();
        let mut top = pad;
        let mut inner = 0;
        for entry in &entries {
            let height = if entry.kind == Kind::Separator {
                s(1) + 2 * s(theme::SPACE_1)
            } else {
                s(theme::MENU_ITEM_HEIGHT)
            };
            rows.push((top, height));
            top += height;
            let label = measure_text(&entry.label, label_style(dpi)).0;
            let hint = entry.hint.as_ref().map_or(0, |h| {
                s(theme::SPACE_6) + measure_text(h, hint_style(dpi)).0
            });
            let tail = if entry.kind == Kind::Submenu {
                s(theme::SPACE_6) + s(theme::ICON_SIZE_BUTTON) + s(theme::SPACE_2)
            } else {
                s(theme::SPACE_3)
            };
            let need = s(theme::SPACE_2)
                + s(theme::MENU_NUMBER_COLUMN)
                + s(theme::SPACE_1)
                + s(theme::MENU_MARK_COLUMN)
                + s(theme::SPACE_2)
                + label
                + hint
                + tail;
            inner = inner.max(need);
        }
        let width = (inner + 2 * pad)
            .max(s(theme::MENU_MIN_WIDTH))
            .min(max_width);
        Panel {
            entries,
            dpi,
            width,
            height: top + pad,
            rows,
        }
    }

    pub fn row(&self, index: usize) -> (i32, i32) {
        self.rows[index]
    }

    /// Порядковый номер пункта (с 1) среди пунктов своего уровня; у разделителя номера нет.
    pub fn number(&self, index: usize) -> Option<usize> {
        let entry = self.entries.get(index)?;
        if entry.kind == Kind::Separator {
            return None;
        }
        Some(
            self.entries[..=index]
                .iter()
                .filter(|e| e.kind != Kind::Separator)
                .count(),
        )
    }

    /// Строка пункта с этим номером.
    pub fn index_of(&self, number: usize) -> Option<usize> {
        (0..self.entries.len()).find(|&i| self.number(i) == Some(number))
    }

    /// Сколько пунктов с номерами.
    pub fn numbered(&self) -> usize {
        self.entries
            .iter()
            .filter(|e| e.kind != Kind::Separator)
            .count()
    }

    /// Какой пункт под точкой (координаты внутри меню, без поля под тень).
    pub fn hit(&self, x: i32, y: i32) -> Option<usize> {
        let pad = scale(theme::SPACE_1, self.dpi);
        if x < pad || x >= self.width - pad {
            return None;
        }
        self.rows
            .iter()
            .position(|&(top, height)| y >= top && y < top + height)
    }

    /// Целиком, вместе с полем под тень: размер `width + 2m` × `height + 2m`.
    pub fn paint(&self, hover: Hover) -> Canvas {
        let s = |v: i32| scale(v, self.dpi);
        let m = margin(self.dpi);
        let mut canvas = Canvas::new(
            (self.width + 2 * m) as usize,
            (self.height + 2 * m) as usize,
        );
        let body = Rect::new(m as f32, m as f32, self.width as f32, self.height as f32);
        let radius = s(theme::RADIUS_MD) as f32;
        canvas.shadow_round_rect(
            body,
            radius,
            s(theme::SHADOW_OFFSET_Y) as f32,
            s(theme::SHADOW_BLUR) as f32,
            theme::SHADOW_COLOR,
        );
        canvas.fill_round_rect(body, radius, theme::SURFACE);
        canvas.stroke_round_rect(
            body,
            radius,
            1.0_f32.max(self.dpi as f32 / 192.0),
            theme::SHADOW_RING,
        );

        let pad = s(theme::SPACE_1) as f32;
        let icon = s(theme::ICON_SIZE_BUTTON) as f32;
        for (i, entry) in self.entries.iter().enumerate() {
            let (top, height) = self.rows[i];
            let row = Rect::new(
                m as f32 + pad,
                (m + top) as f32,
                self.width as f32 - 2.0 * pad,
                height as f32,
            );
            let middle = row.y + row.h / 2.0;
            if entry.kind == Kind::Separator {
                let line = Rect::new(row.x, middle - 0.5 * s(1) as f32, row.w, s(1) as f32);
                canvas.fill_round_rect(line, 0.0, theme::LINE);
                continue;
            }
            // наведение: подсвечен и пункт под курсором, и пункт с открытым подменю
            if hover.current == Some(i) || hover.open == Some(i) {
                canvas.fill_round_rect(row, s(theme::RADIUS_SM) as f32, theme::SURFACE_2);
            }

            // номер — по правому краю своей колонки, серым, и у неактивного пункта тоже
            let number_right =
                row.x + s(theme::SPACE_2) as f32 + s(theme::MENU_NUMBER_COLUMN) as f32;
            if let Some(number) = self.number(i) {
                let text = number.to_string();
                let (w, _) = measure_text(&text, hint_style(self.dpi));
                canvas.draw_text(
                    &text,
                    hint_style(self.dpi),
                    number_right - w as f32,
                    middle,
                    None,
                    theme::INK_2,
                );
            }
            let mark_x = number_right + s(theme::SPACE_1) as f32;
            if entry.checked {
                icons::draw(
                    &mut canvas,
                    Icon::Check,
                    mark_x,
                    middle - icon / 2.0,
                    icon,
                    theme::ACCENT,
                );
            }
            let text_x = mark_x + s(theme::MENU_MARK_COLUMN) as f32 + s(theme::SPACE_2) as f32;
            let color = if entry.enabled {
                theme::INK
            } else {
                theme::INK_2
            };
            let tail = if entry.kind == Kind::Submenu {
                s(theme::SPACE_2) + s(theme::ICON_SIZE_BUTTON)
            } else {
                s(theme::SPACE_3)
            };
            let limit = (row.right() - tail as f32 - text_x) as i32;
            canvas.draw_text(
                &entry.label,
                label_style(self.dpi),
                text_x,
                middle,
                Some(limit),
                color,
            );
            if let Some(hint) = &entry.hint {
                let (w, _) = measure_text(hint, hint_style(self.dpi));
                canvas.draw_text(
                    hint,
                    hint_style(self.dpi),
                    row.right() - s(theme::SPACE_3) as f32 - w as f32,
                    middle,
                    None,
                    theme::INK_2,
                );
            }
            if entry.kind == Kind::Submenu {
                icons::draw(
                    &mut canvas,
                    Icon::ChevronRight,
                    row.right() - s(theme::SPACE_2) as f32 - icon,
                    middle - icon / 2.0,
                    icon,
                    theme::INK_2,
                );
            }
        }
        canvas
    }
}

/// Сколько ждать второй цифры двузначного номера.
pub const NUMBER_CHORD_MS: u64 = 1000;

/// Набор номера пункта цифрами: первая цифра сразу выбирает свой пункт, вторая в пределах
/// `NUMBER_CHORD_MS` — двузначный номер, если такой пункт есть, иначе начинает номер заново.
#[derive(Debug, Default)]
pub struct NumberInput {
    /// Первая цифра и когда она нажата.
    first: Option<(usize, Duration)>,
}

impl NumberInput {
    pub fn new() -> NumberInput {
        NumberInput::default()
    }

    /// `count` — сколько пунктов с номерами в уровне. Возвращает номер для подсветки.
    pub fn on_digit(&mut self, digit: u8, at: Duration, count: usize) -> Option<usize> {
        let digit = digit as usize;
        let chord = Duration::from_millis(NUMBER_CHORD_MS);
        if let Some((first, when)) = self.first.take() {
            let number = first * 10 + digit;
            if at.saturating_sub(when) < chord && number <= count {
                return Some(number);
            }
        }
        if digit == 0 {
            return None;
        }
        self.first = Some((digit, at));
        (digit <= count).then_some(digit)
    }

    pub fn reset(&mut self) {
        self.first = None;
    }
}

/// Сколько подменю ждёт курсор, идущий к нему по диагонали через соседние пункты.
pub const SUBMENU_GRACE_MS: u64 = 300;

/// Лежит ли точка в треугольнике между `apex` (где курсор покинул пункт-подменю) и ближним
/// к нему краем подменю `sub = (left, top, right, bottom)`.
pub fn in_safe_triangle(apex: (i32, i32), sub: (i32, i32, i32, i32), point: (i32, i32)) -> bool {
    let (left, top, right, bottom) = sub;
    // ближний край подменю: левый, если оно справа от вершины, иначе правый
    let edge = if left >= apex.0 { left } else { right };
    let corners = [apex, (edge, top), (edge, bottom)];
    let cross = |a: (i32, i32), b: (i32, i32), p: (i32, i32)| {
        (b.0 - a.0) as i64 * (p.1 - a.1) as i64 - (b.1 - a.1) as i64 * (p.0 - a.0) as i64
    };
    let sides = [
        cross(corners[0], corners[1], point),
        cross(corners[1], corners[2], point),
        cross(corners[2], corners[0], point),
    ];
    let negative = sides.iter().any(|&d| d < 0);
    let positive = sides.iter().any(|&d| d > 0);
    !(negative && positive)
}

/// Куда ставить подменю относительно левого верхнего угла корневого меню: `(dx, dy)`.
pub fn submenu_offset(root: &Panel, row: usize, sub: &Panel) -> (i32, i32) {
    let overlap = scale(theme::SPACE_1, root.dpi);
    let (top, _) = root.row(row);
    let _ = sub;
    (root.width - overlap, top - scale(theme::SPACE_1, root.dpi))
}

/// Картинка меню как оно выглядит на экране: корень и, если указано, подменю рядом.
pub fn preview(
    state: &MenuState,
    hover_row: Option<usize>,
    open: Option<usize>,
    dpi: i32,
) -> Canvas {
    let root = Panel::new(entries(state), dpi, i32::MAX);
    let hover = Hover {
        current: hover_row,
        open,
    };
    let root_canvas = root.paint(hover);
    let mut sub_canvas = None;
    if let Some(i) = open {
        let sub = Panel::new(root.entries[i].children.clone(), dpi, i32::MAX);
        let (dx, dy) = submenu_offset(&root, i, &sub);
        // живое подменю открывается с наведением на первом пункте
        let hover = Hover {
            current: sub.entries.iter().position(Entry::selectable),
            open: None,
        };
        sub_canvas = Some((sub.paint(hover), dx, dy));
    }
    let (w, h) = sub_canvas.as_ref().map_or((0, 0), |(c, dx, dy)| {
        (c.width as i32 + dx, c.height as i32 + dy)
    });
    let width = (root_canvas.width as i32).max(w) as usize;
    let height = (root_canvas.height as i32).max(h) as usize;
    let mut canvas = Canvas::new(width, height);
    canvas.draw_canvas(&root_canvas, 0, 0);
    if let Some((sub, dx, dy)) = sub_canvas {
        canvas.draw_canvas(&sub, dx, dy);
    }
    canvas
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::lang::Language;

    fn state() -> MenuState {
        MenuState {
            hotkey: "Правый Ctrl".into(),
            menu_hotkey: None,
            autostart: true,
            memory_mode: MemoryMode::KeepLoaded,
            microphone: None,
            devices: vec!["Гарнитура".into()],
            language: Language::Ru,
        }
    }

    fn ms(value: u64) -> Duration {
        Duration::from_millis(value)
    }

    fn panel_of(kinds: &[bool]) -> Panel {
        // true — пункт, false — разделитель
        let entries = kinds
            .iter()
            .map(|&item| {
                if item {
                    Entry::item("x", TrayCommand::Exit)
                } else {
                    Entry::separator()
                }
            })
            .collect();
        Panel::new(entries, 96, i32::MAX)
    }

    #[test]
    fn root_lists_settings_last_and_keys_inside_settings() {
        crate::lang::set(Language::Ru);
        let root = entries(&state());
        let labels: Vec<&str> = root.iter().map(|e| e.label.as_str()).collect();
        assert_eq!(
            labels,
            [
                "Микрофон",
                "Режим памяти",
                "Запускать вместе с Windows",
                "Язык (Language)",
                "Настройки",
                "",
                "Выход"
            ]
        );
        assert_eq!(root[5].kind, Kind::Separator);
        assert_eq!(root[4].kind, Kind::Submenu);
        let keys = &root[4].children;
        assert_eq!(keys.len(), 2);
        assert_eq!(keys[0].label, "Клавиша диктовки…");
        assert_eq!(keys[0].action, Some(TrayCommand::ChangeHotkey));
        assert_eq!(keys[0].hint.as_deref(), Some("Правый Ctrl"));
        assert_eq!(keys[1].label, "Клавиша меню…");
        assert_eq!(keys[1].action, Some(TrayCommand::ChangeMenuHotkey));
        assert_eq!(keys[1].hint.as_deref(), Some("не задана"));

        let mut named = state();
        named.menu_hotkey = Some("Ctrl + Alt + M".into());
        assert_eq!(
            entries(&named)[4].children[1].hint.as_deref(),
            Some("Ctrl + Alt + M")
        );
    }

    #[test]
    fn numbers_skip_separators_and_count_from_one() {
        let root = Panel::new(entries(&state()), 96, i32::MAX);
        let numbers: Vec<Option<usize>> = (0..7).map(|i| root.number(i)).collect();
        assert_eq!(
            numbers,
            [Some(1), Some(2), Some(3), Some(4), Some(5), None, Some(6)]
        );
        assert_eq!(root.index_of(6), Some(6));
        assert_eq!(root.index_of(5), Some(4));
        assert_eq!(root.index_of(0), None);
        assert_eq!(root.index_of(7), None);

        let panel = panel_of(&[false, true, false, true]);
        assert_eq!(panel.number(0), None);
        assert_eq!(panel.number(1), Some(1));
        assert_eq!(panel.number(3), Some(2));
        assert_eq!(panel.index_of(2), Some(3));
    }

    #[test]
    fn disabled_item_keeps_its_number() {
        let mut gone = state();
        gone.microphone = Some("Ушедший".into());
        let root = entries(&gone);
        let sub = Panel::new(root[0].children.clone(), 96, i32::MAX);
        // системный, гарнитура, отключённый
        assert!(!sub.entries[2].enabled);
        assert_eq!(sub.number(2), Some(3));
    }

    #[test]
    fn number_column_fits_two_digits() {
        for dpi in [96, 144, 192] {
            let (w, _) = measure_text("10", hint_style(dpi));
            assert!(w <= scale(theme::MENU_NUMBER_COLUMN, dpi), "{dpi}: {w}");
        }
    }

    #[test]
    fn single_digit_picks_its_item_and_zero_or_missing_pick_nothing() {
        let mut input = NumberInput::new();
        assert_eq!(input.on_digit(3, ms(0), 6), Some(3));
        assert_eq!(input.on_digit(0, ms(5000), 6), None);
        assert_eq!(input.on_digit(9, ms(10000), 6), None);
        // в уровне меньше десяти пунктов вторая цифра — новый номер
        assert_eq!(input.on_digit(1, ms(20000), 6), Some(1));
        assert_eq!(input.on_digit(2, ms(20100), 6), Some(2));
    }

    #[test]
    fn second_digit_within_a_second_makes_two_digit_number() {
        let mut input = NumberInput::new();
        assert_eq!(input.on_digit(1, ms(0), 12), Some(1));
        assert_eq!(input.on_digit(2, ms(999), 12), Some(12));
        // после двузначного номера следующая цифра начинает заново
        assert_eq!(input.on_digit(1, ms(1200), 12), Some(1));
        assert_eq!(input.on_digit(0, ms(1300), 12), Some(10));
    }

    #[test]
    fn late_or_impossible_second_digit_starts_new_number() {
        let mut input = NumberInput::new();
        assert_eq!(input.on_digit(1, ms(0), 12), Some(1));
        assert_eq!(input.on_digit(2, ms(1000), 12), Some(2));
        // 13 нет — «3» сама по себе
        let mut input = NumberInput::new();
        assert_eq!(input.on_digit(1, ms(0), 12), Some(1));
        assert_eq!(input.on_digit(3, ms(100), 12), Some(3));
        // 23 нет, и «0» после «2» не даёт 20 — ничего не меняется
        let mut input = NumberInput::new();
        assert_eq!(input.on_digit(2, ms(0), 12), Some(2));
        assert_eq!(input.on_digit(0, ms(100), 12), None);
        // сброс забывает первую цифру
        let mut input = NumberInput::new();
        assert_eq!(input.on_digit(1, ms(0), 12), Some(1));
        input.reset();
        assert_eq!(input.on_digit(1, ms(100), 12), Some(1));
    }

    #[test]
    fn safe_triangle_covers_path_to_submenu_only() {
        // курсор покинул пункт в (100, 50); подменю справа: x 200..300, y 0..200
        let sub = (200, 0, 300, 200);
        let apex = (100, 50);
        assert!(in_safe_triangle(apex, sub, (150, 60)));
        assert!(in_safe_triangle(apex, sub, (190, 150)));
        assert!(in_safe_triangle(apex, sub, (150, 30)));
        // в сторону от подменю
        assert!(!in_safe_triangle(apex, sub, (90, 60)));
        // круто вниз — к соседнему пункту, а не к подменю
        assert!(!in_safe_triangle(apex, sub, (110, 120)));
        // подменю слева (раскрылось влево)
        let left = (0, 0, 80, 200);
        assert!(in_safe_triangle(apex, left, (90, 60)));
        assert!(!in_safe_triangle(apex, left, (150, 60)));
    }
}
