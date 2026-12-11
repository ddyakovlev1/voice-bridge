# Интерфейсы

## Правила проекта
- Rust stable, тулчейн `x86_64-pc-windows-gnu`; MSVC, cmake, CUDA на машине нет — зависимости, требующие C/C++-компиляции, не брать.
- Тексты для пользователя — по-русски; имена в коде — по-английски.
- Никакого сетевого кода в программе.
- Видеопамять не используется (только CPU).
- Модели агентов: исполнители — Sonnet, проверки и планирование — Opus.

## Границы, решённые в спецификации

Один крейт: библиотека `voice_bridge` + бинарник `voice-bridge`.

| Модуль | Владеет | Отдаёт наружу | Прячет |
|---|---|---|---|
| `config` | файлом `settings.json` рядом с exe | `Settings { hotkey: Hotkey, memory_mode: MemoryMode, microphone: Option<String> }` (None — системный), `MemoryMode::{KeepLoaded, UnloadIdle}`, `Settings::load(&Path) -> Settings` (никогда не падает), `Settings::save(&self, &Path) -> io::Result<()>` | формат |
| `hotkey` | чистой логикой жеста, без Win32 | `Input` (клавиша по VK, кнопка мыши, `WheelUp`/`WheelDown`), `Hotkey(Vec<Input>)` + `Display`, `Recognizer::new(Hotkey)`, `on_input(InputEvent{input, down, at}) -> Verdict{swallow, actions}`, `on_tick(at) -> Verdict`, `on_move(dx, dy, at) -> Verdict`; `Action::{Start, Stop, Cancel, Replay(Input), Mask}` (Mask — вколоть VK 0xE8, чтобы Win/Alt не открыли меню); `Capture` с тем же входом для назначения | пороги, состояния |
| `cleanup` | правилами очистки | `clean(&str) -> String` | списки слов |
| `asr` | моделью и ONNX Runtime | `init_runtime(dll: &Path) -> Result<()>` (один раз на процесс), `Engine::load(model_dir: &Path) -> Result<Engine>` (повторяемо), `Engine::transcribe(&mut self, samples_16k: &[f32]) -> Result<String>` (сырой текст модели, длинное режет сам) | мел-признаки, декодирование, нарезку |
| `audio` | микрофоном | `list_devices() -> Vec<String>`, `Recorder::start(device: Option<&str>) -> Result<Recorder>`, `fell_back() -> bool`, `level() -> f32`, `finish() -> Vec<f32>` (16 кГц моно) | WASAPI, ресемплинг |
| `inject` | вводом текста | `type_text(&str) -> Result<(), InjectError>`, `copy_to_clipboard(&str) -> Result<()>` | SendInput |
| `autostart` | ключом `HKCU\...\Run` | `is_enabled() -> bool`, `set(bool) -> Result<()>` | реестр |
| `hook` | низкоуровневыми хуками клавиатуры и мыши | установка хуков, поток событий из `Recognizer` в окно приложения | Win32 |
| `overlay` | окном индикатора | `Overlay::show(OverlayState)`, `OverlayState::{Hidden, Recording{level}, Processing, Loading, Capture, Message(String)}` | отрисовку |
| `tray` | значком и меню | команды меню `TrayCommand::{ChangeHotkey, ToggleAutostart, SetMemoryMode(MemoryMode), SetMicrophone(Option<String>), Exit}` | Win32 |
| `app` | оркестровкой, рабочим потоком распознавания, выгрузкой модели | `run()` | всё |

Командная строка: `voice-bridge.exe --transcribe <файл.wav>` печатает распознанный и очищенный текст и выходит.

