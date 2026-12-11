# Разведка кода: индикатор записи и меню трея

Состояние на момент разведки: ветка `fix/compact-overlay-instant-menu`, HEAD `3ba795d`.
Последняя сданная сборка — `709f31e` (`Autopilot: сборка сдана`); `5a0374c` — предок
HEAD, `3ba795d` — сам HEAD этой ветки. Код не менялся, это только описание того, что есть.

## 1. Где что живёт

| Файл | Что делает | Что отдаёт наружу |
|---|---|---|
| `src/overlay/render.rs` | чистая отрисовка пилюли: размеры, столбики, текст, значки; без Win32 | `BARS`, `Frame<'a>`, `Tone`, `scale`, `margin`, `text_of`, `pill_size(&Frame) -> (i32, i32)`, `render(&Frame) -> Canvas`, `tone_of` |
| `src/overlay/mod.rs` | окно индикатора: состояние, появление/угасание, вращение «загрузки», таймер, позиция на экране | `Overlay::{new, set_held, show}`, `OverlayState`, реэкспорт `render`-сущностей (`pub use render::{BARS, Frame, Tone, margin, pill_size, render, tone_of}`) |
| `src/tray/menu.rs` | модель пунктов, раскладка `Panel`, отрисовка меню и подменю, `Hover` | `Kind`, `Entry`, `entries`, `scale`, `margin`, `Hover`, `Panel`, `submenu_offset`, `preview` |
| `src/tray/window.rs` | настоящие окна меню: корневое принимает мышь/клавиатуру, подменю только рисуется; цикл сообщений | `run(app_window, entries) -> Option<TrayCommand>`; внутри `Focus`, `Level`, `Session`, `initial_hover`, `schedule`, `window_proc` |
| `src/tray/mod.rs` | значок трея, `TrayCommand`, `MenuState`, обёртки для тестов | `Tray`, `show_menu`, `menu_preview(state, hover, open, dpi)`, `icon_image`, `icon_size_for_dpi` |
| `src/theme/mod.rs` | токены цветов/отступов/длительностей, `Canvas`, кривые, `animations_enabled` | константы `SPACE_*`, `PILL_HEIGHT`, `PILL_MIN_WIDTH`, `MENU_*`, `DURATION_*`, `SURFACE*`, `ACCENT*` и т.д. |
| `src/app/mod.rs` | вызывает `Overlay::show` и крутит таймер громкости; открывает меню | `App::refresh`, `TIMER_LEVEL`, `LEVEL_PERIOD` |
| `tests/screens.rs` | картинки меню/индикатора/значка и проверки размеров/цветов без окон | тесты, PNG в `tests/screens/` |
| `tests/windows.rs` | настоящие окна только своего процесса | тесты индикатора и меню |
| `tests/theme.rs` | значения токенов и запрет цветов вне `theme` | тесты |

Связь: `app::refresh()` — единственное место, откуда зовётся `self.overlay.show(state)`.
Меню открывается из `app::open_menu` -> `tray::show_menu` -> `tray::window::run`.

## 2. Индикатор записи

### 2.1 Состояние и путь вызова

`OverlayState` (`src/overlay/mod.rs:33-41`):

```rust
Hidden
Recording { level: f32 }
Processing
Loading
Capture
Message(String)
```

`Overlay::show(state)` (`mod.rs:253-306`) — единственный вход обновления:

- `new_kind` считается через `std::mem::discriminant`.
- Для `Recording { level }`: при смене вида массив `view.levels` обнуляется, затем
  каждый вызов делает `rotate_left(1)` и пишет `level` в последний элемент
  (`levels[BARS - 1]`), то есть новый уровень появляется справа.
- `Hide` оставляет последнее содержимое на экране, пока пилюля гаснет.
- Показ/скрытие — `View::advance` по `theme::DURATION_APPEAR` (320 мс) и `ease_out`;
  при выключенных в Windows анимациях — сразу. Это отдельная анимация окна,
  не путать с меню.
- Таймер окна `TIMER = 1`, `FRAME_MS = 16` (`mod.rs:25-27`) нужен для угасания и
  вращения «загрузки»; при `target == 0` окно прячется, лишний таймер снимается.

`app`:

