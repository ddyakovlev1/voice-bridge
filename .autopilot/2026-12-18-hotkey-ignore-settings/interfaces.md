# Границы и правила проекта

## Правила проекта

- `AGENTS.md`, «Подводные камни», пункты ПК — обязательны: тулчейн `windows-gnu` без C-сборки; Win32 из `windows-sys 0.59`; все пути от `current_exe()`; тексты через `lang::tr`; hex-цвета только в `src/theme`; имена в коде по-английски, комментарии по-русски.
- **`android/` не трогать.** Ни одного файла из `android/` в диффе.
- Настоящий `settings.json` у рабочего exe и `HKCU\...\Run` не трогать; хуки и синтетический ввод в **чужие** окна не проверять — тесты управляют только своими окнами.
- Запущенный `dist\voice-bridge.exe` блокирует `build.ps1` — исполнитель не убивает процессы, а говорит оркестратору.
- Полная проверка: `cargo fmt --check && cargo clippy --all-targets -- -D warnings && cargo test`.
- **Push, тег, релиз — запрещены.** Коммиты локальные, делает оркестратор.
- Договорились (из `PROGRESS.md`, дословно):
  - «всё локально на компьютере, бесплатно» — облако и платные сервисы не берём (на телефоне тоже: модель в APK, без INTERNET)
  - «1-2 ГБ видеопамяти для меня это слишком много» — видеокарта не используется
  - На ПК в меню: микрофон, режим памяти, запуск с Windows, язык, «Настройки» (клавиша диктовки, клавиша меню) — «запихай это всё в настройку горячей клавиши записи голоса и настройку клавиши открытия трея»
  - Цифры у пунктов меню — слева, «как у Клода»; выбор пункта, подменю и постановка галочки не закрывают меню; закрывают повторный щелчок по значку, щелчок вне меню, Esc в корне, клавиша меню, «Выход» и обе клавиши
  - «Сразу пушить не надо, сначала локальную версию программы обнови, я потестирую» — push, тег и релиз только после проверки пользователем
  - Замена модели распознавания на Parakeet — только с согласия пользователя (ADR 0001)
  - Публикация релизов на GitHub разрешена: «выпускай новый релиз», «добавляй в релизы на Гитхабе» — APK кладётся в GitHub Release
  - Мобильная версия — «только Андроид»; iOS и Google Play не делаем
  - Кнопка — «как у Виспера плавающая кнопка записи, когда ставишь курсор в область набора текста»; своя клавиатура не нужна
  - «если я слабым нажатием сразу начну тянуть, кнопка будет перетягиваться. А если я сразу нажимаю чётко на кнопку, оно должно сразу срабатывать» — запись с касания, сдвиг в первые 250 мс — перетаскивание (сила нажатия не используется); увёл далеко во время записи — отмена
  - После распознавания — галочка, вставка по нажатию, сброс через 10 с или при уходе из поля; прямой режим — в настройках; по умолчанию «режим с галочкой»; на галочке тап вставляет, удержание 300 мс — новая запись
  - Настройки на телефоне: разрешения, язык, выгрузка модели, пробная диктовка, вибрация — «Пункт 3, всё верно»
  - «давай всё же введи счётчик версий для мобильного приложения отдельный. Начинаем с версии 1» — Android: теги `android-vX.Y.Z` с 1.0.0, Windows: `vX.Y.Z`
  - Кнопка — «квадратной со сглаженными углами, как у Whisper» (не круг); волны до +20 % во время записи, пружина, «дыхание» при распознавании — «Делай так, как написал»
  - Вибрация при нажатии — переключатель в настройках, по умолчанию выключена; клик при касании, тик при отпускании — «попробуй так всё равно нужно на практике смотреть»
  - Подсказка поля не попадает в текст; буфер обмена в Telegram не затирается (вставка через буфер — только для нестандартных полей)
  - Перетаскивание не показывает запись: звук с касания, волны — через 250 мс, если палец не поехал («нужно найти компромисс между тем, чтобы отклик ощущался достаточно быстрым, но и при этом не срабатывал сразу»)
  - Сборку ведёт оркестратор Opus, таски — исполнители Sonnet («Опус оркестратор сонет работает»)
  - ПК, меню трея: стрелка подменю — левее цифры, смотрит влево; галочка — справа; подменю — слева
  - ПК, меню трея: зазор стрелка–цифра = цифра–название
  - «как закончишь, давай грузи на Git» — push `main` после локальной проверки; тег и релиз — только по отдельной просьбе
  - «и андроид релиз нужно публиковать на гит» — Android-релизы тоже выпускаем на GitHub: APK в Release, тег `android-vX.Y.Z`, не Latest
  - ПК, меню трея: повторное нажатие цифры пункта — как Enter («Если я повторно нажал на 2, он работает как Enter»); после открытия подменю цифры относятся к нему; Esc — «вернуться на шаг назад»
  - Заголовки релизов на GitHub: `Voice Bridge <версия> Desktop` и `Voice Bridge <версия> Android` — «в начале идёт название Voice Bridge, потом идёт версия, и потом идёт либо десктоп, либо Андроид одним словом»; «Десктоп и Android на английском латинице»