Каталоги: `dist\voice-bridge.exe`, `dist\onnxruntime.dll`, `dist\model\`, `dist\settings.json`.

Тестовые швы: `hotkey::Recognizer`, `cleanup::clean`, `config`, `--transcribe`.

## Команды
- Проверка одной командой: `cargo fmt --check && cargo clippy --all-targets -- -D warnings && cargo test`
- Один тестовый файл: `cargo test --test <имя>`
- Установка модели и библиотеки: `powershell -ExecutionPolicy Bypass -File setup.ps1` (кладёт в `dist\`)
- Сборка в `dist\`: `powershell -ExecutionPolicy Bypass -File build.ps1`
- Не трогать: `.autopilot/`, `AGENTS.md`, `CLAUDE.md` (кроме раздела команд, который заполняет оркестратор). `dist/` и `target/` не коммитятся.
- Качать из интернета разрешено пользователем только: крейты с crates.io, модель из huggingface.co/istupakov/gigaam-v4-onnx, ONNX Runtime из релизов github.com/microsoft/onnxruntime — всё внутри папки проекта.

## Проверенные технические факты (проверка плана, Opus, 2026-12-11)

Модель — `huggingface.co/istupakov/gigaam-v4-onnx`, URL `.../resolve/<commit>/<file>` (закрепить хеш коммита, не `main`). Ровно 4 файла (байты):
`v4_rnnt_encoder.int8.onnx` 246558713 · `v4_rnnt_e2e_decoder.int8.onnx` 2156586 · `v4_rnnt_e2e_joint.int8.onnx` 695687 · `v4_rnnt_e2e_vocab.txt` 9982.
Файлы без `_e2e` — другая, «сырая» голова: без пунктуации.

Признаки (`gigaam_v4`, сверить с `onnx-asr`: preprocessors/gigaam.py, fbanks.py): 16 кГц, float32 [-1,1]; n_fft = win = 320, hop 160; периодический Hann; без паддинга и центрирования; |X|² (161 бин); 64 мела HTK, без нормировки, 0–8000 Гц, треугольники в Гц по linspace(0,8000,161); `ln(clamp(x,1e-9,1e9))`; без дизеринга и преэмфазы. Кадров `(N-320)//160+1`.

Сессии (типы читать из `session.inputs`, не угадывать):
- encoder: `audio_signal` f32 [1,64,T], `length` [1] → `encoded` f32 [1,D,T'], `encoded_len` int32. Перед декодированием транспонировать в [T',D].
- decoder: `x` [1,1], `h.1`,`c.1` f32 [1,1,320] (старт — нули) → `dec`,`h`,`c`.
- joint: `enc` [1,D,1], `dec` [1,320,1] → `joint`, 1025 логитов.
Жадно: blank = `<blk>` = 1024; не больше 10 токенов на кадр; стартовый токен = blank; h/c обновляются только после небланкового токена.
Словарь: строки `<токен> <id>`; `▁` → пробел, склеить, обрезать пробелы слева.