- `TIMER_LEVEL: usize = 1`, `LEVEL_PERIOD: u32 = 50` (`src/app/mod.rs:42,46`).
- `start_recording` ставит `TIMER_LEVEL` (`mod.rs:144`), `end_recording` снимает (`:163`).
- По `WM_TIMER` -> `on_timer(TIMER_LEVEL)` -> `self.refresh()` (`:242`), а `refresh`
  собирает `OverlayState::Recording { level: recording.recorder.level() }` и зовёт
  `overlay.show` (`:111-128`).
- Итого: новый столбик примерно каждые 50 мс; 28 столбиков — история ~1.4 с.

### 2.2 Размер пилюли

Константы (`src/overlay/render.rs:7-13`):

```rust
pub const BARS: usize = 28;
const BAR_WIDTH: i32 = 3;
const BAR_GAP: i32 = 3;
const BAR_MAX_HEIGHT: i32 = 24;
const BAR_MIN_HEIGHT: i32 = 3;
const KEYCAP_PADDING: i32 = 10;
```

`scale` и `margin` (`render.rs:45-52`):

```rust
scale(value, dpi) = (value * dpi + 48) / 96
margin(dpi) = scale(theme::SPACE_6, dpi)   // SPACE_6 = 24
```

`pill_size(frame)` (`render.rs:73-100`) считает ширину по содержимому:

- `height = s(theme::PILL_HEIGHT)` — `PILL_HEIGHT = 44` (`theme/mod.rs:133`).
- `icon = s(theme::ICON_SIZE_ROW)` — 20; `pad = s(theme::SPACE_4)` — 16;
  `gap = s(theme::SPACE_ICON_GAP)` — 10.
- Для `Recording`: `icon + gap + BARS * s(BAR_WIDTH + BAR_GAP) - s(BAR_GAP)`.
- Для `Capture` с клавишами: сумма ширин «плашек» клавиш.
- Для остальных: `icon + gap + measure_text(text_of(state), caption).0`.
- Итог: `(content + 2 * pad).max(s(theme::PILL_MIN_WIDTH)).min(frame.max_width)`.
- `PILL_MIN_WIDTH = 220` (`theme/mod.rs:134`) — общий минимум для всех состояний.

Фактические размеры (96 / 144 / 192 DPI, при `max_width` не меньше):

| DPI | `pill_size` (ширина × высота) | Размер холста с тенью (`+2*margin`) |
|---|---|---|
| 96 | 227 × 44 | 275 × 92 |
| 144 | 340 × 66 | 412 × 138 |
| 192 | 454 × 88 | 550 × 184 |

При 96 DPI запись шириной 227: `20 + 10 + (28*6 - 3) = 195`, плюс `2*16 = 32`.
То есть ширину записи задают столбики (165 из 195 содержимого), а `PILL_MIN_WIDTH`
в этом состоянии не срабатывает — 227 больше 220. На 144/192 минимум тоже не
срабатывает (330/440 против 340/454).

`Frame` (`render.rs:16-27`):

```rust
pub struct Frame<'a> {
    pub state: &'a OverlayState,
    pub levels: &'a [f32; BARS],
    pub keys: &'a [String],
    pub spin: f32,
    pub dpi: i32,
    pub max_width: i32,
}
```

`max_width` в `View::paint` (`overlay/mod.rs:124-137`) =
`work.right - work.left - 2 * margin(dpi)`; в тестах `max_width: 1200`.
`paint` центрирует окно по рабочей области, низ считается от `BOTTOM_GAP = 28`
(с масштабом) и `margin`; окно сдвигается на `SLIDE = 8` при появлении.
Окно: `WS_EX_NOACTIVATE | TOPMOST | TOOLWINDOW | LAYERED | TRANSPARENT`, класс
`VoiceBridgeOverlay`; мышь не получает, только `WM_TIMER`.

### 2.3 Отрисовка

`render(frame)` (`render.rs:107-211`):

- холст `pill_size + 2*margin`; тень `shadow_round_rect`, заливка `theme::SURFACE`,
  обводка `theme::SHADOW_RING`, радиус `height / 2`.
- `icon = s(ICON_SIZE_ROW)`, `left = m + s(SPACE_4)`, `middle = m + height/2`,
  `text_x = left + icon + s(SPACE_ICON_GAP)`, `max_text` до правого паддинга.
- `Recording` (`:139-156`): значок `Icon::Mic` цветом `theme::ACCENT`; столбики идут
  с шагом `step = s(BAR_WIDTH + BAR_GAP)`, высота от `BAR_MIN_HEIGHT` до
  `BAR_MAX_HEIGHT` по `level.clamp(0.0, 1.0)`, цвет `ACCENT.faded(0.35 + 0.65*age)`,
  где `age = (i + 1) / BARS` (старые бледнее).
