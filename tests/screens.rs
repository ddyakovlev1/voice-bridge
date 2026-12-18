//! Картинки интерфейса для проверки глазами: меню, индикатор во всех состояниях, значок.
//! Файлы ложатся в `tests/screens/` (в git не коммитятся). Заодно проверяются размеры и цвета.

mod common;

use common::save;
use voice_bridge::config::MemoryMode;
use voice_bridge::ignore::Program;
use voice_bridge::lang::Language;
use voice_bridge::overlay::{self, BARS, Frame, OverlayState, Tone};
use voice_bridge::theme::{self, Canvas};
use voice_bridge::tray::{self, MenuState};

fn menu_state() -> MenuState {
    MenuState {
        hotkey: "Правый Ctrl".to_string(),
        menu_hotkey: None,
        autostart: true,
        memory_mode: MemoryMode::KeepLoaded,
        microphone: Some("Микрофон (Realtek High Definition Audio)".to_string()),
        devices: vec![
            "Микрофон (Realtek High Definition Audio)".to_string(),
            "Гарнитура (USB Audio Device)".to_string(),
        ],
        language: Language::Ru,
        ignore_until_reboot: false,
        ignored_apps: 0,
    }
}

fn levels() -> [f32; BARS] {
    std::array::from_fn(|i| {
        ((i as f32 * 0.55).sin().abs() * 0.8 + 0.1) * (i as f32 / BARS as f32 * 0.6 + 0.4)
    })
}

fn frame<'a>(
    state: &'a OverlayState,
    levels: &'a [f32; BARS],
    keys: &'a [String],
    dpi: i32,
) -> Frame<'a> {
    Frame {
        state,
        levels,
        keys,
        spin: 0.0,
        dpi,
        max_width: 1200,
    }
}

// ---------- меню ----------

#[test]
fn menu_has_fixed_item_height_and_hover_fill() {
    let state = menu_state();
    let plain = tray::menu_preview(&state, None, None, 96);
    // 7 пунктов по 30, разделитель 1 + 2×4, поля 4 + 4, тень 24 с каждой стороны
    assert_eq!(plain.height, 7 * 30 + 9 + 8 + 2 * 24);
    assert!(plain.width >= 220 + 2 * 24);

    let m = 24usize;
    let probe_x = plain.width - m - 8; // справа в строке, где нет ни текста, ни значка
    let row0_y = m + 4 + 15;
    assert_eq!(plain.pixel(probe_x, row0_y), theme::SURFACE);

    let hovered = tray::menu_preview(&state, Some(0), None, 96);
    assert_eq!(hovered.pixel(probe_x, row0_y), theme::SURFACE_2);
    // соседний пункт не тронут
    assert_eq!(hovered.pixel(probe_x, row0_y + 30), theme::SURFACE);
    save("menu.png", &hovered, theme::SURFACE_3, 2);
}

/// Колонки строки меню при 96 DPI от левого края картинки: значок стрелки подменю (его чернила
/// начинаются у отступа строки) и правее — однозначные номера.
const ARROW_COLUMN: std::ops::Range<usize> = 24 + 4 + 2..24 + 4 + 2 + 16;
const NUMBER_COLUMN: std::ops::Range<usize> = 24 + 4 + 19..24 + 4 + 28;

/// Колонка галочки у правого края строки картинки шириной `width` (отступ справа 8).
fn mark_column(width: usize) -> std::ops::Range<usize> {
    let row_right = width - 24 - 4;
    row_right - 8 - 16..row_right - 8
}

/// Оранжевые пиксели галочки в прямоугольнике.
fn accent_pixels(image: &Canvas, xs: std::ops::Range<usize>, ys: std::ops::Range<usize>) -> usize {
    let mut accent = 0;
    for y in ys {
        for x in xs.clone() {
            let p = image.pixel(x, y);
            if p.a > 200 && p.r > 200 && p.g > 90 && p.g < 160 && p.b < 80 {
                accent += 1;
            }
        }
    }
    accent
}