Сборка (windows-gnu, gcc и windres нет):
- нельзя крейты с `cc`/bindgen/C-кодом; иконку и DPI задавать в рантайме;
- `ort = { version = "=2.0.0-rc.15", default-features = false, features = ["std","ndarray","load-dynamic","api-NN"] }`, `api-NN` ≤ минорной версии DLL;
- ONNX Runtime: закрепить тег `v1.32.0` (не latest), архив `onnxruntime-win-x64-<ver>.zip`, CPU-пакет, dll в `lib\`;
- DLL грузить только по абсолютному пути от `current_exe()` (в System32 есть своя старая);
- микрофон открывать в `default_input_config()` и ресемплировать (`rubato`); поток cpal — не в UI-потоке;
- `setup.ps1` для PowerShell 5.1: `$ProgressPreference='SilentlyContinue'`, качать в `.part`, переименовывать после проверки размера;
- при `windows_subsystem="windows"` для `--transcribe` нужен `AttachConsole(ATTACH_PARENT_PROCESS)`.
- Все пути (`settings.json`, `model\`, dll) — от `current_exe()`, не от текущего каталога.

Win32:
- свои `SendInput` помечать в `dwExtraInfo`, хук пропускает их мимо `Recognizer`;
- в процедуре хука только лёгкая работа и `PostMessage`;
- `Recognizer` игнорирует повторный down уже нажатой клавиши (автоповтор) — это тоже тестируется;
- AltGr шлёт фальшивый LCtrl (scan 0x21D) — отфильтровывать;
- текст набирать только после физического отпускания всех частей сочетания (`GetAsyncKeyState`); вне BMP — суррогатная пара;
- `SendInput` не сообщает о блокировке UIPI: проверять повышенные права процесса переднего окна (отказ доступа = повышенный);
- X1/X2 — из старшего слова `mouseData`;
- трей: `SetForegroundWindow` перед `TrackPopupMenu`, `WM_NULL` после; `TaskbarCreated`; один экземпляр — именованный mutex;
- индикатор: `WS_EX_NOACTIVATE|TOPMOST|TOOLWINDOW|LAYERED|TRANSPARENT`, `SW_SHOWNOACTIVATE`;
- первый запуск = нет `settings.json`: показать уведомление и сразу сохранить файл;
- выгрузка модели: отключить арену CPU и memory pattern, иначе память может не освободиться;
- `autostart::is_enabled` учитывает и `Explorer\StartupApproved\Run`; путь в кавычках.

## Построено таском 01
- `config::{Settings{hotkey, memory_mode, microphone}: Default, load(&Path), save(&Path) -> io::Result<()>}`; `config::{Hotkey(Vec<Input>), Input::{Key(u16), Mouse(MouseButton), WheelUp, WheelDown}, MouseButton::{Left, Right, Middle, X1, X2}, MemoryMode}` — типы клавиш объявлены в `config`, `hotkey` их реэкспортирует и добавляет `Display`.
- `asr::{init_runtime(&Path), Engine::load(&Path), Engine::transcribe(&mut self, &[f32]), wav::read_16k(&Path), wav::resample_to_16k(&[f32], u32), SAMPLE_RATE, Error, Result}`; `cleanup::clean(&str) -> String`.
- Зависимости windows-gnu: крейты на `windows-link`/raw-dylib не собираются (нет `as`). Брать `windows-sys 0.59` и `cpal 0.15`.
- `ort` — без `std`/`load-dynamic`/`ndarray` (feature `alternative-backend`), DLL грузится своим кодом через `ort::set_api`. Не менять.
- Замеры (release, i5-12450H): фраза 9 с → 0,34–0,46 с; память с моделью 302–315 МБ (пик при загрузке ~550), после выгрузки 37 МБ.

## Построено таском 02
- `hotkey::{Recognizer::{new, on_input, on_tick, on_move(dx,dy,at), deadline, watches_movement, visible_held, reset, forget}, Capture::{new(at), on_input, on_tick, deadline, is_finished, forget}, CaptureOutcome::{Assigned(Hotkey), Cancelled}, Action::{Start, Stop, Cancel, Replay(Input), Press(Input), Mask}, Hotkey: Display}`; время — `Duration` от общей точки.
- `hook::{Hook::{install(Hotkey, sink), set_hotkey, start_capture, reset}, HookEvent::{Start, Stop, Cancel, Captured}}`.
- `audio::{list_devices, Recorder::{start, fell_back, level, finish}, has_sound, MAX_SECONDS}`; `inject::{type_text -> Result<(), InjectError::{Elevated, Blocked}>, copy_to_clipboard, is_down, OWN_INPUT}`.
- `autostart::{is_enabled, set, refresh}`; `overlay::{Overlay::{new, show}, OverlayState}`; `tray::{TrayCommand, MenuState, Tray}`; `app::run() -> ExitCode`.
- Зависимости: `cpal 0.15`, `windows-sys 0.59`.

## Построено таском 03
- `theme::{Color, токены-константы, cubic_bezier, ease_out, ease_in_out, animations_enabled, Canvas, Rect, TextStyle, measure_text}`; hex только в `theme` (тест проверяет).
- `icons::{Icon, draw, draw_with, app_icon(size, Color)}`; `overlay::{Frame, render, pill_size, margin, tone_of, Tone, BARS}`; `tray::{show_menu, icon_image, icon_size_for_dpi, menu_preview}`. Меню трея — собственные окна, не системное.