- Остальные состояния: `Processing`/`Loading` — `LoaderCircle` + текст `INK_2`;
  `Message` — `CircleAlert`/`Check` и `DANGER`/`INK`; `Capture` — клавиатура и
  плашки клавиш.
- `Hidden` — только фон (пустой холст).

Важно: цикл столбиков рисует все `BARS` независимо от `width`; `.min(frame.max_width)`
может сузить пилюлю, но столбики не обрезаются. Сейчас при обычной рабочей области
`max_width` очень большой, поэтому это не проявляется.

### 2.4 Публичность и использование `BARS`

- `BARS` — `pub`, реэкспортируется из `overlay`.
- Используется в `overlay/mod.rs`: тип `levels: [f32; BARS]` (`:47`), инициализация
  (`:222`), сброс и запись (`:260-263`).
- Используется в `tests/screens.rs`: тип `[f32; BARS]`, `levels()`, `quiet`,
  `type Case` (`:8,114,122,226,299`).
- `BAR_WIDTH`/`BAR_GAP` — приватные, только в `render.rs`.
- `theme::PILL_MIN_WIDTH` встречается только в `render.rs:97`; `PILL_HEIGHT` — только
  в `render.rs:75`.

## 3. Меню трея

### 3.1 Модель пунктов

`Kind::{Item, Submenu, Separator}`, `Entry` (`src/tray/menu.rs:8-25`) с полями
`kind, label, hint, checked, enabled, action, children`; `Entry::selectable()`
(`:74-77`) — не разделитель и включён.

`entries(&MenuState)` (`:81-128`) собирает корень из 6 пунктов:
«Горячая клавиша…», подменю «Микрофон», подменю «Режим памяти», «Запускать вместе
с Windows», разделитель, «Выход». `MenuState` (`src/tray/mod.rs:34-40`):
`hotkey`, `autostart`, `memory_mode`, `microphone`, `devices`.

### 3.2 Раскладка и отрисовка

`Panel` (`menu.rs:149-156`): `entries`, `dpi`, `width`, `height`, приватный
`rows: Vec<(i32, i32)>`.

- `Panel::new(entries, dpi, max_width)` (`:166-208`): высота пункта
  `MENU_ITEM_HEIGHT = 30`, разделитель `1 + 2*SPACE_1`; ширина считается по самой
  длинной строке + отметка/подсказка/каретка, затем
  `.max(MENU_MIN_WIDTH = 220).min(max_width)`.
- `Panel::row(index) -> (top, height)`; `Panel::hit(x, y)` (`:214-223`) отсекает
  боковые поля `SPACE_1` и ищет строку по y.
- `Panel::paint(hover: Hover) -> Canvas` (`:226-339`) рисует тень/фон/обводку
  (margin `SPACE_6 = 24`, радиус `RADIUS_MD = 10`), затем строки.
- Подсветка наведения (`:266-283`) — единственное место, где `Hover` влияет на вид:

```rust
let mut strength = 0.0;
if hover.open == Some(i) { strength = 1.0; }
if hover.current == Some(i) { strength = strength.max(hover.t); }
if hover.previous == Some(i) && hover.current != Some(i) {
    strength = strength.max(1.0 - hover.t);
}
if strength > 0.0 {
    canvas.fill_round_rect(row, radius, theme::SURFACE_2.faded(strength));
}
```

- Отметка выбранного — `Icon::Check` цветом `ACCENT`; текст `INK`/`INK_2`;
  подсказка справа `INK_2`; у подменю `Icon::ChevronRight`.
- `submenu_offset(root, row, sub)` (`:342-348`): `dx = root.width - SPACE_1`,
  `dy = row.top - SPACE_1`; параметр `sub` не используется (`let _ = sub`).

`Hover` (`menu.rs:139-147`):

```rust
pub struct Hover {
    pub current: Option<usize>,
    pub previous: Option<usize>,
    pub t: f32,
    pub open: Option<usize>,
}
```

`#[derive(Debug, Clone, Copy, Default, PartialEq)]`. `open` — только для корневого
меню (пункт, чьё подменю открыто, подсвечен постоянно). `t` — прогресс перехода
0..1 за `theme::DURATION_HOVER = 140` мс (`theme/mod.rs:91`); `previous` — прежний
пункт, который гаснет.

