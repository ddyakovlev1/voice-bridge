# Архитектура

Один крейт: библиотека `voice_bridge` (`src/lib.rs`) и бинарник `voice-bridge` (`src/main.rs`). Решения и их причины — в `docs/adr/`; здесь только устройство.

## Потоки (нити)

| Нить | Что делает | Как говорит с остальными |
|---|---|---|
| Главная (`app`) | окно-диспетчер, цикл сообщений, таймеры, запись, трей, индикатор | принимает `WM_EVENT`, события берёт из `mpsc` |
| Хуки (`hook`) | хуки клавиатуры и мыши, `Recognizer`, `ComboTrigger` (клавиша меню), `Capture` | `HookEvent` через sink -> `mpsc` -> `PostMessage(WM_EVENT)`; команды в нить — `mpsc` + `PostThreadMessage` |
| Распознавание (`src/app/worker.rs`) | владеет `Engine`, выгрузка в простое, печать | получает `Job`, шлёт `Report` тем же путём, что и хук |
| Запись (`audio`) | поток `cpal` | `level()` читается по таймеру главной нити, `finish()` отдаёт 16 кГц моно |

## Поток данных диктовки

1. Хук (`hook`): низкоуровневый колбэк делает только лёгкую работу и передаёт `Input` в `Recognizer`; возвращённый `swallow` решает, проглотить ли событие. Свои `SendInput` помечены `inject::OWN_INPUT` и пропускаются мимо; фальшивый LCtrl от AltGr (scan 0x21D) отбрасывается.
2. Распознаватель жеста (`hotkey::Recognizer`): без Win32, время приходит параметром (`Duration` от общей точки). Выдаёт `Action::{Start, Record, Reveal, Stop, Cancel, Replay, Press, Mask}`; хук исполняет `Replay`/`Press`/`Mask` через `inject`, а остальное отдаёт приложению как `HookEvent`. Сочетание из одних модификаторов (правый Ctrl): `Record` — запись идёт с нажатия без индикатора, `Reveal` после `HOLD_THRESHOLD` показывает индикатор и грузит модель, сочетание или касание быстрее порога — тихий `Cancel`. Потерянные отпускания: видимые клавиши сверяются с `inject::is_down` (`sync`), скрытые (система их не видит) — по `STALE_REPEAT`. Хуки переустанавливаются раз в 5 с (Windows снимает хук молча). Повторный down уже нажатой клавиши (автоповтор) игнорируется. Одиночная кнопка мыши или печатающая клавиша стартует только после `HOLD_THRESHOLD`; колесо — переключатель (первый поворот старт, второй стоп).
3. Запись (`app::start_recording` -> `audio::Recorder`): на `Start` приложение шлёт `Job::Load` (модель грузится, пока человек говорит) и открывает микрофон; `Stop` -> `finish()`. Короче `MIN_RECORDING` или без звука (`audio::has_sound`) — выбрасывается. Предел записи — `audio::MAX_SECONDS`.
4. Распознавание (`asr::Engine::transcribe`): `chunks::split` режет по паузам на куски до 25 с -> мел-признаки (`features`) -> энкодер -> жадный RNN-T декод (decoder + joint) -> словарь. Возвращает сырой текст модели.
5. Очистка (`cleanup::clean`): правила убирают заминки, вставные слова, повторы, чинят запятые, пробелы, заглавные. Если `inject::has_text_target` (UI Automation) говорит, что поля для ввода нет, текст идёт в буфер обмена. Тексты интерфейса на двух языках: `lang::tr`. Перед вставкой `cleanup::for_insertion` добавляет пробел на конце, чтобы следующая диктовка не слиплась с этой.
6. Ввод (`worker::deliver` -> `inject`): ждёт физического отпускания всех частей сочетания и модификаторов (`RELEASE_TIMEOUT`), затем `type_text` (Unicode через `SendInput`). При `InjectError::{Elevated, Blocked}` или таймауте текст уходит в буфер обмена, индикатор говорит «Скопировано, Ctrl+V».
7. Отчёт: `Report::Done(сообщение)` -> главная нить обновляет индикатор. Записи обрабатываются по очереди, тексты вставляются по порядку (`App::pending` — счётчик в работе).

Назначение клавиши: `Hook::start_capture` -> `hotkey::Capture` -> `HookEvent::CaptureHeld`/`Captured` -> приложение сохраняет `settings.json` и вызывает `Hook::set_hotkey`. Клавиша меню — тем же путём: `Hook::start_menu_capture` -> `Capture::keyboard_only` (мышь и колесо мимо, одиночный Delete -> `CaptureOutcome::Cleared`, «не задана»), результат — в `Settings::menu_hotkey` и `Hook::set_menu_hotkey`. Совпадение с другой клавишей (`hotkey::conflicts`, порядок частей не важен) не сохраняется, полоска говорит, чем клавиша занята.

