//! Меню трея: модель пунктов, раскладка и отрисовка на холсте (по `components/ContextMenu.md`).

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

    vec![
        Entry::item(tr("Горячая клавиша…", "Hotkey…"), TrayCommand::ChangeHotkey)
            .hint(state.hotkey.clone()),
        Entry::submenu(tr("Микрофон", "Microphone"), microphones),
        Entry::submenu(tr("Режим памяти", "Memory mode"), memory),
        Entry::item(
            tr("Запускать вместе с Windows", "Start with Windows"),
            TrayCommand::ToggleAutostart,
        )
        .checked(state.autostart),
        Entry::submenu(tr("Язык (Language)", "Language"), languages),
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

            let mark_x = row.x + s(theme::SPACE_2) as f32;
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