`preview(state, hover_row, open, dpi)` (`menu.rs:350-391`) — картинка для тестов:

- корень: `Hover { current: hover_row, previous: None, t: 1.0, open }`;
- подменю при `open = Some(i)`: `Hover { current: первый selectable, previous: None,
  t: 1.0, open: None }` (так стало в `5a0374c`);
- оба холста склеиваются через `draw_canvas`.
- `let m = margin(dpi);` в конце — неиспользуемая переменная (`let _ = m;`).

### 3.3 Окна и сообщения

`src/tray/window.rs`:

- `CLASS = "VoiceBridgeMenu"`, `TIMER: usize = 1`, `FRAME_MS: u32 = 16` (`:19-21`).
- `Focus::{Root, Sub}`; `Level` (`:29-36`): `panel`, `origin` (левый верхний угол без
  поля тени), `hover: Hover`, `changed: Instant`, `window: HWND`.
- `Session` (`:38-47`): `root: Level`, `sub: Option<(usize, Level)>`, `sub_window`,
  `focus`, `pointer: (i32, i32)` (дедупликация движения), `work: RECT`,
  `done: Option<Option<TrayCommand>>`.
- `SESSION` — `thread_local! { RefCell<Option<Session>> }`; `with_session` использует
  `try_borrow_mut`, чтобы вложенные сообщения Win32 не паниковали.
- `animate() -> bool` (`:62-64`) = `theme::animations_enabled()`.
- `initial_hover(panel, origin, pointer)` (`:66-73`): пункт под курсором, если он
  `selectable`, иначе первый `selectable`; используется при открытии подменю.
- `Level::new` (`:75-87`) ставит `hover.t = 1.0`, `changed = Instant::now()`.
- `Level::contains`/`row_at` (`:89-96`) работают в координатах без поля тени.
- `Level::set_hover(row)` (`:98-106`):

```rust
if self.hover.current == row { return; }
self.hover.previous = self.hover.current;
self.hover.current = row;
self.hover.t = if animate() { 0.0 } else { 1.0 };
self.changed = Instant::now();
```

- `Level::advance()` (`:108-120`): если `t >= 1.0` — false; иначе
  `t = ease_out(elapsed_ms / DURATION_HOVER)`, по завершении `t = 1.0`,
  `previous = None`; возвращает `t < 1.0`.
- `Level::present()` (`:122-127`) рисует `panel.paint(self.hover)` и выводит холст
  со сдвигом `-margin`.
- `Session::repaint` рисует корень и, если есть, подменю.
- `Session::close_sub` (`:145-152`): снимает `sub`, у корня `hover.open = None`,
  прячет `sub_window`, `focus = Root`.
- `Session::open_sub(index, select_first)` (`:154-201`):
  - если подменю уже открыто на этом пункте и `select_first`, заново выбирает
    `initial_hover` и ставит `hover.t = 1.0`, `focus = Sub`;
  - иначе строит `Panel` из `children`, считает `submenu_offset`, при нехватке
    места раскрывает влево/вверх в пределах `work`, создаёт `Level`, ставит
    `initial_hover` и `t = 1.0`, пишет `root.hover.open = Some(index)`, рисует и
    показывает `sub_window`.
- `Session::choose` (`:203-220`): `Submenu` -> `open_sub(row, true)`, `Item` ->
  `done = Some(action)`, `Separator` -> ничего.
- `Session::on_pointer(x, y)` (`:222-251`):
  - ранний выход, если `pointer` не изменился;
  - внутри подменю — наведение на его строку (только `selectable`), `focus = Sub`;
  - иначе внутри корня — наведение на строку корня, `focus = Root`, и если строка
    `Submenu` — `open_sub(row, false)`, иначе `close_sub()`;
  - вне обоих — сбрасывает наведение корня и подменю, но `close_sub()` не зовёт.
- `Session::step(delta)` (`:253-274`) для клавиатуры: листает `hover.current` по
  кругу, пропускает не-selectable; для корня закрывает подменю.
- `Session::on_key` (`:276-315`): Esc, Up/Down, Home/End, Right/Enter/Space, Left.
  Клавиатура меняет `hover.current` сразу через `set_hover`, не дожидаясь `t`.
- `Session::advance()` (`:328-333`): `root.advance() || sub.advance()`.

Оконная процедура (`:348-439`):

- `WM_MOUSEMOVE` (`:355-366`): берёт **реальную** позицию `cursor()` (lparam
  игнорируется), зовёт `on_pointer`, затем `repaint`, затем если
  `root.hover.t < 1.0 || sub.hover.t < 1.0` — `schedule(window)`. В ответ всегда 0.