- Код как есть — `notes.md` этой сборки.

## Границы, решённые в спецификации

### `src/config.rs` — хранение выбранных программ
- В `Settings` новое поле `pub ignored_apps: Vec<String>`; `Default` — `Vec::new()`; в `Settings::parse` — `field(&fields, "ignored_apps", &mut settings.ignored_apps)`. Старый/битый JSON и неверный тип поля дают пустой список, остальные поля не сбрасываются.
- Значения — нормализованные ключи `ignore::app_key`, записываются приложением после окна выбора программ; сравнение всегда через `ignore::app_key`/`Rules::ignores_key`.

### `src/ignore/mod.rs` — правила, сессия Windows, foreground, `Suppressor`
```rust
use std::io;
use crate::hotkey::Input;

#[derive(Debug, Clone, PartialEq, Eq, Default)]
pub struct Rules {
    pub until_reboot: bool,
    pub apps: Vec<String>,
}
impl Rules {
    pub fn app_count(&self) -> usize;          // число выбранных ключей
    pub fn ignores_key(&self, key: &str) -> bool; // true, если until_reboot или key среди apps (через app_key)
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Program {
    pub name: String, // человекочитаемое название
    pub key: String,  // ignore::app_key полного пути exe
}

/// Нормализованный ключ приложения: trim, `\` вместо `/`, нижний регистр Unicode.
pub fn app_key(path: &str) -> String;
/// Имя по ключу для отсутствующей в каталоге сохранённой программы: имя файла без `.exe` (без пути).
pub fn app_name(key: &str) -> String;

/// Флаг «игнорировать до перезагрузки компьютера»: читает/пишет volatile-ключ
/// `HKCU\Software\VoiceBridge`, значение `IgnoreHotkeyUntilReboot` (REG_DWORD).
/// `set_until_reboot(false)` удаляет значение; ошибки реестра возвращаются как `io::Error`.
pub fn until_reboot() -> bool;
pub fn set_until_reboot(on: bool) -> io::Result<()>;

/// Полный путь exe активного окна как `app_key`; `None` — нет окна/PID/доступа.
pub fn foreground_key() -> Option<String>;

/// Каталог программ (см. спецификацию §6):.sort по названию без регистра, ключи уникальны.
pub fn catalog() -> Vec<Program>;

/// Чистый фильтр событий диктовки без Win32. Возвращает true, если событие надо пропустить
/// мимо `Recognizer` (и не поглощать). `idle` = распознаватель свободен, `hotkey_part` =
/// `Recognizer::uses(input)`.
#[derive(Debug, Default)]
pub struct Suppressor { /* private */ }
impl Suppressor {
    pub fn intercept(
        &mut self,
        input: Input,
        down: bool,
        idle: bool,
        hotkey_part: bool,
        rules: &Rules,
        foreground_ignored: impl FnOnce() -> bool,
    ) -> bool;
}
```
Поведение `Suppressor::intercept`:
- Если `input` уже в списке подавленных: на `down` (автоповтор) и на `up` вернуть `true`; на `up` убрать из списка. Событие не попадает в `Recognizer`.
- Иначе если `down && idle`:
  - `rules.until_reboot` → подавить (`true`), `foreground_ignored` не вызывать;
  - иначе если `!rules.apps.is_empty() && hotkey_part && foreground_ignored()` → подавить (`true`).