#[test]
fn menu_marks_checked_items_with_accent_check_at_the_right_edge() {
    let state = menu_state();
    let image = tray::menu_preview(&state, None, None, 96);
    let marks = mark_column(image.width);
    // пункт «Запускать вместе с Windows» — третий, включён
    let m = 24usize;
    let row2_top = m + 4 + 2 * 30;
    let accent = accent_pixels(&image, marks.clone(), row2_top..row2_top + 30);
    assert!(
        accent >= 6,
        "в колонке отметки справа нет оранжевой галочки: {accent} пикселей"
    );
    // слева, где раньше стояла галочка, её нет
    let left = accent_pixels(&image, 24..image.width / 2, row2_top..row2_top + 30);
    assert_eq!(left, 0, "галочка осталась слева");
    // у подменю «Микрофон» колонка пуста
    let mut lit = 0;
    for y in m + 4..m + 4 + 30 {
        for x in marks.clone() {
            if image.pixel(x, y) != theme::SURFACE {
                lit += 1;
            }
        }
    }
    assert_eq!(lit, 0, "колонка отметки не пуста");
}

/// Подменю слева от корня: ширина подменю и верхний край строки `item` подменю пункта `root_row`.
fn left_submenu(image_width: usize, root_only_width: usize) -> (usize, std::ops::Range<usize>) {
    // корень сдвинут вправо на ширину подменю минус заход на корень (4)
    let sub_width = image_width - root_only_width + 4;
    let sub_canvas_width = sub_width + 2 * 24;
    (sub_canvas_width, mark_column(sub_canvas_width))
}

#[test]
fn submenus_open_to_the_left_with_checks_at_their_right_edge() {
    let state = menu_state();
    let root_only = tray::menu_preview(&state, None, None, 96);
    // (пункт корня, номер отмеченной строки подменю, номера неотмеченных)
    for (root_row, checked, unchecked) in [(0usize, 1usize, &[0usize, 2][..]), (3, 0, &[1][..])] {
        let open = tray::menu_preview(&state, None, Some(root_row), 96);
        assert!(
            open.width > root_only.width,
            "подменю добавило ширину слева"
        );
        let (_, marks) = left_submenu(open.width, root_only.width);
        let top = |item: usize| 28 + 30 * root_row + 30 * item;
        let ok = accent_pixels(&open, marks.clone(), top(checked)..top(checked) + 30);
        assert!(
            ok >= 6,
            "подменю {root_row}: нет галочки у отмеченной строки"
        );
        for &item in unchecked {
            let none = accent_pixels(&open, marks.clone(), top(item)..top(item) + 30);
            assert_eq!(
                none, 0,
                "подменю {root_row}: лишняя галочка в строке {item}"
            );
        }
        // корень остался справа: его строка «Запускать с Windows» с галочкой на правом краю
        let shift = open.width - root_only.width;
        let root_marks = mark_column(open.width);
        let row2 = 24 + 4 + 2 * 30;
        assert!(
            accent_pixels(&open, root_marks, row2..row2 + 30) >= 6,
            "{shift}"
        );
    }
}

#[test]
fn menu_arrows_sit_left_of_numbers_and_point_left() {
    let state = menu_state();
    let image = tray::menu_preview(&state, None, None, 96);
    let m = 24usize;
    let row_top = |row: usize| {
        if row > 6 {
            m + 4 + 6 * 30 + 9 + (row - 7) * 30
        } else {
            m + 4 + row * 30
        }
    };
    // 0 Микрофон, 1 Режим памяти, 3 Язык, 4 Настройки, 5 игнор — со стрелкой; 2 и 7 — без
    for row in [0, 1, 3, 4, 5] {
        let top = row_top(row);
        let mid = top as f32 + 14.5;
        let lit: Vec<(usize, usize)> = (top..top + 30)
            .flat_map(|y| ARROW_COLUMN.map(move |x| (x, y)))
            .filter(|&(x, y)| {
                let p = image.pixel(x, y);
                p != theme::SURFACE && p.a > 128 && (p.r as i32 - p.g as i32).abs() <= 12
            })
            .collect();
        assert!(lit.len() >= 8, "у строки {row} нет стрелки: {}", lit.len());
        let min_x = lit.iter().map(|p| p.0).min().unwrap();
        let max_x = lit.iter().map(|p| p.0).max().unwrap();
        let spread = |x: usize| {
            let ys: Vec<f32> = lit
                .iter()
                .filter(|p| p.0 == x)
                .map(|p| (p.1 as f32 - mid).abs())
                .collect();
            ys.iter().sum::<f32>() / ys.len() as f32
        };
        assert!(
            spread(min_x) < 2.5 && spread(max_x) > 3.0,
            "строка {row}: стрелка смотрит не влево ({} у вершины, {} у концов)",
            spread(min_x),
            spread(max_x)
        );
        // стрелка целиком левее колонки номера
        assert!(max_x < NUMBER_COLUMN.start, "строка {row}");
    }
    for row in [2, 7] {
        let top = row_top(row);
        for y in top..top + 30 {
            for x in ARROW_COLUMN {
                assert_eq!(
                    image.pixel(x, y),
                    theme::SURFACE,
                    "у строки {row} нет стрелки"
                );
            }
        }
    }
}