Клавиша меню: в нити хуков `hotkey::ComboTrigger` видит все клавиши и срабатывает один раз на нажатии, собравшем сочетание (без лишних модификаторов); глотает это нажатие и его отпускание, модификаторы пропускает; при Win/Alt в сочетании хук шлёт `inject::mask`. Во время захвата клавиши и записи диктовки (`Recognizer::is_idle` — нет) молчит. `HookEvent::MenuHotkey` -> приложение шлёт себе `WM_MENU_KEY` (меню открывается вне заимствования `App`): меню открыто — `tray::close_open_menu()`, иначе открывается у значка.

## Меню трея

`app::open_menu` снимает `MenuState` и зовёт `tray::show_menu(window, &state, origin, &mut apply)`; цикл сообщений меню свой (`tray::window::run`), окно приложения в это время получает сообщения.

- Значок на `NOTIFYICON_VERSION_4` (ставится в `Tray::add` после `NIM_ADD`, значит и после `TaskbarCreated`; подсказке нужен `NIF_SHOWTIP`). В `WM_TRAY` событие — в младшем слове `lParam` (`tray::icon_event`): `NIN_SELECT` и `WM_CONTEXTMENU` (щелчки) -> меню у курсора (`MenuOrigin::Pointer`), `NIN_KEYSELECT` (Win+B -> Enter/Пробел) -> у значка. Мышиные `WM_*BUTTON*` с версией 4 тоже приходят и не обрабатываются.
- У значка: `Tray::icon_rect` (`Shell_NotifyIconGetRect`) -> `MenuOrigin::Icon(rect)`, место считает чистая `tray::menu_position` (со стороны панели задач; значок внутри рабочей области — над ним); прямоугольника нет — у курсора. Открытое так меню подсвечивает пункт 1. Окно меню берёт передний план (`take_foreground`): если система отказала, своё помеченное нажатие Alt снимает запрет.
- Повторный щелчок по значку: щелчок мимо меню закрывает его и попадает в `MenuOutcome::closed_by_click_at`; приложение запоминает точку и время, и пришедший следом щелчок по значку (`tray::reopen_is_ignored`: внутри прямоугольника значка, не позже `REOPEN_GUARD_MS` = 500 мс) меню не открывает.

- Модель и раскладка — `tray::menu` без окон: `entries(&MenuState)` (корень: Микрофон, Режим памяти, Запускать вместе с Windows, Язык, Настройки → «Клавиша диктовки…», «Клавиша меню…»; разделитель; Выход), `Panel` (строки, номера `number`/`index_of` — порядок среди не-разделителей с 1, отрисовка: номер `INK_2` в колонке `MENU_NUMBER_COLUMN` слева от отметки).
- Ввод: стрелки, Enter/Пробел/→, Esc и ← (назад из подменю, в корне Esc закрывает), цифры верхнего ряда и NumPad — `menu::NumberInput` (вторая цифра в пределах `NUMBER_CHORD_MS` даёт двузначный номер). Цифра только подсвечивает пункт уровня с фокусом; в корне выбор другого пункта закрывает открытое подменю.
- Выбор настройки (`TrayCommand::keeps_menu_open`) не закрывает меню: цикл зовёт `apply` (приложение исполняет `App::on_command` и отдаёт свежий `MenuState`), меню перестраивается с той же подсветкой, подменю и фокусом (ADR 0017). Назначение клавиш и выход закрывают меню и возвращаются в `MenuOutcome`.
- Мышь к подменю по диагонали: пока курсор в треугольнике от точки, где он покинул пункт, до ближнего края подменю (`menu::in_safe_triangle`), переключение ждёт до `SUBMENU_GRACE_MS`.
- Закрывают меню щелчок мимо (`MenuOutcome::closed_by_click_at`), потеря фокуса, Esc в корне, клавиша меню (`tray::close_open_menu`) и закрывающие команды.

Режим CLI: `--transcribe <wav>` проходит те же шаги 4–5 без хука, записи и ввода (`main::transcribe`).

## Границы модулей

