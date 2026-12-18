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

    /// Пункт-пустышка для проверки раскладки.
    #[cfg(test)]
    pub(super) fn item_for_test(label: &str) -> Entry {
        Entry::item(label, TrayCommand::Exit)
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

    let mut ignored_apps = Entry::item(
        tr("В программах…", "In apps…"),
        TrayCommand::OpenIgnoredApps,
    );
    if state.ignored_apps > 0 {
        ignored_apps = ignored_apps.hint(format!(
            "{}: {}",
            tr("выбрано", "selected"),
            state.ignored_apps
        ));
    }
    let ignore = vec![
        Entry::item(
            tr("Игнорировать", "Ignore"),
            TrayCommand::ToggleIgnoreHotkey,
        )
        .checked(state.ignore_until_reboot)
        .hint(tr("до перезагрузки", "until reboot").to_string()),
        ignored_apps,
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
        Entry::submenu(tr("Игнорирование нажатий", "Ignore key presses"), ignore),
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

/// Колонка стрелки подменю стоит левее колонки номера (`true`) или правее (`false`).
/// Порядок колонок слева меняется только этой константой.
const ARROW_BEFORE_NUMBER: bool = true;

/// Раскладка строки по горизонтали, от левого края строки; одна на `Panel::new` и `Panel::paint`.
/// Слева направо: `[стрелка] [номер]` (порядок — `ARROW_BEFORE_NUMBER`), текст, подсказка,
/// справа — колонка галочки. Стрелка и номер стоят так, что видимые зазоры «стрелка — цифра» и
/// «цифра — название» равны `gap`: у стрелки в сетке 24×24 внутренние поля (путь занимает x 9–15),
/// у цифры — прижатие вправо, поэтому берутся края чернил, а не границы колонок.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
struct Columns {
    /// Левый край значка стрелки (его размер — `ICON_SIZE_BUTTON`).
    arrow_x: i32,
    /// Левый и правый края видимой стрелки.
    arrow_ink: (i32, i32),
    number_x: i32,
    number_width: i32,
    /// Ширина одной цифры: левый край однозначного номера — `number_right - digit_width`.
    digit_width: i32,
    text_x: i32,
    /// Сколько места справа занято колонкой галочки с отступами.
    right_reserved: i32,
    mark_width: i32,
    /// Зазор между соседними колонками и между подписью и подсказкой.
    gap: i32,
}

impl Columns {
    fn new(dpi: i32) -> Columns {
        let s = |v: i32| scale(v, dpi);
        let icon = s(theme::ICON_SIZE_BUTTON);
        let (ink_left, ink_right) = (
            icon * theme::MENU_ARROW_INK_LEFT / theme::MENU_ARROW_GRID,
            icon * theme::MENU_ARROW_INK_RIGHT / theme::MENU_ARROW_GRID,
        );
        let number_width = s(theme::MENU_NUMBER_COLUMN);
        let digit_width = measure_text("0", hint_style(dpi)).0;
        let start = s(theme::SPACE_2);
        let gap = s(theme::SPACE_2);
        // у первой буквы названия свой боковой зазор: начало текста сдвигается влево на него,
        // чтобы видимый зазор «цифра — название» был равен `gap`
        let label_bearing = s(1);
        let (arrow_x, number_right, text_x) = if ARROW_BEFORE_NUMBER {
            // видимая стрелка начинается у отступа строки; однозначный номер — через `gap`
            let arrow_x = start - ink_left;
            let number_right = start + (ink_right - ink_left) + gap + digit_width;
            (arrow_x, number_right, number_right + gap - label_bearing)
        } else {
            // номер у отступа строки, за ним стрелка, за ней название
            let number_right = start + number_width;
            let arrow_x = number_right + gap - ink_left;
            (
                arrow_x,
                number_right,
                arrow_x + ink_right + gap - label_bearing,
            )
        };
        Columns {
            arrow_x,
            arrow_ink: (arrow_x + ink_left, arrow_x + ink_right),
            number_x: number_right - number_width,
            number_width,
            digit_width,
            text_x,
            right_reserved: gap + s(theme::MENU_MARK_COLUMN) + gap,
            mark_width: s(theme::MENU_MARK_COLUMN),
            gap,
        }
    }

    /// Левый край колонки галочки в строке шириной `row_width`: отступ справа такой же, как слева.
    fn mark_x(&self, row_width: i32) -> i32 {
        row_width - self.gap - self.mark_width
    }

    /// Правый край подсказки (и предел подписи, если подсказки нет).
    fn hint_right(&self, row_width: i32) -> i32 {
        row_width - self.right_reserved
    }

    /// Предел ширины подписи: до подсказки с зазором, а без неё — до колонки галочки.
    fn label_limit(&self, row_width: i32, hint_width: Option<i32>) -> i32 {
        let end = match hint_width {
            Some(w) => self.hint_right(row_width) - w - self.gap,
            None => self.hint_right(row_width),
        };
        (end - self.text_x).max(0)
    }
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
            let columns = Columns::new(dpi);
            let need = columns.text_x + label + hint + columns.right_reserved;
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

            let columns = Columns::new(self.dpi);
            let row_width = row.w as i32;
            // стрелка подменю — слева, смотрит влево
            if entry.kind == Kind::Submenu {
                icons::draw(
                    &mut canvas,
                    Icon::ChevronLeft,
                    row.x + columns.arrow_x as f32,
                    middle - icon / 2.0,
                    icon,
                    theme::INK_2,
                );
            }
            // номер — по правому краю своей колонки, серым, и у неактивного пункта тоже
            if let Some(number) = self.number(i) {
                let text = number.to_string();
                let (w, _) = measure_text(&text, hint_style(self.dpi));
                canvas.draw_text(
                    &text,
                    hint_style(self.dpi),
                    row.x + (columns.number_x + columns.number_width) as f32 - w as f32,
                    middle,
                    None,
                    theme::INK_2,
                );
            }
            // галочка — у правого края строки
            if entry.checked {
                icons::draw(
                    &mut canvas,
                    Icon::Check,
                    row.x + columns.mark_x(row_width) as f32,
                    middle - icon / 2.0,
                    icon,
                    theme::ACCENT,
                );
            }
            let color = if entry.enabled {
                theme::INK
            } else {
                theme::INK_2
            };
            let hint_width = entry
                .hint
                .as_ref()
                .map(|h| measure_text(h, hint_style(self.dpi)).0);
            canvas.draw_text(
                &entry.label,
                label_style(self.dpi),
                row.x + columns.text_x as f32,
                middle,
                Some(columns.label_limit(row_width, hint_width)),
                color,
            );
            if let (Some(hint), Some(w)) = (&entry.hint, hint_width) {
                canvas.draw_text(
                    hint,
                    hint_style(self.dpi),
                    row.x + (columns.hint_right(row_width) - w) as f32,
                    middle,
                    None,
                    theme::INK_2,
                );
            }
        }
        canvas
    }
}