/// Серые пиксели номера в колонке номера строки `row` (строки по 30, разделитель после пятой)
/// и самый правый из них.
fn number_pixels(image: &Canvas, row: usize, fill: theme::Color) -> (usize, usize) {
    let m = 24usize;
    // разделитель (строка 6) ниже пункта: 9 вместо 30
    let top = if row > 6 {
        m + 4 + 6 * 30 + 9 + (row - 7) * 30
    } else {
        m + 4 + row * 30
    };
    let (mut count, mut right) = (0, 0);
    for y in top + 4..top + 26 {
        for x in NUMBER_COLUMN {
            let p = image.pixel(x, y);
            if p != fill {
                // текст серый: каналы равны с точностью сглаживания
                let spread = p.r.max(p.g).max(p.b) - p.r.min(p.g).min(p.b);
                assert!(spread <= 12, "номер не серый: {p:?} в строке {row}");
                count += 1;
                right = right.max(x);
            }
        }
    }
    (count, right)
}

#[test]
fn menu_numbers_items_in_grey_column_right_of_arrow() {
    let state = menu_state();
    let image = tray::menu_preview(&state, None, None, 96);
    // строки 0–5 — пункты 1–6, 7 — «Выход» (7); разделитель номера не получает
    for row in [0, 1, 2, 3, 4, 5, 7] {
        let (count, right) = number_pixels(&image, row, theme::SURFACE);
        assert!(count >= 6, "у строки {row} нет номера: {count}");
        assert!(
            right + 4 >= NUMBER_COLUMN.end,
            "номер строки {row} не прижат вправо: {right}"
        );
    }
    // на подсвеченной строке номер виден
    let hovered = tray::menu_preview(&state, Some(0), None, 96);
    let (count, _) = number_pixels(&hovered, 0, theme::SURFACE_2);
    assert!(count >= 6, "номер на подсветке не виден: {count}");
}

#[test]
fn menu_screens_with_submenus_at_several_scales() {
    let state = menu_state();
    save(
        "menu-root.png",
        &tray::menu_preview(&state, None, None, 96),
        theme::SURFACE_3,
        2,
    );
    for (dpi, tag) in [(96, "100"), (144, "150"), (192, "200")] {
        let zoom = if dpi == 96 { 2 } else { 1 };
        save(
            &format!("menu-mic-{tag}.png"),
            &tray::menu_preview(&state, Some(0), Some(0), dpi),
            theme::SURFACE_3,
            zoom,
        );
        save(
            &format!("menu-settings-{tag}.png"),
            &tray::menu_preview(&state, Some(4), Some(4), dpi),
            theme::SURFACE_3,
            zoom,
        );
    }
    save(
        "menu-memory.png",
        &tray::menu_preview(&state, Some(1), Some(1), 96),
        theme::SURFACE_3,
        2,
    );
    save(
        "menu-ignore.png",
        &tray::menu_preview(&state, Some(5), Some(5), 96),
        theme::SURFACE_3,
        2,
    );
    let mut other = menu_state();
    other.microphone = Some("Ушедший микрофон".to_string());
    other.menu_hotkey = Some("Ctrl + Alt + M".to_string());
    other.autostart = false;
    other.memory_mode = MemoryMode::UnloadIdle;
    save(
        "menu-mic-missing.png",
        &tray::menu_preview(&other, Some(0), Some(0), 96),
        theme::SURFACE_3,
        2,
    );
    save(
        "menu-settings-assigned.png",
        &tray::menu_preview(&other, Some(4), Some(4), 96),
        theme::SURFACE_3,
        2,
    );
}

