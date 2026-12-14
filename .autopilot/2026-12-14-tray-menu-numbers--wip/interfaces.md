# Границы и правила проекта

## Правила проекта

- `AGENTS.md`, «Подводные камни», пункты ПК — обязательны: тулчейн `windows-gnu` без C-сборки; Win32 из `windows-sys 0.59` (нужные модули — в `features`); все пути от `current_exe()`; тексты через `lang::tr(русский, английский)`; hex-цвета только в `src/theme` (`tests/theme.rs`); имена в коде по-английски, комментарии по-русски.
- **`android/` не трогать** (R01). Ни одного файла из `android/` в диффе.
- Настоящий `settings.json` у рабочего exe и ключ `HKCU\...\Run` в проверках не трогать; хуки и синтетический ввод в **чужие** окна не проверять — тесты управляют только своими окнами.
- Запущенный `dist\voice-bridge.exe` блокирует `build.ps1` — не убивать чужие процессы; если exe запущен — сказать оркестратору.
- Полная проверка: `cargo fmt --check && cargo clippy --all-targets -- -D warnings && cargo test` (тесты `transcribe` требуют `setup.ps1`, `dist\model` есть).
- Push, тег, релиз — запрещены (G05).
- Договорились (из `PROGRESS.md`, дословно; один пункт меняется этой сборкой по словам пользователя):
  - «всё локально на компьютере, бесплатно» — облако и платные сервисы не берём
  - «1-2 ГБ видеопамяти для меня это слишком много» — видеокарта не используется
  - ~~На ПК в меню пять настроек: клавиша, микрофон, запуск с Windows, режим памяти, язык~~ → теперь: микрофон, режим памяти, запуск с Windows, язык, «Настройки» (клавиша диктовки, клавиша меню) — пользователь: «запихай это всё в настройку горячей клавиши записи голоса и настройку клавиши открытия трея»
  - Замена модели распознавания на Parakeet — только с согласия пользователя (ADR 0001)
  - Публикация релизов на GitHub разрешена — но в этой сборке нет (G05)
- Код как есть — `notes.md` этой сборки.

## Границы, решённые в спецификации

### `src/tray/menu.rs` (чистый: модель, раскладка, отрисовка)
- `entries(state: &MenuState) -> Vec<Entry>` — корень: Микрофон, Режим памяти, Запускать вместе с Windows, Язык (Language), Настройки, разделитель, Выход. «Настройки» (`tr("Настройки", "Settings")`) — `Kind::Submenu` с `Entry::item(tr("Клавиша диктовки…", "Dictation key…"), TrayCommand::ChangeHotkey).hint(state.hotkey)` и `Entry::item(tr("Клавиша меню…", "Menu key…"), TrayCommand::ChangeMenuHotkey).hint(state.menu_hotkey или tr("не задана", "not set"))`.
- `Panel::number(&self, index: usize) -> Option<usize>` — номер пункта (1…), `None` у разделителя.
- `Panel::index_of(&self, number: usize) -> Option<usize>` — индекс строки по номеру.
- Новая колонка номера: `theme::MENU_NUMBER_COLUMN` (ширина под две цифры подписи), слева от `MENU_MARK_COLUMN`; `paint` рисует номер `INK_2` шрифтом `hint_style`.
- `pub struct NumberInput` — набор номера: `new()`, `on_digit(&mut self, digit: u8, at: Duration, count: usize) -> Option<usize>` (возвращает номер для подсветки или `None`), `reset()`. Константа `NUMBER_CHORD_MS = 1000`.
- `pub fn in_safe_triangle(apex: (i32, i32), sub: Rect-или-(left, top, right, bottom), point: (i32, i32)) -> bool` — для диагонали; константа `SUBMENU_GRACE_MS = 300`.
- `preview(...)` — обновить под новые пункты и колонку.

### `src/tray/mod.rs`
- `MenuState` + поле `menu_hotkey: Option<String>` (имя для подсказки, `None` = не задана).
- `TrayCommand::ChangeMenuHotkey` — новый вариант. `impl TrayCommand { pub fn keeps_menu_open(&self) -> bool }` — `true` для `SetMicrophone`, `SetMemoryMode`, `ToggleAutostart`, `SetLanguage`; `false` для `ChangeHotkey`, `ChangeMenuHotkey`, `Exit`.
- `pub enum MenuOrigin { Pointer, Icon(RECT) }`.
- `pub fn show_menu(window: HWND, state: &MenuState, origin: MenuOrigin, apply: &mut dyn FnMut(TrayCommand) -> MenuState) -> MenuOutcome`, где `pub struct MenuOutcome { pub command: Option<TrayCommand>, pub closed_by_click_at: Option<(i32, i32)> }`.
- `pub fn close_open_menu()` — закрыть открытое меню извне (клавиша меню при открытом меню); безопасно, если меню не открыто.
- `pub fn menu_position(icon: RECT, work: RECT, size: (i32, i32)) -> (i32, i32)` — чистая, для G02.1.

### `src/tray/window.rs`
- `run(app_window, state, origin, apply) -> MenuOutcome`. Внутри `Session`: `NumberInput`, обработка `VK_0..VK_9`, `VK_NUMPAD0..9`, перестройка панелей после `apply` с сохранением `hover.current`, `hover.open`, `focus`; пересчёт размеров и `SetWindowPos`.

### `src/hotkey` — `ComboTrigger` (чистый, новый файл `src/hotkey/combo.rs`)
- `ComboTrigger::new(hotkey: Hotkey)`; `on_input(&mut self, event: InputEvent) -> ComboVerdict`; `reset()`.
- `pub struct ComboVerdict { pub fire: bool, pub swallow: bool }` — срабатывает на нажатии последней не-модификаторной части, когда все части сочетания зажаты; глотает её нажатие и её отпускание; модификаторы не глотает; автоповтор не срабатывает повторно.

### `src/hook/mod.rs`
- Новое событие `HookEvent::MenuHotkey`; `set_menu_hotkey(Option<Hotkey>)` — по аналогии с установкой клавиши диктовки. Пока идёт захват клавиши или запись диктовки — триггер меню молчит.

### `src/config.rs`
- `Settings.menu_hotkey: Option<Hotkey>`, `#[serde(default)]` — `None`.

### `src/app/mod.rs`
- Значок: `NOTIFYICON_VERSION_4`, `NIN_SELECT`/`NIN_KEYSELECT`/`WM_CONTEXTMENU` → меню (`MenuOrigin::Icon` при `NIN_KEYSELECT`, иначе `Pointer`); версия заново после `TaskbarCreated`.
- `HookEvent::MenuHotkey` → меню открыто? `close_open_menu()` : открыть с `MenuOrigin::Icon(rect)`.
- `ChangeMenuHotkey` → захват тем же механизмом, что `ChangeHotkey`, с проверкой конфликта (G03.3) и Delete = снять (A01).
- Игнор повторного открытия: щелчок по значку ≤ 500 мс после `closed_by_click_at` внутри прямоугольника значка.

### Швы тестов
- Чистые: `NumberInput`, `Panel::number/index_of`, `entries()`, `in_safe_triangle`, `menu_position`, `ComboTrigger`, `TrayCommand::keeps_menu_open`, конфликт клавиш — юнит-тесты/`tests/*.rs`.
- `tests/config.rs` — старый `settings.json` без `menu_hotkey`.
- `tests/windows.rs` — меню своим `apply`: цифры, Enter не закрывает, Esc-уровни; блокировка переднего плана между тестами, ожидание окна опросом.
- `tests/screens.rs` — новые скриншоты (корень с цифрами, «Настройки» открыто, подменю микрофона).