/// Сколько ждать второй цифры двузначного номера.
pub const NUMBER_CHORD_MS: u64 = 1000;

/// Что делать с нажатой цифрой: подсветить пункт или, если это повтор, выбрать его как Enter.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum DigitAction {
    Highlight(usize),
    Activate(usize),
}

/// Набор номера пункта цифрами: первая цифра сразу подсвечивает свой пункт, вторая в пределах
/// `NUMBER_CHORD_MS` — двузначный номер, если такой пункт есть, иначе начинает номер заново.
/// Цифра, повторившая номер, подсвеченный предыдущей цифрой, — Enter на этом пункте.
#[derive(Debug, Default)]
pub struct NumberInput {
    /// Первая цифра и когда она нажата.
    first: Option<(usize, Duration)>,
    /// Номер, подсвеченный предыдущей цифрой.
    last: Option<usize>,
}

impl NumberInput {
    pub fn new() -> NumberInput {
        NumberInput::default()
    }

    /// `count` — сколько пунктов с номерами в уровне.
    pub fn on_digit(&mut self, digit: u8, at: Duration, count: usize) -> Option<DigitAction> {
        let digit = digit as usize;
        let chord = Duration::from_millis(NUMBER_CHORD_MS);
        if let Some((first, when)) = self.first.take() {
            let number = first * 10 + digit;
            if at.saturating_sub(when) < chord && number <= count {
                self.last = Some(number);
                return Some(DigitAction::Highlight(number));
            }
        }
        if digit == 0 {
            self.last = None;
            return None;
        }
        self.first = Some((digit, at));
        if digit > count {
            self.last = None;
            return None;
        }
        let repeat = self.last == Some(digit);
        self.last = Some(digit);
        Some(if repeat {
            DigitAction::Activate(digit)
        } else {
            DigitAction::Highlight(digit)
        })
    }