- Иначе `false` (событие идёт в `Recognizer` как раньше).
- Колесо (`Input::WheelUp`/`WheelDown`) при подавлении не запоминается в списке (у него нет отпускания) — просто `true` на это событие. Клавиши/кнопки мыши запоминаются до `up`.
- Подавление начинается только при `idle`; уже идущая запись/удержание/`Pending` не прерываются.
- `catalog()` источники: ярлыки `.lnk` в `FOLDERID_Programs` и `FOLDERID_CommonPrograms` (COM `IShellLinkW` + `IPersistFile::Load`/`GetPath`, цель — существующий `.exe`, имя — имя файла ярлыка без расширения); записи `Uninstall` в `HKCU`, `HKLM`, `HKLM\Software\WOW6432Node` (`DisplayName` + существующий `.exe` из `DisplayIcon` после снятия кавычек/`,индекса` и раскрытия `%переменных%`); `App Paths` в `HKCU` и `HKLM` (`Software\Microsoft\Windows\CurrentVersion\App Paths`, значение по умолчанию подключа — существующий `.exe`, имя — имя файла без расширения); запущенные приложения с видимым окном верхнего уровня (`EnumWindows`, путь через `GetWindowThreadProcessId`+`OpenProcess`+`QueryFullProcessImageNameW`, имя — stem exe). Дедуп по `key`, приоритет имени: ярлык → `DisplayName` → `App Paths` → запущенное. Ошибки источников игнорируются, частичный список возвращается.

### `src/hotkey/mod.rs`
```rust
impl Recognizer {
    /// Входит ли ввод в назначенную горячую клавишу (части `parts`).
    pub fn uses(&self, input: Input) -> bool;
}
```
Чистая логика `Recognizer` не меняется.

### `src/hook/mod.rs`
- `Hook::install(hotkey: Hotkey, initial_ignore: crate::ignore::Rules, sink: impl Fn(HookEvent) + Send + 'static) -> io::Result<Hook>` — начальные правила передаются в нить хуков и кладутся в `State` до установки хуков и обработки первого события; `Hook::set_ignore(&self, rules: crate::ignore::Rules)` остаётся для изменений на лету и шлёт `Command::SetIgnore(rules)` (тем же путём `mpsc` + `PostThreadMessageW`, что остальные команды).
- `State` хранит `ignore: Rules` и `suppressor: Suppressor`.
- В `State::input` до `self.dictation_input(event, &mut actions)`:
  - вызвать `suppressor.intercept(input, down, recognizer.is_idle(), recognizer.uses(input), &ignore, || foreground_key().is_some_and(|k| ignore.ignores_key(&k)))` (аккуратно развести заимствования полей `State`; closure вызывается только по правилам `intercept`);
  - если `true` — не передавать событие в `dictation_input` и `swallow = false`; `actions` от диктовки пусты;
  - `ComboTrigger` клавиши меню продолжает получать события как раньше, независимо от подавления диктовки;
  - `Command::SetIgnore(rules)` обновляет `state.ignore`; `suppressor` не очищается (зажатые клавиши остаются подавленными до своего `up`); `Command::SetHotkey`/`Reset` не ломают `suppressor`.
- `Hook::install(hotkey, initial_ignore, sink)` получает начальные правила; приложение вычисляет `Rules { until_reboot: ignore::until_reboot(), apps: settings.ignored_apps.clone() }` до установки хука и передаёт их в `install`; отдельный `set_ignore` при старте не нужен, он используется для изменений на лету.

### `src/tray/mod.rs`, `src/tray/menu.rs`, `src/tray/window.rs`
- `TrayCommand` новые варианты: `ToggleIgnoreHotkey`, `OpenIgnoredApps`.
  - `keeps_menu_open()`: `ToggleIgnoreHotkey` → `true`; `OpenIgnoredApps` → `false`.
  - Новый `pub fn is_toggle(&self) -> bool`: `true` для `ToggleAutostart` и `ToggleIgnoreHotkey`, иначе `false`.