- `WM_LBUTTONDOWN`/`RBUTTONDOWN`/`MBUTTONDOWN` — закрытие по клику вне меню.
- `WM_LBUTTONUP`/`RBUTTONUP` — `choose` по строке, затем `repaint`.
- `WM_KEYDOWN` — `on_key` + `repaint` + та же проверка `t < 1.0` для `schedule`.
- `WM_TIMER if wparam == TIMER` (`:410-421`): `advance()`, `repaint()`, если больше
  не busy — `KillTimer`.
- `WM_ACTIVATE` (WA_INACTIVE) и `WM_CAPTURECHANGED` — закрыть (`done = Some(None)`).
- `WM_ERASEBKGND` — 1.
- `schedule(window)` (`:343-346`) — `SetTimer(window, TIMER, FRAME_MS, None)`,
  повторный вызов перезапускает тот же таймер.
- `run` (`:474-564`): позиционирует корень у курсора с разворотом у краёв, создаёт
  два окна класса (`root_window` — с захватом мыши, `sub_window` —
  `WS_EX_NOACTIVATE | WS_EX_TRANSPARENT`, только рисование), ставит
  `SetForegroundWindow`/`SetFocus`/`SetCapture`, гоняет вложенный цикл `GetMessage`
  до `done`, затем уничтожает окна. `SetCursor(IDC_ARROW)` после захвата.
- `pointer` инициализируется позицией курсора при открытии; первого
  `on_pointer`-вызова при открытии нет — только `repaint`.

### 3.4 Что именно даёт задержку сейчас

При движении мыши `WM_MOUSEMOVE` перерисовывает меню сразу, но `set_hover` выставляет
`t = 0.0`, поэтому в этом кадре новый пункт ещё не закрашен. Затем `schedule`
включает `WM_TIMER` с шагом 16 мс, и `Level::advance` ведёт `t` до 1 за 140 мс
функцией `ease_out` (front-loaded: `ease_out(0.5) ≈ 0.7487`). Отсюда видимая
микрозадержка; подменю при открытии уже подсвечивает пункт сразу (`t = 1.0`),
а переходы между пунктами внутри подменю и в корне — анимированы.

## 4. Точные имена, которые затронет работа

Индикатор:

- `Frame`, поля `state`, `levels`, `keys`, `spin`, `dpi`, `max_width`.
- `pill_size(frame)`, `render(frame)`, `margin(dpi)`, `scale(value, dpi)`.
- `BARS` (pub), `BAR_WIDTH`, `BAR_GAP` (private), `BAR_MAX_HEIGHT`, `BAR_MIN_HEIGHT`.
- `theme::PILL_MIN_WIDTH`, `theme::PILL_HEIGHT`, `theme::ICON_SIZE_ROW`,
  `theme::SPACE_4`, `theme::SPACE_ICON_GAP`, `theme::SPACE_6`.
- `OverlayState::Recording { level }`, `View.levels`, `View::paint`, `View::advance`,
  `Overlay::show`, `tick`, `window_proc`.
- `app::TIMER_LEVEL`, `app::LEVEL_PERIOD`, `App::refresh`.

Меню:

- `Hover` и поля `current`, `previous`, `t`, `open`.
- `Level` (`hover`, `changed`, `set_hover`, `advance`, `present`), `Session`
  (`root`, `sub`, `focus`, `pointer`, `on_pointer`, `open_sub`, `close_sub`,
  `advance`, `repaint`).
- `initial_hover`, `Panel::paint`, `Panel::hit`, `Panel::row`, `preview`,
  `menu_preview`.
- `TIMER`, `FRAME_MS`, `schedule`, `WM_MOUSEMOVE`, `WM_TIMER`, `WM_KEYDOWN`.
- `theme::DURATION_HOVER`, `theme::animations_enabled`, `theme::ease_out`.

## 5. Тесты

### `tests/screens.rs`

- `pill_sizes_follow_content_and_scale` (`:233-253`) — главный тест размеров пилюли:
  - при 96 DPI `render(Recording).height == 44 + 2*margin(96)` (`margin = 24`);
  - `width >= 220 + 2*margin(96)`;
  - при 192 DPI высота `== 88 + 2*margin(192)`;
  - пиксель `(width - m - 3, height/2)` равен `theme::SURFACE`;
  - угол поля прозрачен (`alpha < 3`);
  - длинное сообщение при `max_width = 400` даёт ширину `400 + 2*m`.