    /// Забывает набранное: другая клавиша, смена уровня или подсветки, цифра без пункта.
    pub fn reset(&mut self) {
        self.first = None;
        self.last = None;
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

/// С какой стороны от корня раскрыто подменю.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum SubmenuSide {
    Left,
    Right,
}

/// Сторона подменю: слева от корня, если там хватает места в рабочей области монитора
/// (подменю заходит на корень на `overlap`), иначе справа.
pub fn submenu_side(root_left: i32, sub_width: i32, work_left: i32, overlap: i32) -> SubmenuSide {
    if root_left - sub_width + overlap >= work_left {
        SubmenuSide::Left
    } else {
        SubmenuSide::Right
    }
}

/// Куда ставить подменю относительно левого верхнего угла корневого меню: `(dx, dy)`.
pub fn submenu_offset(root: &Panel, row: usize, sub: &Panel, side: SubmenuSide) -> (i32, i32) {
    let overlap = scale(theme::SPACE_1, root.dpi);
    let (top, _) = root.row(row);
    let dx = match side {
        SubmenuSide::Left => overlap - sub.width,
        SubmenuSide::Right => root.width - overlap,
    };
    (dx, top - scale(theme::SPACE_1, root.dpi))
}

/// Картинка меню как оно выглядит на экране: корень и, если указано, подменю слева от него.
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
        let (dx, dy) = submenu_offset(&root, i, &sub, SubmenuSide::Left);
        // живое подменю открывается с наведением на первом пункте
        let hover = Hover {
            current: sub.entries.iter().position(Entry::selectable),
            open: None,
        };
        sub_canvas = Some((sub.paint(hover), dx, dy));
    }
    // подменю слева: его левый край — начало картинки, корень сдвинут вправо
    let shift = sub_canvas.as_ref().map_or(0, |&(_, dx, _)| (-dx).max(0));
    let (w, h) = sub_canvas.as_ref().map_or((0, 0), |(c, dx, dy)| {
        (c.width as i32 + dx + shift, c.height as i32 + dy)
    });
    let width = (root_canvas.width as i32 + shift).max(w) as usize;
    let height = (root_canvas.height as i32).max(h) as usize;
    let mut canvas = Canvas::new(width, height);
    canvas.draw_canvas(&root_canvas, shift, 0);
    if let Some((sub, dx, dy)) = sub_canvas {
        canvas.draw_canvas(&sub, dx + shift, dy);
    }
    canvas
}