- `MenuState` новые поля: `pub ignore_until_reboot: bool`, `pub ignored_apps: usize`.
- `menu::entries` корень: `Микрофон`, `Режим памяти`, `Запускать вместе с Windows`, `Язык (Language)`, `Настройки`, **`Игнорирование нажатий`** (подменю), разделитель, `Выход` (номера 1–5, 6, —, 7).
  - Дети «Игнорирование нажатий»:
    1. `Entry::item(tr("Игнорировать", "Ignore"), TrayCommand::ToggleIgnoreHotkey).checked(state.ignore_until_reboot).hint(tr("до перезагрузки", "until reboot").to_string())`;
    2. `Entry::item(tr("В программах…", "In apps…"), TrayCommand::OpenIgnoredApps)`; если `state.ignored_apps > 0`, `.hint(format!("{}: {}", tr("выбрано", "selected"), state.ignored_apps))`.
- `Session::choose`: любой пункт с `command.is_toggle()` уходит в `pending` (в том числе уже отмеченный); остальные отмеченные непереключаемые пункты игнорируются как раньше; `keeps_menu_open` — в `pending`, иначе в `done`. Повторная цифра/Enter работают через общий `choose`.
- `tray::window` открывает для `tray::apps` наружу (в пределах crate): `pub(super) fn take_foreground(window: HWND)`, `pub(super) fn monitor_at(x: i32, y: i32) -> (RECT, i32)`, `pub(super) fn fit_in_work(work: RECT, size: (i32, i32), at: (i32, i32)) -> (i32, i32)`. `SendInput` для Alt остаётся только в `tray::window::take_foreground`.

### `src/tray/apps.rs` — окно выбора программ
```rust
use crate::ignore::Program;

/// Показывает небольшое окно со списком программ и возвращает итоговые
/// отмеченные ключи (отсортированные/уникальные). Ошибка создания окна — вернуть selected как есть.
pub fn pick_ignored_apps(programs: &[Program], selected: &[String]) -> Vec<String>;

/// Чистый предпросмотр для tests/screens.rs (без окон).
pub fn preview(programs: &[Program], selected: &[String], hover: Option<usize>, first: usize, dpi: i32) -> Canvas;
```
- Итоговые публичные имена в `tray`: `tray::pick_ignored_apps(programs: &[Program], selected: &[String]) -> Vec<String>` и `tray::ignore_apps_preview(programs: &[Program], selected: &[String], hover: Option<usize>, first: usize, dpi: i32) -> Canvas` (делегируют в `apps`).
- Окно: класс `VoiceBridgeIgnoreApps`, layered popup (`WS_EX_TOPMOST | WS_EX_TOOLWINDOW | WS_EX_LAYERED`), `Canvas`, `theme`-токены, `icons::draw`; заголовок `tr("Игнорировать нажатия в программах", "Ignore key presses in apps")`, подсказка `tr("Enter — отметить · Esc — закрыть", "Enter — toggle · Esc — close")`. Не более 8 видимых строк; при пустом списке/выборе — `tr("Программы не найдены", "No programs found")`.
- Модель строк (чистая, тестируемая): строки = каталог (в его порядке) + сохранённые ключи, которых нет в каталоге, в конце с именем `ignore::app_name(key)` и `checked = true`; у каждой строки `name`, `key`, `checked`. Переключение меняет `checked`; итог — ключи отмеченных строк, отсортированные по ключу и без дублей. Подсветка/`first`/прокрутка: в окне до 8 строк; стрелки вверх/вниз, PageUp/PageDown (±8), Home/End; колесо ±3 строки; подсветка всегда в пределах `[first, first + 8)`. Enter/Пробел/клик по строке переключают; Esc/клик вне/потеря активации/захвата закрывают; возвращается итог.

### `src/app/mod.rs`
- `App` новое поле `ignore_until_reboot: bool`; при старте `let ignore_until_reboot = ignore::until_reboot();`, `let initial_ignore = ignore::Rules { until_reboot: ignore_until_reboot, apps: settings.ignored_apps.clone() };` и `Hook::install(settings.hotkey.clone(), initial_ignore, sink)` до сборки `App`; остальные команды хуку ставятся после сборки как раньше.
- `impl App { fn ignore_rules(&self) -> ignore::Rules { Rules { until_reboot: self.ignore_until_reboot, apps: self.settings.ignored_apps.clone() } } }`.
- `menu_state` заполняет `ignore_until_reboot: app.ignore_until_reboot`, `ignored_apps: app.settings.ignored_apps.len()`.
- `App::on_command`:
  - `TrayCommand::ToggleIgnoreHotkey`: `desired = !self.ignore_until_reboot`; `ignore::set_until_reboot(desired)`; при `Ok` обновить поле и `hook.set_ignore(self.ignore_rules())`; при `Err(e)` — `self.say(format!("{}: {e}", tr("Игнорирование не изменено", "Ignoring not changed")), MESSAGE_TIME)` и состояние не менять. `settings.json` не пишется.
  - `TrayCommand::OpenIgnoredApps`: в `on_command` — no-op (команда приходит только в `MenuOutcome::command`, потому что не `keeps_menu_open`).