#[test]
fn ignored_apps_screens_include_selection_empty_and_scrolled_lists() {
    let programs: Vec<Program> = (0..12)
        .map(|index| Program {
            name: format!("Программа {index}"),
            key: format!(r"C:\Apps\program-{index:02}.exe"),
        })
        .collect();
    let selected = [r"c:\apps\program-01.exe".to_string()];
    save(
        "ignore-apps-96.png",
        &tray::ignore_apps_preview(&programs, &selected, Some(0), 0, 96),
        theme::SURFACE_3,
        2,
    );
    save(
        "ignore-apps-scrolled-144.png",
        &tray::ignore_apps_preview(&programs, &selected, Some(8), 4, 144),
        theme::SURFACE_3,
        1,
    );
    save(
        "ignore-apps-empty.png",
        &tray::ignore_apps_preview(&[], &[], None, 0, 96),
        theme::SURFACE_3,
        2,
    );
}

// ---------- индикатор ----------

/// Имя файла, состояние, громкость, зажатые клавиши, угол загрузки, DPI.
type Case = (
    &'static str,
    OverlayState,
    [f32; BARS],
    Vec<String>,
    f32,
    i32,
);

#[test]
fn pill_sizes_follow_content_and_scale() {
    let l = levels();
    let rec = OverlayState::Recording { level: 0.4 };
    // 8 столбиков по 3 px с зазором 3: 20 (значок) + 10 (зазор) + 45 (полоса) + 2×16 (поля)
    assert_eq!(overlay::pill_size(&frame(&rec, &l, &[], 96)), (107, 44));
    assert_eq!(overlay::pill_size(&frame(&rec, &l, &[], 144)), (160, 66));
    assert_eq!(overlay::pill_size(&frame(&rec, &l, &[], 192)), (214, 88));

    let a = overlay::render(&frame(&rec, &l, &[], 96));
    let m = overlay::margin(96) as usize;
    assert_eq!((a.width, a.height), (107 + 2 * m, 44 + 2 * m));
    let b = overlay::render(&frame(&rec, &l, &[], 192));
    assert_eq!(b.height, 88 + 2 * overlay::margin(192) as usize);

    // короткое сообщение — тоже по тексту, без пустого хвоста
    let short = OverlayState::Message("Скопировано".into());
    assert!(overlay::pill_size(&frame(&short, &l, &[], 96)).0 < 220);

    // пилюля тёмная surface, тень вокруг мягкая и не закрывает окно
    let middle = a.height / 2;
    assert_eq!(a.pixel(a.width - m - 3, middle), theme::SURFACE);
    assert!(a.pixel(0, 0).a < 3, "угол поля прозрачен");

    // длинный текст ужимается до максимума, а не вылезает за экран
    let long = OverlayState::Message("Очень длинное сообщение об ошибке ".repeat(8));
    let mut f = frame(&long, &l, &[], 96);
    f.max_width = 400;
    assert_eq!(overlay::render(&f).width, 400 + 2 * m);
}

#[test]
fn capture_grows_with_keycaps_and_errors_use_danger() {
    let l = levels();
    let capture = OverlayState::Capture;
    let empty = overlay::pill_size(&frame(&capture, &l, &[], 96)).0;
    let one = ["Левый Ctrl".to_string()];
    let two = [
        "Левый Ctrl".to_string(),
        "Левый Alt".to_string(),
        "K".to_string(),
    ];
    let w1 = overlay::pill_size(&frame(&capture, &l, &one, 96)).0;
    let w3 = overlay::pill_size(&frame(&capture, &l, &two, 96)).0;
    assert!(w3 > w1, "{w3} > {w1}");
    assert!(w1 >= 220 && empty >= 220);

    assert_eq!(overlay::tone_of("Не удалось открыть микрофон"), Tone::Error);
    assert_eq!(
        overlay::tone_of("Горячая клавиша: Правый Ctrl"),
        Tone::Notice
    );

    // сообщение об ошибке рисуется цветом danger
    let error = OverlayState::Message("Микрофон недоступен".to_string());
    let image = overlay::render(&frame(&error, &l, &[], 96));
    let mut danger = 0;
    // только текст: правее значка (поле 24 + отступ 16 + значок 20 + зазор 10)
    for y in 0..image.height {
        for x in 70..image.width {
            let p = image.pixel(x, y);
            if p.a == 255 && p.r > 230 && (100..120).contains(&p.g) && (90..105).contains(&p.b) {
                danger += 1;
            }
        }
    }
    assert!(
        danger > 15,
        "текст сообщения об ошибке не цвета danger: {danger}"
    );
}