- `config` — формат `settings.json` и типы клавиш (`Input`, `Hotkey`, `MouseButton`, `MemoryMode`); `Settings::load` не падает, при ошибке отдаёт умолчания. `hotkey` реэкспортирует типы и добавляет `Display`.
- `hotkey` — без Win32 и без часов: единственный модуль жеста, тестируется напрямую (`tests/hotkey.rs`).
- `hook` — единственное место, где живут хуки ввода; в колбэках только лёгкая работа и отправка сообщений.
- `asr` — единственный, кто знает про ONNX Runtime, мел-признаки, декодирование и нарезку. `init_runtime(dll)` — один раз на процесс, `Engine::load` повторяем (выгрузка = `drop`).
- `inject` — единственный, кто шлёт `SendInput` (исключение — Alt окна меню для переднего плана, `tray::window`) и трогает буфер обмена; `autostart` — единственный, кто трогает реестр.
- `theme` (цвета-токены, `Canvas`), `icons`, `overlay`, `tray` — собственная отрисовка; `overlay::render` и `tray::menu` собирают кадры без окон, поэтому их можно проверять картинками (`tests/screens.rs`).
- `app` — единственный, кто знает всех; наружу только `run()`.

## Соглашения

- Все пути — от `std::env::current_exe()`: `dist\voice-bridge.exe`, `dist\onnxruntime.dll`, `dist\model\`, `settings.json` (создаётся при первом запуске).
- Один экземпляр — именованный mutex `VoiceBridge.SingleInstance`.
- Первый запуск = нет `settings.json`: уведомление и немедленное сохранение файла.
- Тексты для пользователя по-русски, имена в коде по-английски; сетевого кода в программе нет; только CPU.
- Ошибки доносятся человеку сообщением на индикаторе или уведомлением трея; консоли у программы нет.
- Цвета только в `src/theme`; меню и индикатор рисует программа (тёмная тема), не системные элементы.
- Модель выгружается в простое (`MemoryMode::UnloadIdle`, 10 минут); при выгрузке отключены арена CPU и memory pattern.
- Тестовые швы: `hotkey::Recognizer`, `cleanup::clean`, `config`, `--transcribe`, плюс отрисовка (`tests/screens.rs`, `tests/windows.rs` — только собственные окна).

## Решения

`docs/adr/`: 0001 модель на CPU, 0002 отдельная `onnxruntime.dll`, 0003 `ort` без `load-dynamic`, 0004 ввод через Unicode `SendInput`, 0005 очистка правилами, 0006 собственная отрисовка меню и индикатора, 0017 меню не закрывается при выборе настройки; Android: 0007 Kotlin, 0008 кнопка в окне службы специальных возможностей, 0009 модель в APK без сжатия и без интернета, 0010 жест и состояния — чистые автоматы, 0011 вставка через `ACTION_SET_TEXT` с запасными путями, 0012 пустое поле — проба курсора и класс поля, 0013 запись с касания и окно перетаскивания 250 мс, 0014 окно кнопки с полем под волны, 0015 микрофон на своей нити, 0016 вибрация — чистая функция по уровню API.

## Android

Отдельный Gradle-проект `android/` (модуль `:app`, Kotlin, обычные View, без Compose), пакет `io.github.ddyakovlev1.voicebridge`; программа для ПК не затронута. Решения — `docs/adr/0007`–`0016`. Распознавание, очистка, язык и цвета — повтор кода для ПК на Kotlin, числа и правила те же (`src/asr`, `src/cleanup.rs`, `src/theme`).

### Потоки

| Нить | Что делает | Как говорит с остальными |
|---|---|---|
| Главная | `DictationService`: события доступности, касания кнопки, таймеры (`Handler`), запись, вставка | исполняет `Command` машины; ответы рабочей нити приходят в неё же |
| Распознавание (`RecognitionWorker`, `voice-bridge-recognizer`) | владеет `Engine`, загрузка по `preload()`, выгрузка через 10 мин простоя, если включено | очередь заданий; ответы через `RecognitionListener` в главной нити, в порядке заданий |
| Открытие микрофона (`voice-bridge-mic`) | `recorder.start()` с номером запуска, чтобы не блокировать отклик кнопки | результат — входами автомата в главной нити |
| Запись (`Recorder`) | `AudioRecord` 16 кГц моно | `level()` читается по таймеру главной нити, `finish()` отдаёт `FloatArray` |

### Поток данных диктовки

1. Фокус: `DictationService.recheckFocus` (события `TYPE_VIEW_FOCUSED`/`WINDOWS_CHANGED`/`WINDOW_STATE_CHANGED` и опрос раз в 1,5 с, пока кнопка на экране) ищет редактируемое поле не-пароль; `fieldId` -> `DictationMachine.fieldFocused`; машина отвечает `Show`/`Hide`.
2. Касание: `FloatingButtonView` (окно `TYPE_ACCESSIBILITY_OVERLAY`) -> `GestureController` (`down/move/up/tick`) -> `Gesture` (`DragBy`, `HoldStart`, `HoldEnd`, `HoldCancel`, `Tap`) -> `DictationMachine.gesture`. Запись начинается с касания (`instant`, ADR 0013): `HoldStart` на `down`; сдвиг дальше порога в первые 250 мс (`DRAG_WINDOW_MS`) — `HoldCancel` + `DragBy`, запись тихо выбрасывается; позже — перетаскивания нет, увод дальше 1,5 диаметра отменяет. В состоянии «галочка» жест прежний: удержание 300 мс. Окно кнопки больше кнопки на `halo` под волны, место кнопки хранится в её координатах (ADR 0014); отклик (проседание, вибрация по `HapticPlan`, ADR 0016) — на `ACTION_DOWN`.
3. Запись: `HoldStart` -> `StartRecording`: служба шлёт `worker.preload()` (модель грузится, пока человек говорит) и открывает `Recorder` на нити `voice-bridge-mic` сразу после касания (ADR 0015): у каждого старта свой номер, поздний или брошенный закрывается по нему; сбой приходит как `recordingFailed`. `HoldEnd` -> `StopAndRecognize(jobId, fieldId)` -> `finish()`. Короче `AudioRules.MIN_RECORDING_MS`, без звука или цифровая тишина — `machine.discarded`; предел — `AudioRules.MAX_SECONDS` (`recordingLimit`).
4. Распознавание: `worker.submit(jobId, samples)` -> `Engine.transcribe`: `Chunks.split` -> `MelFeatures` -> энкодер -> жадный RNN-T -> словарь -> сырой текст.
5. Очистка: служба в `onRecognized` применяет `Cleanup.clean` и `Cleanup.forInsertion`; пустой результат — `discarded`, иначе `machine.recognized(jobId, text, t)`.
6. Режим `CONFIRM`: кнопка показывает текст с галочкой (10 с), вставка по нажатию и только в то же поле; `DIRECT` вставляет сразу. Результат для другого поля: в `CONFIRM` сбрасывается, в `DIRECT` идёт в буфер обмена (`Insert(fieldId = null)`).
7. Вставка: `Command.Insert` -> `TextInserter.insert`: `ACTION_SET_TEXT` с текстом, собранным `TextComposer` (учитывает выделение и подсказку; пустое ли поле, решает `FieldText` по тексту, выделению, пробе курсора `ACTION_SET_SELECTION` и классу поля, ADR 0012: нестандартное поле без пробы — через буфер) -> `ACTION_PASTE` через буфер -> только буфер обмена (`InsertResult.Copied`, сообщение «Скопировано, вставьте вручную»).

Отладочный вход (только debug): `DebugDictateReceiver` -> `DictationService.dictateSamples` подставляет wav вместо `Recorder` и проходит шаги 2–7 как настоящее удержание.

### Границы модулей

- `asr`, `text`, `lang`, `dictation`, `audio.AudioRules`, `Settings`/`KeyValueStore`, `ui.Theme`, `ui.ButtonPosition` — без `android.*`, время параметром; идут в JVM-тестах. `asr` — единственный, кто знает про ONNX Runtime; `ApkModelSource` лежит там же.
- `dictation` — чистые автоматы: `GestureController` (жест) и `DictationMachine` (состояния кнопки); выход — `List<Command>`, исполняет только служба.
- `service` — единственный, кто знает про `AccessibilityNodeInfo`, окна кнопки и буфер обмена; `ui` рисует (`FloatingButtonView`, `LabelView`) и держит экран настроек (`SettingsActivity`).
- `src/debug` — приёмник wav и `TestFieldActivity`; в release не попадает.

### Соглашения

- Команды машины исполняются очередью (`exec`), не рекурсивно: иначе `Render` из ответа обгонит `Render` из того же списка.
- Служба обязана отвечать машине (`modelLoaded`, `discarded`, `failed`, `recordingFailed`): иначе кнопка зависнет в Loading/Processing.
- Тексты — `Lang.tr(русский, английский)`; цвета в hex только в `ui/Theme.kt` (`ThemeTest`).
- Сети у приложения нет: `INTERNET` снят из манифеста. Модель лежит в APK без сжатия и отображается в память из файла (`ApkModelSource`, запасной путь — копия в `noBackupFilesDir/model`).
- Настройки — `SharedPreferences` `voice_bridge` (`insertMode`, `language`, `unloadIdle`, `buttonX/buttonY`); служба следит за их изменением и применяет на лету.
- Тестовые швы: JVM (`CleanupTest`, `EngineTest` на настольном ORT, `DictationMachineTest`, `GestureControllerTest`, ...) и инструментальные на эмуляторе (`DictationEndToEndTest` и др. в `androidTest`).