- `open_menu`: после `let outcome = tray::show_menu(...)` разобрать `outcome.command` в `with_app`: для `OpenIgnoredApps` выставить локальный флаг `open_apps = true` (не звать `on_command`), для остальных — `app.on_command(command)`. Затем `MENU_OPEN.set(false)`; если `open_apps`, вызвать `open_ignored_apps(window)` вне заимствования `App`:
  - `with_app(|app| (ignore::catalog(), app.settings.ignored_apps.clone()))` → `tray::pick_ignored_apps(&programs, &selected)`; если результат отличается от `selected` — в `with_app`: `app.settings.ignored_apps = picked; app.hook.set_ignore(app.ignore_rules()); app.save();`.
- Временный флаг не хранится в `Settings`; `App` не делает для него `save()`.

### Тестовые швы и требования к тестам
- Unit в `src/ignore/mod.rs`: `app_key` (регистр, `/`→`\`, trim), `app_name`, `Rules::ignores_key`/`until_reboot`, `Suppressor::intercept` (глобальный флаг; приложения+`hotkey_part`; ленивость closure; отпускание снимает подавление; автоповтор; колесо не залипает; не-idle не подавляет; подавление только при down), парсинг `DisplayIcon`/слияние каталога — на чистых данных.
- Unit в `src/ignore/mod.rs` для volatile-ключа могут использовать отдельное тестовое имя ключа/значения и обязательно удалять его; рабочий `HKCU\Software\VoiceBridge` в тестах не оставлять.
- `src/tray/menu.rs`: обновить тест корня/номеров/«Настройки»; проверить новый подменю, подписи/hint/checked, номера 1–2 и действия.
- `src/tray/window.rs`: цифра 6 открывает «Игнорирование нажатий», 1 переключает `ToggleIgnoreHotkey` через `pending` (и при уже отмеченной галочке), 2 возвращает `OpenIgnoredApps` в `done`; Esc из подменю возвращает в корень; `toggle` «Запускать вместе с Windows» не регрессирует.
- `src/tray/apps.rs`: модель строк (каталог + отсутствующие сохранённые в конце, checked), переключение, сортировка/уникальность результата, прокрутка/клавиши/PageUp/PageDown/Home/End, пустой список.
- `tests/config.rs`: обновить литералы `Settings`, добавить round-trip `ignored_apps`, старый JSON без поля → пустой, битое поле не сбрасывает остальные.
- `tests/windows.rs` и `src/tray/{menu,window}.rs` — обновить все литералы `MenuState` новыми полями.
- `tests/screens.rs` — добавить вызов `tray::ignore_apps_preview` (например, 96/144 dpi, отмеченные/неотмеченные, пустой список) для визуальной проверки; без изменений в `tests/common`.
- `cargo fmt --check && cargo clippy --all-targets -- -D warnings && cargo test` должны проходить; тяжёлые `transcribe`-тесты не трогать.

## Что построили таски

- T01: `Rules`, `app_key`, `app_name`, `catalog`, `foreground_key`, `Suppressor::intercept`, `Hook::set_ignore(Rules)`, `tray::pick_ignored_apps(...) -> Vec<String>`, `tray::ignore_apps_preview(...) -> Canvas`; `Settings.ignored_apps`, `TrayCommand::{ToggleIgnoreHotkey, OpenIgnoredApps}`, `TrayCommand::is_toggle`, поля `MenuState::{ignore_until_reboot, ignored_apps}`.
- F1: `Hook::install(hotkey, initial_ignore: Rules, sink) -> io::Result<Hook>` — начальные правила ставятся в `State` до установки хуков и первого события; `set_ignore` остаётся для изменений на лету.