#[test]
fn overlay_screens_all_states() {
    let l = levels();
    let quiet = [0.0f32; BARS];
    let keys2 = ["Левый Ctrl".to_string(), "Левый Alt".to_string()];
    let keys3 = [
        "Правый Ctrl".to_string(),
        "Колесо вверх".to_string(),
        "Левая кнопка мыши".to_string(),
    ];
    let cases: Vec<Case> = vec![
        (
            "recording",
            OverlayState::Recording { level: 0.4 },
            l,
            vec![],
            0.0,
            96,
        ),
        (
            "recording-quiet",
            OverlayState::Recording { level: 0.0 },
            quiet,
            vec![],
            0.0,
            96,
        ),
        (
            "processing",
            OverlayState::Processing,
            quiet,
            vec![],
            0.0,
            96,
        ),
        (
            "processing-spin",
            OverlayState::Processing,
            quiet,
            vec![],
            2.4,
            96,
        ),
        ("loading", OverlayState::Loading, quiet, vec![], 4.0, 96),
        ("capture", OverlayState::Capture, quiet, vec![], 0.0, 96),
        (
            "capture-keys",
            OverlayState::Capture,
            quiet,
            keys2.to_vec(),
            0.0,
            96,
        ),
        (
            "capture-keys3",
            OverlayState::Capture,
            quiet,
            keys3.to_vec(),
            0.0,
            96,
        ),
        (
            "message-error",
            OverlayState::Message("Не нашёл микрофон — проверьте подключение".into()),
            quiet,
            vec![],
            0.0,
            96,
        ),
        (
            "message-notice",
            OverlayState::Message("Горячая клавиша: Правый Ctrl".into()),
            quiet,
            vec![],
            0.0,
            96,
        ),
        (
            "message-copied",
            OverlayState::Message("Скопировано, Ctrl+V".into()),
            quiet,
            vec![],
            0.0,
            96,
        ),
        (
            "recording-150",
            OverlayState::Recording { level: 0.4 },
            l,
            vec![],
            0.0,
            144,
        ),
        (
            "processing-200",
            OverlayState::Processing,
            quiet,
            vec![],
            0.0,
            192,
        ),
    ];
    for (name, state, levels, keys, spin, dpi) in cases {
        let mut f = frame(&state, &levels, &keys, dpi);
        f.spin = spin;
        let zoom = if dpi == 96 { 3 } else { 2 };
        save(
            &format!("overlay-{name}.png"),
            &overlay::render(&f),
            theme::SURFACE_3,
            zoom,
        );
    }
}

// ---------- значок ----------

#[test]
fn tray_icon_is_graphite_tile_with_accent_mic_on_every_size() {
    for size in [16usize, 20, 24, 32, 48] {
        let icon = tray::icon_image(size, false);
        assert_eq!((icon.width, icon.height), (size, size));
        // угол скруглён и прозрачен, середина боковой грани — плитка surface-2
        assert!(icon.pixel(0, 0).a < 40, "{size}: угол не скруглён");
        assert_eq!(icon.pixel(1, size / 2).a, 255, "{size}");
        assert_eq!(icon.pixel(1, size / 2).r, theme::SURFACE_2.r, "{size}");
        // знак: есть пиксели цвета accent
        let accent = (0..size * size)
            .filter(|i| {
                let p = icon.pixel(i % size, i / size);
                p.a == 255 && p.r > 170 && p.b < 60
            })
            .count();
        assert!(accent >= size / 2, "{size}: знака почти нет ({accent})");
    }
    assert_eq!(tray::icon_size_for_dpi(96), 16);
    assert_eq!(tray::icon_size_for_dpi(120), 20);
    assert_eq!(tray::icon_size_for_dpi(144), 24);
    assert_eq!(tray::icon_size_for_dpi(168), 32);
    assert_eq!(tray::icon_size_for_dpi(192), 32);
}

