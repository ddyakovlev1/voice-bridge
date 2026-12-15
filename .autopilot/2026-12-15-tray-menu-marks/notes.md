# Заметки: строки меню, подменю, стрелки, галочки

Только чтение кода, ничего не менялось. Номера строк — на момент записи.

## Отрисовка строки (`src/tray/menu.rs`)

Колонки слева направо (всё через `scale(v, dpi) = (v*dpi+48)/96`):
`SPACE_2` | номер (`MENU_NUMBER_COLUMN`=16, `INK_2`, прижат вправо, `hint_style`) | `SPACE_1` | колонка галочки (`MENU_MARK_COLUMN`=16, `Icon::Check`, `ACCENT`, размер `ICON_SIZE_BUTTON`=16) | `SPACE_2` | текст (`label_style`, до `limit`) | подсказка `hint` (справа, `INK_2`, `hint_style`) | хвост: у подменю `Icon::ChevronRight` (`INK_2`), у пункта пустой отступ `SPACE_3`.

- `Panel::new` (menu.rs:206) считает ширину: `need = SPACE_2 + NUMBER_COLUMN + SPACE_1 + MARK_COLUMN + SPACE_2 + label + hint + tail`. `hint = SPACE_6 + ширина подсказки` (если есть). `tail`: подменю `SPACE_6 + ICON_SIZE_BUTTON + SPACE_2`, иначе `SPACE_3`. `width = max(inner + 2*pad, MENU_MIN_WIDTH).min(max_width)`, `pad = SPACE_1`. Высота строки `MENU_ITEM_HEIGHT`=30, разделитель `s(1) + 2*SPACE_1`.
- `Panel::paint` (menu.rs:294): `number_right = row.x + SPACE_2 + NUMBER_COLUMN`; `mark_x = number_right + SPACE_1` (галочка, если `entry.checked`); `text_x = mark_x + MARK_COLUMN + SPACE_2`; `tail` в paint для подменю `SPACE_2 + ICON_SIZE_BUTTON`, для пункта `SPACE_3`; `limit = row.right - tail - text_x` (подсказку не учитывает); подсказка рисуется от `row.right - SPACE_3 - w`; стрелка `ChevronRight` в `row.right - SPACE_2 - icon`.
- `Panel::hit` (menu.rs:283): `x < pad || x >= width - pad` -> `None` (по краям пустые полосы `pad` = `overlap` подменю).
- Размеры строки в paint и в `Panel::new` согласованы вручную, общей функции нет: при смене порядка колонок править оба места.

## Константы (`src/theme/mod.rs`)

`MENU_ITEM_HEIGHT`=30 (стр.129), `MENU_MARK_COLUMN`=16 (130), `MENU_MIN_WIDTH`=220 (131), `MENU_NUMBER_COLUMN`=16 (133). Отступы `SPACE_1..SPACE_8`=4,8,12,16,24,32; `ICON_SIZE_BUTTON`=16; `FONT_SIZE_CALLOUT`=13, `FONT_SIZE_CAPTION`=12; `margin(dpi) = SPACE_6` (тень). Тест `tests/theme.rs:30` проверяет только `MENU_ITEM_HEIGHT == 30`.

## Иконки (`src/icons/mod.rs`)

`enum Icon { Mic, Check, ChevronRight, LoaderCircle, Keyboard, CircleAlert }`. `Check` = `"M20 6 9 17l-5-5"`, `ChevronRight` = `"m9 18 6-6-6-6"` (стр.25-26). **`ChevronLeft` нет**; нужен путь Lucide `"m15 18-6-6 6-6"`. Рисует `icons::draw(canvas, icon, x, y, size, color)` (сетка 24x24). Кроме меню `Check` используется в `src/overlay/render.rs` (сообщение-уведомление, `SUCCESS`).

## Подменю: место и край экрана

- `submenu_offset(root, row, sub)` (menu.rs:473) всегда ставит подменю справа: `(root.width - overlap, row_top - SPACE_1)`, `overlap = SPACE_1`; параметр `sub` не используется (`let _ = sub`). Вызывается из `Session::sub_level` (window.rs:211) и `preview` (menu.rs:496).
- `Session::sub_level` (window.rs:207): считает `Panel::new(children, dpi, work_width)`, берёт `(dx, dy)`; если `x + panel.width > work.right`, раскрывает влево: `x = root.origin.0 - panel.width + (root.panel.width - dx)` (= `root.x - width + overlap`); затем `y` зажимается в `[work.top, work.bottom - height]`, `x = max(x, work.left)`. Рабочая область монитора (`rcWork`) берётся в `run` через `monitor_at` (монитор значка или курсора) и хранится в `Session.work`; DPI тоже оттуда. Левого края при раскрытии влево, кроме финального `x.max(work.left)`, нет (если не влезает ни туда, ни сюда — подменю наезжает на корень).
- Вызовы: `open_sub` (window.rs:237), `rebuild` (window.rs:313). Решение «влево/вправо» принимается при каждом вызове заново.
- `preview` (menu.rs:481) используется `tray::menu_preview` и `tests/screens.rs`: всегда рисует подменю справа через `submenu_offset`; левого варианта в превью нет.