- `capture_grows_with_keycaps_and_errors_use_danger` (`:256-294`) — `pill_size`
  для `Capture`: `w1 >= 220`, `empty >= 220`, `w3 > w1`; `tone_of`; цвет `DANGER`
  в тексте ошибки.
- `menu_has_fixed_item_height_and_hover_fill` (`:139-156`) — высота меню
  `5*30 + 9 + 8 + 2*24`, ширина `>= 220 + 2*24`; пиксель строки в покое
  `SURFACE`, при `hover = Some(0)` — `SURFACE_2`; соседняя строка не тронута.
- `menu_marks_checked_items_with_accent_check` (`:159-188`) — оранжевая галочка
  в колонке отметки; у пункта без отметки колонка пуста.
- `menu_screens_with_submenus_at_several_scales` (`:191-218`) — PNG для подменю
  при 96/144/192 DPI; `menu_preview(state, Some(1), Some(1), dpi)`.
- `overlay_screens_all_states` (`:297-409`) — 13 картинок состояний, без проверок
  размеров; `recording` при 96 и `recording-150` при 144.
- `tray_icon_is_graphite_tile_with_accent_mic_on_every_size`, `icon_screens` —
  значок, к правке не относятся.

### `tests/windows.rs`

- `overlay_window_fades_in_and_out` (`:37-68`) — окно `VoiceBridgeOverlay`:
  после `show(Recording)` и 80 мс видимо; после 400 мс и `Processing` видимо;
  после `Hidden` через 60 мс ещё видимо (плавно), через 500 мс скрыто.
  Размер/ширина не проверяются.
- `menu_is_driven_by_keyboard_and_returns_command` (`:96-110`) — окно
  `VoiceBridgeMenu`; `VK_DOWN, VK_RETURN` -> `ChangeHotkey`;
  `VK_DOWN, VK_DOWN, VK_RIGHT, VK_DOWN, VK_RETURN` -> `SetMicrophone("Гарнитура")`;
  Esc -> `None`; после закрытия окон меню нет. Мышь не эмулируется; тест
  отмечен как падающий примерно 1 из 9 прогонов.

### Юнит-тесты в `src/tray/window.rs` (`:566-610`)

- `submenu_opens_with_first_item_hovered` — `initial_hover` при курсоре на «>»
  родителя, вне тела подменю, даёт `Some(0)`.
- `submenu_hover_follows_pointer` — если подменю раскрылось под курсором,
  `initial_hover` даёт строку под ним (`Some(1)`).

### `tests/theme.rs`

- `tokens_match_black_oranje_tokens_json` — проверяет цвета и **точные значения**
  `DURATION_APPEAR == 320`, `DURATION_HOVER == 140`, `RADIUS_SM == 6`,
  `RADIUS_MD == 10`, `MENU_ITEM_HEIGHT == 30` (`:26-30`).
- `colors_are_defined_only_in_theme` — в `src` вне `src/theme` нельзя ни
  `Color::rgb`, ни hex-литерал.
- `easing_ends_fixed_and_ease_out_is_front_loaded`.

Всего `#[test]` в `tests/*.rs` и `src/**/*.rs` сейчас 66 (в `AGENTS.md` написано 64 —
устарело после добавления двух тестов в `5a0374c`).

## 6. Команды

- Полная проверка: `cargo fmt --check && cargo clippy --all-targets -- -D warnings && cargo test`
- Один файл: `cargo test --test screens`, `cargo test --test theme`,
  `cargo test --test windows`, `cargo test --test hotkey` и т.д.
- Юнит-тесты библиотеки: `cargo test --lib` (например,
  `cargo test --lib submenu_`).