#[test]
fn icon_screens() {
    let sizes = [16usize, 20, 24, 32, 48];
    for size in sizes {
        save(
            &format!("icon-{size}.png"),
            &tray::icon_image(size, false),
            theme::BG,
            1,
        );
    }
    // лист: каждый размер на тёмной и на светлой панели задач, и в увеличении
    let gap = 8usize;
    let width = sizes.iter().map(|s| s * 6 + gap).sum::<usize>() + gap;
    let mut sheet = Canvas::new(width, 48 * 6 * 2 + gap * 3);
    let mut x = gap;
    for size in sizes {
        for (row, error) in [(0usize, false), (1, true)] {
            let icon = tray::icon_image(size, error);
            let mut big = Canvas::new(size * 6, size * 6);
            for (i, p) in icon.pixels.iter().enumerate() {
                for dy in 0..6 {
                    for dx in 0..6 {
                        big.pixels[((i / size) * 6 + dy) * size * 6 + (i % size) * 6 + dx] = *p;
                    }
                }
            }
            sheet.draw_canvas(&big, x as i32, (gap + row * (48 * 6 + gap)) as i32);
        }
        x += size * 6 + gap;
    }
    save("icons-sheet.png", &sheet, theme::BG, 1);
    // реальный размер на панелях: тёмная и светлая
    let mut strip = Canvas::new(sizes.iter().sum::<usize>() + gap * 6, 48 + 2 * gap);
    let mut x = gap;
    for size in sizes {
        strip.draw_canvas(&tray::icon_image(size, false), x as i32, gap as i32);
        x += size + gap;
    }
    save("icons-strip-dark.png", &strip, theme::BG, 4);
    save("icons-strip-light.png", &strip, theme::INK, 4);
}

#[test]
fn text_pills_hug_their_text_and_stay_centered() {
    let l = levels();
    for state in [
        OverlayState::Processing,
        OverlayState::Loading,
        OverlayState::Message("Скопировано, Ctrl+V".into()),
    ] {
        for dpi in [96, 144, 192] {
            let f = frame(&state, &l, &[], dpi);
            let (width, height) = overlay::pill_size(&f);
            let image = overlay::render(&f);
            let m = overlay::margin(dpi);
            // столбцы, где есть значок или текст (заметно светлее подложки)
            let inked: Vec<i32> = (m + 3..m + width - 3)
                .filter(|&x| {
                    (m + height / 4..m + height * 3 / 4).any(|y| {
                        let p = image.pixel(x as usize, y as usize);
                        p.r.max(p.g).max(p.b) > theme::SURFACE.r + 40
                    })
                })
                .collect();
            let left = inked[0] - m;
            let right = m + width - 1 - inked[inked.len() - 1];
            assert!(
                (left - right).abs() <= 4 * dpi / 96,
                "{state:?} {dpi}: слева {left}, справа {right}, ширина {width}"
            );
        }
    }
}

/// Группы колонок с чернилами в строке (по цвету не отличаем): `(первая, последняя)` колонка
/// каждой группы; группы разделены не менее чем `min_gap` пустыми колонками.
fn ink_groups(
    image: &Canvas,
    top: usize,
    from: usize,
    to: usize,
    fill: theme::Color,
    min_gap: usize,
) -> Vec<(usize, usize)> {
    let mut groups: Vec<(usize, usize)> = Vec::new();
    for x in from..to {
        let inked = (top + 4..top + 26).any(|y| {
            let p = image.pixel(x, y);
            p != fill && p.a > 0 && {
                // слабые полутона сглаживания не считаем чернилами
                let d = |a: u8, b: u8| (a as i32 - b as i32).abs();
                d(p.r, fill.r).max(d(p.g, fill.g)).max(d(p.b, fill.b)) > 40
            }
        });
        if !inked {
            continue;
        }
        match groups.last_mut() {
            Some(last) if x - last.1 <= min_gap => last.1 = x,
            _ => groups.push((x, x)),
        }
    }
    groups
}

#[test]
fn gap_between_arrow_and_number_equals_gap_between_number_and_label() {
    let state = menu_state();
    let image = tray::menu_preview(&state, None, None, 96);
    let m = 24usize;
    // 0 Микрофон, 1 Режим памяти, 3 Язык, 4 Настройки — со стрелкой
    for row in [0usize, 1, 3, 4] {
        let top = m + 4 + row * 30;
        let groups = ink_groups(&image, top, 24 + 4, 24 + 4 + 110, theme::SURFACE, 5);
        assert!(groups.len() >= 3, "строка {row}: группы {groups:?}");
        let (arrow, number, text) = (groups[0], groups[1], groups[2]);
        let arrow_gap = number.0 as i32 - arrow.1 as i32 - 1;
        let label_gap = text.0 as i32 - number.1 as i32 - 1;
        assert!(
            (arrow_gap - label_gap).abs() <= 2,
            "строка {row}: «стрелка — цифра» {arrow_gap} px, «цифра — название» {label_gap} px"
        );
    }
}