## Клавиши (`Session::on_key`, window.rs:462)

Цифры -> `on_digit`. `VK_ESCAPE`: есть подменю - закрыть, иначе `done = Some(None)`. `VK_DOWN/VK_UP` -> `step(±1)` (в корне закрывает подменю). `VK_HOME/VK_END`. `VK_RIGHT | VK_RETURN | VK_SPACE`: для `VK_RIGHT` только если строка - `Kind::Submenu`, иначе выход; затем `choose`. `VK_LEFT if focus == Focus::Sub` -> `close_sub()`; в корне `VK_LEFT` ничего не делает. При смене стороны подменю на левую `VK_LEFT`/`VK_RIGHT` по смыслу надо поменять местами (открыть - `VK_LEFT`, вернуть - `VK_RIGHT`); в тестах `window.rs` стрелка вправо открывает подменю.

## `in_safe_triangle` (menu.rs:454)

Ближний край: `edge = if left >= apex.0 { left } else { right }` - подменю справа от вершины -> левый край, иначе правый. Обе стороны уже поддержаны и покрыты тестом `safe_triangle_covers_path_to_submenu_only` (случай `left`). Вершина `exit_point` = последняя точка курсора на строке открытого подменю (`defers`, window.rs:373). `SUBMENU_GRACE_MS`=300, `GRACE_TIMER`=1.

## Тесты, зависящие от положения подменю / стрелок / галочек

`src/tray/window.rs` (мод. `tests`):
- `submenu_opens_with_first_item_hovered` (859): курсор `(500 + root.width - 16, ...)` - «каретка справа», вне тела подменю; завязан на стрелку у правого края и на `submenu_offset`.
- `submenu_hover_follows_pointer`, `set_hover_reports_only_real_changes` - от положения не зависят.
- `diagonal_path_to_submenu_keeps_it_open_for_a_while` (1020): `start = ox + 40`, `toward = (ox + root.width - 20, ...)` - предполагают подменю справа (окно 80000 px, раскрытия влево нет).
- Клавиши: `digits_highlight_...` (897), `root_digit_on_other_item_closes_open_submenu` (928, `VK_RIGHT` открывает), `rebuild_keeps_hover_open_submenu_and_focus` (990), `rebuild_resizes_menu_for_longer_labels` (1006, ширина корня та же, подменю шире).
- В `menu.rs`: `safe_triangle_covers_path_to_submenu_only` (обе стороны), `number_column_fits_two_digits`, нумерация - от порядка колонок не зависят.

`tests/screens.rs` (картинки в `tests/screens/`, плюс проверки пикселей, 96 DPI):
- константы колонок (стр.73-74): `NUMBER_COLUMN = 24+4+8 .. +16`, `MARK_COLUMN = 24+4+8+16+4 .. +16` - жёстко зашит порядок «номер, потом галочка».
- `menu_marks_checked_items_with_accent_check` (77): ищет оранжевые пиксели в `MARK_COLUMN` строки 3, а у «Микрофон» требует пустую колонку.
- `menu_numbers_items_in_grey_column_left_of_mark` (135): номер в `NUMBER_COLUMN`, прижат вправо; имя говорит «слева от отметки».
- `menu_has_fixed_item_height_and_hover_fill` (53): `probe_x = width - m - 8` «справа в строке, где нет ни текста, ни значка» - если галочка уедет вправо, зонд попадёт на неё/на подсветку.
- `menu_screens_with_submenus_at_several_scales` (154): только сохранение картинок, `open` = 0/4/1.

`tests/windows.rs`: геометрию меню не проверяет (клавиши окну меню, `MenuOrigin::Pointer`, курсор ставится `SetCursorPos(100,100)`); от стрелок/галочек не зависит; `drive_opened` ждёт 60 мс после каждой клавиши (стр.181).

`src/tray/mod.rs` tests (`menu_position...`) геометрию подменю не трогают.