- Сборка release в `dist\`: `powershell -ExecutionPolicy Bypass -File build.ps1`
  (просто `cargo build --release` + копирование exe в `dist`).
- Установка модели/dll: `powershell -ExecutionPolicy Bypass -File setup.ps1`.
- `tests/transcribe.rs` требует `dist\model` и `dist\onnxruntime.dll`; без них
  полный `cargo test` падает на них.
- Запущенный `dist\voice-bridge.exe` блокирует копирование exe — перед сборкой
  программу в трее закрыть.
- `tests/screens/` — вывод картинок, в git не коммитится.

## 7. Что изменилось после прошлой сборки в этих местах

Последняя сданная сборка: `709f31e`. После неё:

- `5a0374c` — «подменю трея открывается с наведением на первом пункте»:
  - в `src/tray/menu.rs` в `preview` подменю больше не рисуется с
    `Hover::default()` (пустое наведение), а получает `current = первый
    selectable`, `previous = None`, `t = 1.0`, `open = None`;
  - в `src/tray/window.rs` добавлен `initial_hover` (курсор -> первый
    selectable); `open_sub` использует его и в ветке уже открытого подменю
    (щелчок делает подменю активным), и при обычном открытии, всегда ставя
    `hover.t = 1.0`;
  - добавлены юнит-тесты `submenu_opens_with_first_item_hovered` и
    `submenu_hover_follows_pointer`.
- `3ba795d` — «меню открывается сразу, боковые кнопки мыши пишут без паузы»:
  - в `src/overlay/mod.rs` (`Overlay::new`) добавлен
    `wc.hCursor = LoadCursorW(null_mut(), IDC_ARROW)`;
  - в `src/tray/window.rs` (`run`) тот же `hCursor` для класса меню и
    `SetCursor(LoadCursorW(null_mut(), IDC_ARROW))` после `SetCapture`;
  - остальные изменения коммита — фоновая загрузка списка микрофонов в
    `src/app/mod.rs`, боковые кнопки мыши в `src/hotkey/mod.rs`, версия 1.0.1 —
    к геометрии пилюли и к логике наведения меню не относятся.

Оба коммита уже в `HEAD`; код в рабочем дереве соответствует им. Анимация
наведения корня и подменю (`Hover`, `Level::advance`, `DURATION_HOVER`,
`FRAME_MS`, `schedule`) после сборки не менялась.

## 8. Риски и наблюдения

1. **Ширину записи задают столбики, а не `PILL_MIN_WIDTH`.** При 96 DPI
   `pill_size` записи = 227, из них 165 — 28 столбиков с шагами. Уменьшение только
   `PILL_MIN_WIDTH` со 220 до 110 не изменит ширину `Recording` (227 останется),
   потому что `.max` не срабатывает.
2. **`PILL_MIN_WIDTH` общий для всех состояний.** Он стоит в одном `.max()` для
   `Recording`, `Processing`, `Loading`, `Message`, `Capture`. Если менять сам
   токен, сузятся и короткие сообщения/состояния, а не только запись. Тесты
   `capture_grows_with_keycaps_and_errors_use_danger` и
   `pill_sizes_follow_content_and_scale` требуют `>= 220`.
3. **`BARS` — публичная константа и размер массива.** Она входит в тип
   `Frame.levels: &[f32; BARS]`, в `View.levels`, в публичный реэкспорт `overlay`
   и в сигнатуры/массивы `tests/screens.rs`. Изменение `BARS` — изменение
   публичного API и тестов, а не только цифры.
4. **История громкости.** 28 столбиков при `LEVEL_PERIOD = 50` — примерно 1.4 с.
   Меньше столбиков — короче видимая история; градиент `age = (i + 1) / BARS`
   тоже зависит от `BARS`.
5. **`BAR_WIDTH`/`BAR_GAP` — приватные и не в `theme`.** В `theme` лежат только
   `PILL_HEIGHT`/`PILL_MIN_WIDTH`; размеры столбиков — локальные константы
   `render.rs`. Формула ширины масштабирует шаг (`s(BAR_WIDTH + BAR_GAP)`), а не
   произведение; при 96 DPI шаг 6, зазор 3.
6. **`max_width` и столбики.** Ширина сначала `.max(min)`, потом `.min(max_width)`;
   цикл отрисовки столбиков не знает про итоговую ширину и рисует все `BARS`.
   При узком `max_width` столбики могут выйти за пилюлю. Сейчас в приложении
   `max_width` — почти вся рабочая область.
7. **Холст больше пилюли на `2*margin`.** `pill_size` — это тело пилюли;
   `render`/окно/тесты используют `pill + 2*margin` (`margin = 24` при 96 DPI).
   Если в требовании «110 px» имеется в виду ширина пилюли, холст будет 158;
   если ширина окна — тело будет 62. Это разные числа, их нельзя путать.
8. **Тесты жёстко зашивают 220/44/88.** `tests/screens.rs:239` (`width >= 220 + 2m`),
   `:269` (`w1 >= 220 && empty >= 220`), `:238` (`height == 44 + 2m`), `:241`
   (`88 + 2m`). При изменении ширины ассерты про 220 придётся менять; высота 44
   по брифу должна остаться.
9. **`DURATION_HOVER` проверяется точным равенством 140** в `tests/theme.rs:27`.
   Константа `pub`; если меню перестанет её использовать, она может остаться
   неиспользуемой без предупреждения (публичная). Удаление константы сломает
   компиляцию теста.
10. **Задержка меню складывается из двух вещей:** `WM_MOUSEMOVE` перерисовывает
    сразу, но с `t = 0` (новый пункт не закрашен), затем `schedule` запускает
    `WM_TIMER` через 16 мс; `Level::advance` ведёт `t` до 1 за 140 мс. Проверка
    «пора перерисовывать» в `WM_MOUSEMOVE`/`WM_KEYDOWN` завязана на
    `hover.t < 1.0`; `WM_TIMER` снимает таймер, когда `advance()` вернул false.
11. **Удаление анимации затрагивает много связанных имён:** поля `Hover.previous`
    и `Hover.t`, `Level.changed`, `Level::advance`, `Session::advance`,
    `schedule`, `TIMER`, `FRAME_MS`, ветки `WM_TIMER` и условия `t < 1.0`.
    Приватные неиспользуемые функция/константа дадут `dead_code`, а проверка идёт
    с `clippy -- -D warnings`.
12. **`Hover.open` — только корневой уровень.** В `Panel::paint` сила подсветки
    берётся как max из `open` (всегда 1.0), `current` (`t`) и `previous` (`1 - t`).
    У подменю `open` всегда `None`.
13. **`preview` всегда ставит `t = 1.0`.** Поэтому `tests/screens.rs` проверяет
    только конечный вид и не поймает ни задержку, ни её исчезновение. Единственный
    оконный тест меню — клавиатурный.
14. **`on_pointer` дедуплицирует позицию.** `Session.pointer` инициализируется
    позицией курсора при открытии; если первый `WM_MOUSEMOVE` пришёл с той же
    позицией, `on_pointer` выйдет сразу, и наведение под курсором не появится до
    следующего реального движения. `WM_MOUSEMOVE` берёт `GetCursorPos`, а не
    `lparam`, поэтому синтетическое сообщение мыши в тесте не задаёт позицию.
15. **Подменю живёт в отдельном окне без ввода.** `sub_window` —
    `WS_EX_NOACTIVATE | WS_EX_TRANSPARENT`; все `WM_MOUSEMOVE` приходят в
    корневое окно, а `Session::on_pointer` сам решает, какой уровень наводить.
    `close_sub` прячет подокно и снимает `root.hover.open`; `on_pointer` вне обоих
    окон сбрасывает наведение, но подменю не закрывает.
16. **Логика подменю только что менялась в `5a0374c`.** Ветки «уже открыто»,
    `initial_hover` и принудительный `t = 1.0` — свежий код; правка наведения
    будет пересекаться с ним и с двумя юнит-тестами.
17. **`tests/windows.rs` нестабилен** (по `carried.md` — примерно 1 падение на
    9 прогонов), а тест меню зависит от реального курсора при открытии подменю
    (`initial_hover` зовёт `cursor()`).
18. **Одноимённые, но разные сущности.** `TIMER`, `FRAME_MS`, `advance` есть и в
    `overlay`, и в `tray::window`, но это разные окна и разные таймеры
    (`VoiceBridgeOverlay` / `VoiceBridgeMenu`). Правка меню не должна менять
    угасание/вращение индикатора.
19. **`animations_enabled()` используется не только меню.** В меню она gates
    `set_hover` (`t = 0` или `1`), в `overlay::View::advance` — угасание. Если
    наведение станет мгновенным, функция всё равно нужна индикатору.
20. **Цвета только в `theme`.** `tests/theme.rs` сканирует весь `src`; добавлять
    hex/`Color::rgb` в `overlay` или `tray` нельзя. Для подсветки уже есть
    `theme::SURFACE_2` и `Color::faded`.
21. **Высота и значок записи по брифу не меняются.** `PILL_HEIGHT = 44`,
    `ICON_SIZE_ROW = 20`, радиус пилюли — `height / 2`; тесты высоты
    (`44`/`88`) и `tests/windows.rs` завязаны на текущее поведение окна.
22. **`pill_size` и `render` — чистые функции без Win32**, их можно проверять
    напрямую; `menu_preview` — тоже. Это основные тестовые швы для обеих правок.
