# Интерфейсы

Прогон `2026-12-11-voice-bridge-polish`: две правки после сданной сборки Voice Bridge.

## Правила проекта

Технические правила, которые действовали до этого прогона и не меняются:

- Rust stable, тулчейн `x86_64-pc-windows-gnu`; MSVC, cmake, CUDA на машине нет — зависимости, требующие C/C++-компиляции, не брать.
- Тексты для пользователя — по-русски; имена в коде — по-английски.
- Никакого сетевого кода в программе; только CPU, видеопамять не используется.
- Все пути (`settings.json`, `model\`, dll) — от `std::env::current_exe()`, не от текущего каталога.
- Цвета — только в `src/theme`; hex вне `theme` запрещён (проверяет `tests/theme.rs`).
- Меню и индикатор рисует сама программа, не системные элементы (ADR 0006).
- `.autopilot/`, `AGENTS.md`, `CLAUDE.md` — не трогать исполнителям. `dist/` и `target/` не коммитятся; `tests/screens/` — вывод теста, тоже не коммитится.
- Не трогать настоящий `settings.json` рядом с рабочим exe и ключ реестра `HKCU\...\Run`; хуки и синтетический ввод в чужие окна не проверять. Тесты `tests/windows.rs` управляют только своими окнами.

Из прошлой сборки — «Договорились, не пересматривать» (дословно):

- «всё локально на компьютере, бесплатно» — G04; облако и платные сервисы не берём
- «1-2 ГБ видеопамяти для меня это слишком много» — G07; видеокарта не используется
- «запуск вместе с Windows должен настраиваться в настройках трея вместе с горячей клавишей» — G05; заменило «ровно одну настройку» (R09); в меню четыре настройки: клавиша, микрофон, запуск с Windows, режим памяти
- Замена модели распознавания на Parakeet — только с согласия пользователя (ADR 0001)

Правила этого прогона:

- Работа только в локальной ветке `fix/compact-overlay-instant-menu`; после приёмки пользователь разрешил слить её в `main`, запушить `main`, выпустить тег и GitHub Release 1.0.2.
- Индикатор записи уменьшается по ширине, высота и читаемость сохраняются; историю громкости можно укоротить.
- Наведение в меню и подменю — без анимации и без таймера: подсветка появляется в том же сообщении мыши, что и движение.
- Публикация — только после явного подтверждения пользователя: «Да: тег и GitHub Release». Никаких других внешних действий.

## Границы, решённые в спецификации

| Модуль | Владеет | Отдаёт наружу | Прячет |
|---|---|---|---|
| `overlay` (`src/overlay/render.rs`, `src/overlay/mod.rs`) | геометрией и отрисовкой пилюли-индикатора | `OverlayState`, `Frame<'a> { state, levels, keys, spin, dpi, max_width }`, `BARS`, `pill_size(&Frame) -> (i32, i32)`, `render(&Frame) -> Canvas`, `margin(dpi) -> i32`, `scale(value, dpi) -> i32`, `Overlay::{new, show, set_held}` | ширину/зазор столбиков, скругления, размещение окна |
| `tray::menu` (`src/tray/menu.rs`) | моделью пунктов, раскладкой и отрисовкой меню | `Entry`, `Kind`, `Hover { current: Option<usize>, open: Option<usize> }`, `Panel::{new, row, hit, paint}`, `entries(&MenuState) -> Vec<Entry>`, `submenu_offset`, `preview`, `margin`, `scale` | строки, отступы, колонки, проверку попадания |
| `tray::window` (`src/tray/window.rs`) | окнами меню, циклом сообщений, маршрутом наведения и подменю | `run(app_window, entries) -> Option<TrayCommand>`; внутри — `Level`, `Session`, `initial_hover` | Win32, захват мыши, размещение подменю |
| `theme` (`src/theme/mod.rs`) | токенами цветов, отступов, длительностей и холстом | существующие константы и `Canvas` | всё остальное |
| `tests/screens.rs` | картинками и проверками размеров без окон | тесты `pill_sizes_follow_content_and_scale`, `overlay_screens_all_states`, `menu_has_fixed_item_height_and_hover_fill` | PNG в `tests/screens/` |
| `tests/windows.rs` | настоящими окнами только своего процесса | `overlay_window_fades_in_and_out`, `menu_is_driven_by_keyboard_and_returns_command` | чужие окна и ввод |

Что меняется в границах:

- `Hover` теряет поля `previous` и `t`: у наведения больше нет перехода. `Panel::paint` заливает `surface-2` сразу у `current` или `open`.
- `tray::window::Level` теряет `changed: Instant` и `advance()`; `set_hover` возвращает, изменился ли пункт. `Session::on_pointer` возвращает, нужно ли перерисовать; `open_sub`/`close_sub` сообщают об изменении. `WM_MOUSEMOVE` перерисовывает только при изменении, `WM_TIMER`, `SetTimer`, `FRAME_MS` и `TIMER` из меню удаляются.
- `overlay::render` для `OverlayState::Recording` считает ширину по содержимому и не применяет `theme::PILL_MIN_WIDTH` (этот минимум остаётся для сообщений и захвата). Число столбиков уменьшается, их ширина и зазор остаются 3 px; высота пилюли `PILL_HEIGHT` и значок `ICON_SIZE_ROW` не меняются.
- `theme::DURATION_HOVER` остаётся токеном дизайн-системы, но меню его больше не использует. Новых цветов и hex нет.

Тестовые швы: чистые `overlay::pill_size`/`overlay::render` и `tray::menu_preview` (без окон); оконные тесты — только своим окнам. Для этой правки достаточно `cargo test --test screens`, `cargo test --test theme`, `cargo test --test windows`; полная проверка — ниже.

## Команды

- Полная проверка: `cargo fmt --check && cargo clippy --all-targets -- -D warnings && cargo test`
- Один тестовый файл: `cargo test --test screens` · `cargo test --test theme` · `cargo test --test windows`
- Картинки интерфейса: `cargo test --test screens` (PNG в `tests/screens/`, в git не коммитятся)
- Сборка release в `dist\`: `powershell -ExecutionPolicy Bypass -File build.ps1`
- Локальная установка: остановить запущенный `voice-bridge.exe`, собрать release, скопировать exe в `C:\Users\Danil\Documents\Claude\Voice Bridge\dist\`, не трогая `model\`, `onnxruntime.dll` и `settings.json`.
- Релиз: версия 1.0.2, архив `voice-bridge-1.0.2.zip`, тег `v1.0.2`, GitHub Release; `main` пушится в `origin`.
- Тесты `transcribe` требуют `dist\model` и `dist\onnxruntime.dll`; без них полный `cargo test` падает на них, это не регрессия UI-правки.