#[cfg(test)]
mod tests {
    use super::DigitAction::{Activate, Highlight};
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
            ignore_until_reboot: false,
            ignored_apps: 0,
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
    fn ignore_hotkey_menu_has_a_submenu_in_the_sixth_root_position() {
        crate::lang::set(Language::Ru);
        let root = entries(&state());
        assert_eq!(root[5].label, "Игнорирование нажатий");
        assert_eq!(root[5].kind, Kind::Submenu);
        assert_eq!(
            root[5]
                .children
                .iter()
                .map(|entry| entry.label.as_str())
                .collect::<Vec<_>>(),
            ["Игнорировать", "В программах…"]
        );
        let panel = Panel::new(root, 96, i32::MAX);
        assert_eq!(panel.number(5), Some(6));
        assert_eq!(panel.number(6), None);
        assert_eq!(panel.number(7), Some(7));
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
                "Игнорирование нажатий",
                "",
                "Выход"
            ]
        );
        assert_eq!(root[6].kind, Kind::Separator);
        assert_eq!(root[4].kind, Kind::Submenu);
        let keys = &root[4].children;
        assert_eq!(keys.len(), 2);
        assert_eq!(keys[0].label, "Клавиша диктовки…");
        assert_eq!(keys[0].action, Some(TrayCommand::ChangeHotkey));
        assert_eq!(keys[0].hint.as_deref(), Some("Правый Ctrl"));
        assert_eq!(keys[1].label, "Клавиша меню…");
        assert_eq!(keys[1].action, Some(TrayCommand::ChangeMenuHotkey));
        assert_eq!(keys[1].hint.as_deref(), Some("не задана"));
        assert_eq!(root[5].kind, Kind::Submenu);
        assert_eq!(
            root[5]
                .children
                .iter()
                .map(|entry| entry.label.as_str())
                .collect::<Vec<_>>(),
            ["Игнорировать", "В программах…"]
        );
        assert_eq!(
            root[5].children[0].action,
            Some(TrayCommand::ToggleIgnoreHotkey)
        );
        assert_eq!(root[5].children[0].hint.as_deref(), Some("до перезагрузки"));
        assert_eq!(
            root[5].children[1].action,
            Some(TrayCommand::OpenIgnoredApps)
        );

        let mut named = state();
        named.menu_hotkey = Some("Ctrl + Alt + M".into());
        assert_eq!(
            entries(&named)[4].children[1].hint.as_deref(),
            Some("Ctrl + Alt + M")
        );
        named.ignore_until_reboot = true;
        named.ignored_apps = 3;
        let ignore = &entries(&named)[5].children;
        assert!(ignore[0].checked);
        assert_eq!(ignore[1].hint.as_deref(), Some("выбрано: 3"));
    }

    #[test]
    fn numbers_skip_separators_and_count_from_one() {
        let root = Panel::new(entries(&state()), 96, i32::MAX);
        let numbers: Vec<Option<usize>> = (0..8).map(|i| root.number(i)).collect();
        assert_eq!(
            numbers,
            [
                Some(1),
                Some(2),
                Some(3),
                Some(4),
                Some(5),
                Some(6),
                None,
                Some(7)
            ]
        );
        assert_eq!(root.index_of(6), Some(5));
        assert_eq!(root.index_of(5), Some(4));
        assert_eq!(root.index_of(0), None);
        assert_eq!(root.index_of(7), Some(7));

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
        assert_eq!(input.on_digit(3, ms(0), 6), Some(Highlight(3)));
        assert_eq!(input.on_digit(0, ms(5000), 6), None);
        assert_eq!(input.on_digit(9, ms(10000), 6), None);
        // в уровне меньше десяти пунктов вторая цифра — новый номер
        assert_eq!(input.on_digit(1, ms(20000), 6), Some(Highlight(1)));
        assert_eq!(input.on_digit(2, ms(20100), 6), Some(Highlight(2)));
    }

    #[test]
    fn second_digit_within_a_second_makes_two_digit_number() {
        let mut input = NumberInput::new();
        assert_eq!(input.on_digit(1, ms(0), 12), Some(Highlight(1)));
        assert_eq!(input.on_digit(2, ms(999), 12), Some(Highlight(12)));
        // после двузначного номера следующая цифра начинает заново
        assert_eq!(input.on_digit(1, ms(1200), 12), Some(Highlight(1)));
        assert_eq!(input.on_digit(0, ms(1300), 12), Some(Highlight(10)));
    }

    #[test]
    fn late_or_impossible_second_digit_starts_new_number() {
        let mut input = NumberInput::new();
        assert_eq!(input.on_digit(1, ms(0), 12), Some(Highlight(1)));
        assert_eq!(input.on_digit(2, ms(1000), 12), Some(Highlight(2)));
        // 13 нет — «3» сама по себе
        let mut input = NumberInput::new();
        assert_eq!(input.on_digit(1, ms(0), 12), Some(Highlight(1)));
        assert_eq!(input.on_digit(3, ms(100), 12), Some(Highlight(3)));
        // 23 нет, и «0» после «2» не даёт 20 — ничего не меняется
        let mut input = NumberInput::new();
        assert_eq!(input.on_digit(2, ms(0), 12), Some(Highlight(2)));
        assert_eq!(input.on_digit(0, ms(100), 12), None);
        // сброс забывает первую цифру
        let mut input = NumberInput::new();
        assert_eq!(input.on_digit(1, ms(0), 12), Some(Highlight(1)));
        input.reset();
        assert_eq!(input.on_digit(1, ms(100), 12), Some(Highlight(1)));
    }

    #[test]
    fn same_digit_again_activates_each_time() {
        let mut input = NumberInput::new();
        assert_eq!(input.on_digit(3, ms(0), 6), Some(Highlight(3)));
        assert_eq!(input.on_digit(3, ms(5000), 6), Some(Activate(3)));
        assert_eq!(input.on_digit(3, ms(5100), 6), Some(Activate(3)));
        // другая цифра подсвечивает, и повтор уже её
        assert_eq!(input.on_digit(2, ms(5200), 6), Some(Highlight(2)));
        assert_eq!(input.on_digit(2, ms(5300), 6), Some(Activate(2)));
    }

    #[test]
    fn reset_or_missing_number_makes_next_digit_a_first_press() {
        let mut input = NumberInput::new();
        assert_eq!(input.on_digit(3, ms(0), 6), Some(Highlight(3)));
        input.reset();
        assert_eq!(input.on_digit(3, ms(100), 6), Some(Highlight(3)));
        // цифра без пункта забывает прошлый номер
        assert_eq!(input.on_digit(9, ms(200), 6), None);
        assert_eq!(input.on_digit(3, ms(300), 6), Some(Highlight(3)));
        assert_eq!(input.on_digit(0, ms(400), 6), None);
        assert_eq!(input.on_digit(3, ms(500), 6), Some(Highlight(3)));
    }

    #[test]
    fn double_one_is_item_eleven_within_a_second_and_enter_later() {
        let mut input = NumberInput::new();
        assert_eq!(input.on_digit(1, ms(0), 12), Some(Highlight(1)));
        assert_eq!(input.on_digit(1, ms(900), 12), Some(Highlight(11)));
        // через секунду «1», «1» — повтор: Enter на первом пункте
        let mut input = NumberInput::new();
        assert_eq!(input.on_digit(1, ms(0), 12), Some(Highlight(1)));
        assert_eq!(input.on_digit(1, ms(1500), 12), Some(Activate(1)));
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

    #[test]
    fn submenu_goes_left_when_it_fits_in_work_area_else_right() {
        // подменю шириной 200 заходит на корень на 4
        assert_eq!(submenu_side(196, 200, 0, 4), SubmenuSide::Left, "впритык");
        assert_eq!(submenu_side(500, 200, 0, 4), SubmenuSide::Left);
        assert_eq!(
            submenu_side(195, 200, 0, 4),
            SubmenuSide::Right,
            "на пиксель не хватает"
        );
        assert_eq!(submenu_side(100, 200, 0, 4), SubmenuSide::Right);
        // рабочая область второго монитора начинается не с нуля
        assert_eq!(submenu_side(1900, 200, 1920, 4), SubmenuSide::Right);
        assert_eq!(submenu_side(2200, 200, 1920, 4), SubmenuSide::Left);
    }

    #[test]
    fn submenu_offset_puts_it_beside_the_root_row() {
        let root = Panel::new(entries(&state()), 96, i32::MAX);
        let sub = Panel::new(root.entries[1].children.clone(), 96, i32::MAX);
        let (top, _) = root.row(1);
        assert_eq!(
            submenu_offset(&root, 1, &sub, SubmenuSide::Left),
            (4 - sub.width, top - 4)
        );
        assert_eq!(
            submenu_offset(&root, 1, &sub, SubmenuSide::Right),
            (root.width - 4, top - 4)
        );
    }

    #[test]
    fn row_columns_do_not_overlap_and_label_stops_before_hint_and_mark() {
        for dpi in [96, 144, 192] {
            let c = Columns::new(dpi);
            // стрелка левее цифры, цифра левее текста, галочка правее всего
            // зазоры «стрелка — цифра» и «цифра — название» равны, считая по чернилам
            let number_right = c.number_x + c.number_width;
            assert_eq!(number_right - c.digit_width - c.arrow_ink.1, c.gap, "{dpi}");
            assert_eq!(c.text_x - number_right, c.gap - scale(1, dpi), "{dpi}");
            assert!(
                c.arrow_ink.0 >= c.gap / 2,
                "стрелка не вылезает за отступ строки"
            );
            let row = 400;
            assert!(c.hint_right(row) <= c.mark_x(row));
            assert_eq!(c.mark_x(row) + c.mark_width + c.gap, row, "отступ справа");
            // с подсказкой подпись кончается до неё с зазором, без — до колонки галочки
            let hint = 90;
            let with = c.text_x + c.label_limit(row, Some(hint));
            assert!(with + c.gap + hint <= c.hint_right(row), "{dpi}");
            let without = c.text_x + c.label_limit(row, None);
            assert!(without <= c.mark_x(row), "{dpi}");
            // на очень узкой строке предел не уходит в минус
            assert_eq!(c.label_limit(10, Some(hint)), 0);
        }
    }

    #[test]
    fn panel_is_wide_enough_for_label_hint_and_mark() {
        let root = Panel::new(entries(&state()), 96, i32::MAX);
        let keys = Panel::new(root.entries[4].children.clone(), 96, i32::MAX);
        let c = Columns::new(96);
        let row = keys.width - 2 * 4;
        for entry in &keys.entries {
            let label = measure_text(&entry.label, label_style(96)).0;
            let hint = measure_text(entry.hint.as_ref().unwrap(), hint_style(96)).0;
            assert!(
                label <= c.label_limit(row, Some(hint)),
                "{}: подпись усекается при обычной ширине",
                entry.label
            );
        }
    }
}
