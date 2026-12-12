# Заметки разведки: Rust-ядро Voice Bridge для Android (состояние на 2026-12-12, HEAD dbffc59, версия 1.0.3)

Код не менялся. Всё ниже — по коду как есть.

## 1. Карта модулей src/ (8010 строк вместе с tests; src ~5900)

| Файл | Владеет / экспортирует |
|---|---|
| `lib.rs` | `pub mod` всех модулей ниже; один крейт lib `voice_bridge` + bin `voice-bridge` |
| `main.rs` (88) | без аргументов `app::run()`; `--transcribe <wav>`: `asr::wav::read_16k` -> `init_runtime` -> `Engine::load` -> `transcribe` -> `cleanup::clean` |
| `asr/mod.rs` (284) | `pub const SAMPLE_RATE: u32 = 16_000`; `pub struct Error(String)` (+Display), `pub type Result<T>`; `pub struct Engine`; `Engine::load(model_dir: &Path) -> Result<Engine>`; `Engine::transcribe(&mut self, samples_16k: &[f32]) -> Result<String>`; `pub use runtime::init_runtime`; `pub mod wav` |
| `asr/runtime.rs` (130) | `pub fn init_runtime(dll: &Path) -> Result<()>`; `pub(super) fn load_session(path: &Path) -> Result<Session>` |
| `asr/features.rs` (86) | `pub const MELS: usize = 64`; `Extractor::new()`, `Extractor::compute(&self, &[f32]) -> (Vec<f32>, usize)` (mel по строкам [64][frames], число кадров) |
| `asr/chunks.rs` (33) | `pub fn split(&[f32]) -> Vec<&[f32]>` (виден только внутри asr) |
| `asr/wav.rs` (77) | `pub fn read_16k(path: &Path) -> Result<Vec<f32>>`; `pub fn resample_to_16k(samples: &[f32], rate: u32) -> Result<Vec<f32>>` (rubato FftFixedIn, чанк 1024) |
| `cleanup.rs` (365) | `pub fn clean(text: &str) -> String`; `pub fn for_insertion(text: &str) -> String` |
| `lang.rs` (29) | `pub enum Language { Ru (default), En }` (serde snake_case); `pub fn set(Language)`; `pub fn tr<T>(ru: T, en: T) -> T` |
| `config.rs` (87) | `MouseButton`, `Input {Key(u16), Mouse, WheelUp, WheelDown}`, `Hotkey(pub Vec<Input>)`, `MemoryMode {KeepLoaded (default), UnloadIdle}`, `Settings {hotkey, memory_mode, microphone: Option<String>, language}` (serde, `#[serde(default)]`), `Settings::load(&Path) -> Settings` (не падает), `Settings::save(&self,&Path) -> io::Result<()>` (через .json.tmp + rename) |
| `audio/mod.rs` (214) | cpal-запись; `MAX_SECONDS: u64 = 300`; `list_devices()`, `Recorder::{start(Option<&str>), fell_back(), level() -> f32, finish(self) -> Vec<f32>}`; `has_sound(&[f32]) -> bool` |
| `app/mod.rs` (582), `app/worker.rs` (140) | Win32-окно-диспетчер, таймеры, `Job/Report`, нить с `Engine`; наружу `app::run() -> ExitCode` |
| `hook/`, `hotkey/` | хуки клавиатуры/мыши (Win32) и чистая логика жеста `Recognizer` (без Win32). Для Android не нужны |
| `inject/mod.rs`, `inject/focus.rs` | `SendInput`, буфер обмена, UI Automation «есть ли поле ввода». Win32 |
| `overlay/`, `theme/`, `icons/`, `tray/` | собственная отрисовка (пилюля, меню, значки), `theme` тянет Win32 только в `animations_enabled()` |
| `autostart/` | реестр `Run` |

## 2. Конвейер распознавания

Поток: `chunks::split` -> на каждый кусок `features.compute` -> `encode` -> `decode` (жадный) -> `Vocabulary::decode`; куски склеиваются пробелом (пустые пропускаются).

**Файлы модели** (константы): `v4_rnnt_encoder.int8.onnx`, `v4_rnnt_e2e_decoder.int8.onnx`, `v4_rnnt_e2e_joint.int8.onnx`, `v4_rnnt_e2e_vocab.txt`.

**Engine::load**: проверяет, что все 4 файла есть (иначе ошибка с «Запустите setup.ps1»); читает vocab; три сессии через `runtime::load_session` (файл целиком читается в `Vec<u8>` -> `commit_from_memory`); `Extractor::new()`. Нужен предварительный `init_runtime`.

**Словарь**: строки `<токен> <номер>`, номера идут подряд с 0 (проверяется), `▁` заменяется на пробел; blank = индекс токена `<blk>`. Итог `decode(ids)`: конкатенация токенов + `trim()`.

**Энкодер** (`encode`): вход `audio_signal` f32 `[1, 64, frames]` (мел построчно: mel[m*frames+t]) и `length` — тип берётся из объявления входа в самой модели (`int_tensor`: Int32 -> i32, иначе i64), форма `[1]`, значение `frames`. Выход `encoded` f32 `[1, D, T']` (`size=D=shape[1]`, `total=T'=shape[2]`) и `encoded_len` (пробуется i32, иначе i64; `min(total)`). Транспонируется `[D,T'] -> [T',D]` (`encoded[t*size+d] = data[d*total+t]`). D не захардкожен.

**Декодер** (`predict`): входы `x` int `[1,1]` (тип по объявлению, как выше), `h.1` и `c.1` f32 `[1,1,320]`; выходы `dec`, `h`, `c` (все f32, копируются в Vec). `HIDDEN = 320` — LSTM-состояние.

**Joint** (`best_token`): входы `enc` f32 `[1, D, 1]` (кадр энкодера длины D) и `dec` f32 `[1, len(dec), 1]`; выход `joint` f32 (логиты, argmax по всему массиву; пусто -> blank).

**Жадный RNN-T** (`decode`): `predict(blank, zeros, zeros)` -> (predicted, h, c). Для каждого кадра t, до `MAX_TOKENS_PER_FRAME = 10` итераций: `token = argmax(joint(frame, predicted))`; если blank — следующий кадр; иначе `ids.push(token)` и `[predicted,h,c] = predict(token, h, c)` (состояние меняется только после небланкового токена). Это всё: ни beam, ни температуры. Каждый шаг joint/predict — отдельный `session.run` с копированием векторов.

**Мел (features.rs)**: sample rate 16000; окно `WINDOW=320` (20 мс), `HOP=160` (10 мс), `n_fft = 320` (равен окну, без дополнения нулями), `BINS = 161`, `MELS = 64`. Окно Ханна периодическое: `0.5 - 0.5*cos(2πi/320)`. Без pre-emphasis, без центрирования/паддинга: `frames = (len-320)/160 + 1`; меньше 320 отсчётов -> 0 кадров -> пустой текст. Мощность `|X|²` (norm_sqr). Фильтры: треугольные, шкала HTK (`2595*log10(1+f/700)`), 0–8000 Гц, `MELS+2` точек равномерно по мелам, БЕЗ нормировки площади. Лог: `ln(clamp(energy, 1e-9, 1e9))`. Нормализации по признакам/по высказыванию нет (никакого mean/var), вход сырой лог-мел. FFT — `rustfft` (f32, in-place со scratch).

**Нарезка (chunks.rs)**: `MAX = 25*16000 = 400000` отсчётов; пока остаток > MAX, ищется тишайшая точка в первых MAX отсчётах, но только в диапазоне `[MAX/2 ..= len-PAUSE]` с шагом `STEP = 160` (10 мс); окно паузы `PAUSE = 30*STEP = 4800` (0,3 с); энергия = сумма квадратов; из равных берётся самый поздний; точка среза = середина окна. Хвост идёт отдельным куском. Без перекрытия.

**runtime.rs, Windows-специфика**: `LoadLibraryExW` (с `LOAD_WITH_ALTERED_SEARCH_PATH = 0x8`) и `GetProcAddress` объявлены через `#[link(name="kernel32")] extern "system"`; путь в UTF-16 через `std::os::windows::ffi::OsStrExt` (`encode_wide`). Далее `OrtGetApiBase` -> `GetApi(ORT_API_VERSION)` -> `(*api).clone()` -> `ort::set_api(api)`; затем `ort::init().with_telemetry(false).build()` в `OnceLock<Environment>` под `Mutex`. Т.е. весь Windows здесь — две функции kernel32 + `os::windows`. На Android аналог — `dlopen/dlsym` (libc) либо вообще не нужен, если ORT линкуется статически / `libonnxruntime.so` лежит в jniLibs и подтягивается `System.loadLibrary` (Java-часть ORT) — для крейта ort придётся выбрать между `load-dynamic`/`set_api` и static-linkage. Сессия: см. п. 7.

**Чистый Rust без Win32** (после замены init_runtime): `asr/mod.rs` (кроме ort), `features.rs`, `chunks.rs`, `wav.rs` (hound+rubato), `cleanup.rs`, `lang.rs`, `config.rs` (но Settings завязан на Hotkey/VK — для Android лишний), `hotkey/` (Recognizer, не нужен).
**Крейты с Win32**: `windows-sys 0.59` (hook, inject, app, tray, overlay, theme::animations_enabled, autostart, `inject/focus.rs`); `cpal 0.15` (WASAPI на Windows; на Android — Oboe/AAudio, но cpal тянет C++/NDK-сборку, на этой машине без gcc/cmake не собирается). `rustfft`, `rubato`, `hound`, `serde`, `serde_json` — чистый Rust.
**`#[cfg(windows)]`**: НЕТ ни одного в src/ (grep `cfg(` находит только `#[cfg(test)]` в `tray/window.rs:523`). Платформа не абстрагирована: `asr/runtime.rs` прямо использует `std::os::windows`, поэтому `cargo build --target aarch64-linux-android` для lib-крейта целиком не пройдёт — модули нужно либо вынести в отдельный крейт (asr+cleanup+lang), либо обернуть в `cfg`.

## 3. cleanup.rs

Публично только: `clean(text: &str) -> String` и `for_insertion(text: &str) -> String`. Чистый std, без зависимостей и без Win32. Язык: правила только РУССКИЕ (заминки э/м/а/ну, «короче говоря», вставные «это самое/в общем/так сказать/как бы/типа/значит/вот/собственно/блин», повторы 1–3 слов подряд, запятые перед `а/но/что/…`, подчинительные союзы, заглавные после вырезанного). Английский текст проходит почти без изменений (повторы слов и заглавные работают, словари паразитов нет). Через `lang::tr` не проходит — язык интерфейса не влияет. Алгоритм: `tokenize` (lead/word/trail) -> `remove_fillers` -> `collapse_repeats` -> `render`. Исключения: «мм/м» после числа — единицы; REPEATABLE (`очень да нет еле чуть` + числа цифрами/словами) повтор сохраняют.
Тесты `tests/cleanup.rs` (195 строк): 13 функций `#[test]`, около 85 пар «вход -> ожидание» через `check(&[(&str,&str)])`.

## 4. lang.rs

`static ENGLISH: AtomicBool` (по умолчанию false = русский). `set(Language)` пишет флаг; `tr<T>(ru, en)` возвращает нужный вариант (обобщённо, в т.ч. `&str`). Язык берётся из `Settings.language` (`settings.json`, поле `language`: `"ru"|"en"`, умолчание Ru) — `app::run()` при старте вызывает `lang::set(settings.language)` (app/mod.rs:470) и при переключении в меню трея (app/mod.rs:304). Автоопределения по системе нет. Все тексты — парами прямо на месте вызова, внешних строковых ресурсов нет.

## 5. Индикатор на ПК (overlay + theme)

Это «пилюля» (скруглённый прямоугольник, радиус = height/2) с тенью, внизу экрана, фон `SURFACE`, кольцо `SHADOW_RING`; высота `PILL_HEIGHT = 44` (при 96 DPI), поля `SPACE_4 = 16`, зазор значок-текст `SPACE_ICON_GAP = 10`, значок 20 px (`ICON_SIZE_ROW`), текст 13 px (callout). Появление/исчезание 320 мс (`DURATION_APPEAR`, ease_out), если в системе включены анимации. Ширина — по содержимому, не больше рабочей области минус поля (минимум 220 только для захвата клавиш).

Состояния `OverlayState`:
- `Hidden` — ничего.
- `Recording{level}` — значок микрофона (`Icon::Mic`, ACCENT) + 8 столбиков громкости (`BARS = 8`, ширина 3, зазор 3, высота 3..24 px; высота = 3 + level·21; история последних 8 значений, новое справа; прозрачность столбика `0.35 + 0.65·(i+1)/8` от ACCENT — старые бледнее). Текста нет.
- `Processing` — вращающийся `LoaderCircle` (INK_2, оборот 750 мс `DURATION_SPIN`, ease_in_out) + «Распознаю…» / «Recognizing…» (INK_2).
- `Loading` — то же + «Загружаю модель…» / «Loading model…».
- `Capture` — клавиатура + плашки клавиш (только ПК), «Зажмите клавиши и отпустите» / «Hold keys, then release».
- `Message(text)` — по `tone_of(text)`: `Error` (значок `CircleAlert` DANGER, текст DANGER) или `Notice` (`Check` SUCCESS, текст INK). Notice, если текст начинается с: «Горячая клавиша:», «Скопировано», «скопировано», «Выбранный микрофон отключён», «Hotkey:», «Copied», «The selected microphone is disconnected»; всё остальное — Error.

Токены цветов (src/theme/mod.rs, только тёмная тема, hex):
BG #0f0f10; SURFACE #1c1c1e; SURFACE_2 #2c2c2e; SURFACE_3 #3a3a3c; LINE #38383a; CONTROL_BORDER #8a8a8e; TRACK_OFF #48484c; KNOB #ffffff; INK #f5f5f7; INK_2 #a1a1a6; INK_3 #8a8a8e; ACCENT #ff7a1a; ACCENT_HOVER #ff8c3a; ACCENT_FILL #c4500a; ACCENT_FILL_HOVER #a8420a; ON_ACCENT #ffffff; ACCENT_TEXT #ff9a4d; ACCENT_SOFT #3a2414; FOCUS_RING rgba(255,122,26, a=140/255≈0.55); DANGER #ff6b61; SUCCESS #3dd16a; WARNING #ffcc33; SHADOW_COLOR rgba(0,0,0,128); SHADOW_RING rgba(255,255,255,15).
Отступы: SPACE_1/2/3/4/6/8 = 4/8/12/16/24/32; радиусы SM/MD/LG/XL = 6/10/14/20. Анимации, мс: hover 140, check 150, track 200, switch 220, appear 320, flip 380, spin 750. Кривые cubic-bezier: EASE_OUT (0.5,1,0.89,1), EASE_IN_OUT (0.65,0,0.35,1), EASE_SWITCH (0.3,0.7,0.4,1). Иконки Lucide, линия 1.75 на сетке 24 (`icons/mod.rs` — собственная векторная отрисовка: `Mic`, `LoaderCircle`, `CircleAlert`, `Check`, `Keyboard` и т.д.). Шрифты: Segoe UI Variable Text (fallback Segoe UI), моно Cascadia Code (fallback Consolas); размеры 13 (callout) и 12 (caption). Источник токенов: `styles/black-oranje/tokens/tokens.json` (стиль Apricot · Black Oranje). `tests/theme.rs` проверяет, что hex встречается только в src/theme.

## 6. audio/mod.rs

- `MAX_SECONDS = 300` (5 мин; app ставит таймер `TIMER_LIMIT` = MAX_SECONDS·1000 мс и обрезает буфер на `rate*300`).
- `MIN_RECORDING = 300 мс` — в `app/mod.rs:51` (не в audio): короче — выбрасывается.
- `SILENCE_RMS = 0.002` (~-54 дБ). `has_sound(&[f32] 16 кГц)`: окна по `16000/20 = 800` отсчётов (50 мс), true, если хоть у одного rms >= 0.002 (последний неполный тоже считается). Условие приёма записи в app: `elapsed >= 300 мс && has_sound(samples)`.
- `rms(s) = sqrt(mean(s²))`, пусто -> 0.
- Громкость для индикатора: `level() = clamp((20·log10(max(rms,1e-6)) + 55) / 45, 0, 1)` — т.е. -55 дБ -> 0, -10 дБ -> 1; rms берётся по последнему буферу колбэка cpal; читается по таймеру главной нити.
- Захват: устройство по умолчанию (`default_input_config`), форматы F32/I16/U16/I32, многоканальный -> среднее по каналам до моно, затем `resample_to_16k` (rubato) при `finish()`. Выбранный микрофон по имени, если исчез — fallback на системный (`fell_back`).
- Ошибки: «Доступ к микрофону запрещён в параметрах Windows»/«Microphone access is denied in Windows settings»; «Микрофон не найден»; «Микрофон не открывается: …»; «Формат микрофона не поддерживается: …».

## 7. app/worker.rs

- `MemoryMode::{KeepLoaded (умолчание), UnloadIdle}`. При `UnloadIdle` и загруженной модели нить ждёт задание `recv_timeout(IDLE_UNLOAD = 600 с)`; по таймауту `engine = None` (drop освобождает память), `ready=false`. Без выгрузки — `recv()` без таймера.
- Задания: `Job::Load` (грузится пока человек говорит; `init_runtime` + `Engine::load`; отчёт `Report::Loaded`), `Job::Transcribe{samples, hotkey}`, `Job::SetMemoryMode`. Отчёты: `Loaded`, `LoadFailed(String)`, `Done(Option<String>)`. Записи по очереди, тексты вставляются по порядку.
- Опции сессий ORT (runtime.rs `load_session`), одинаково для всех трёх: `ep::CPU::default().with_arena_allocator(false)`; `.with_memory_pattern(false)`; `.with_config_entry("session.intra_op.allow_spinning", "0")`; `commit_from_memory(&bytes)`. Число потоков НЕ задано (умолчание ORT: intra-op = число физ. ядер; inter-op по умолчанию), уровень оптимизации не задан (по умолчанию), `with_telemetry(false)` на Environment. Комментарий: без арены и memory pattern память возвращается системе при выгрузке; allow_spinning=0, чтобы потоки не крутились вхолостую.
- `deliver`: `engine.transcribe` -> `cleanup::for_insertion(&cleanup::clean(&text))`; пусто -> ничего; иначе ждёт отпускания клавиш (`RELEASE_TIMEOUT` 30 с), `inject::has_text_target()` (UIA), `type_text`; при любой неудаче — буфер обмена и сообщение «Скопировано, Ctrl+V» / «Copied, Ctrl+V», либо «Не удалось ни напечатать, ни скопировать текст» / «Could not type or copy the text».

## 8. Правки после прошлой сборки (по коду сейчас)

Коммит dbffc59 «английский интерфейс, буфер обмена без поля ввода, плашки по тексту» (в 1.0.3).
- **`cleanup::for_insertion(text) -> String`**: пусто -> пусто, иначе `format!("{text} ")` — один пробел в конце, чтобы следующая диктовка не прилипла к точке. `clean` пробела не добавляет (`render` обрезает `trail` последнего слова). Вызывается только в `worker::deliver`; `--transcribe` использует чистый `clean`. Тест: `next_dictation_does_not_stick_to_the_previous_one`.
- **`lang.rs`**: см. п. 4. `tr` вызывается и в asr/audio/overlay/tray/app; `tone_of` умеет оба языка (сообщение могло быть составлено до переключения). В `config` добавлено поле `language`; `tests/language.rs` (92 строки).
- **`inject/focus.rs`**: `has_text_target()` — COM-вызов UI Automation (`CoCreateInstance` CUIAutomation, `GetFocusedElement`, тип `CurrentControlType`, `ValuePattern.IsReadOnly`) на отдельной нити с `CoInitializeEx`; чистая функция `accepts_text(shell, control, read_only) -> bool`: Edit (50004) принимает, если не read-only; если впереди рабочий стол/панель задач (`Progman`, `WorkerW`, `Shell_TrayWnd`, `Shell_SecondaryTrayWnd` или пустое окно) — нет; Document (50030) — если не read-only; остальные типы — нет только из списка `NOT_FOR_TEXT` (кнопки, ссылки, списки, меню и т.п.); не удалось определить (None) — печатаем (true). Нет поля -> `InjectError::NoTarget` -> текст в буфер. Тест `tests/focus.rs`. Это Win32 целиком; на Android функцию заменит AccessibilityService (`isEditable`/`ACTION_SET_TEXT`).
- **Ширина плашек по тексту** (`overlay/render.rs::pill_size`): ширина = `icon + gap + измеренный текст + 2·pad`, а не фиксированная; минимум `PILL_MIN_WIDTH = 220` держит только `Capture`; верх — `max_width` = ширина рабочей области − 2·margin (margin = 24 px). Запись — фиксированная ширина по столбикам. Изображения контрольных кадров: `docs/assets/pill-*.png`, `tests/screens.rs` (в git не коммитятся).

## 9. Модель и среда выполнения

`dist\model` (совпадает с `setup.ps1`, размеры в байтах):
- `v4_rnnt_encoder.int8.onnx` 246 558 713 (~235 МБ)
- `v4_rnnt_e2e_decoder.int8.onnx` 2 156 586
- `v4_rnnt_e2e_joint.int8.onnx` 695 687
- `v4_rnnt_e2e_vocab.txt` 9 982
Итого ~249,4 МБ (для APK: >150 МБ — упирается в лимит base APK Google Play 200 МБ/AAB, сжатие int8 почти не поможет; для сайдлоада/asset pack ок). Источник: Hugging Face `istupakov/gigaam-v4-onnx`, коммит `70b2e510c7d756ef5c4d6b98a74a9a8c53775ccf`.
`setup.ps1`: `$ortVersion = '1.32.0'`, `onnxruntime-win-x64-1.32.0.zip` (96 945 131) -> `lib/onnxruntime.dll` (20 602 168; файл в dist такого размера, 13 ноя). Maven `com.microsoft.onnxruntime:onnxruntime-android` latest = 1.32.0 (lastUpdated 2026-11-13) — версия совпадает с ПК.
`Cargo.toml`: `ort = { version = "=2.0.0-rc.15", default-features = false, features = ["alternative-backend", "api-24"] }`; `rustfft 6`, `rubato 0.16`, `hound 3.5`, `cpal 0.15`, `serde 1`+derive, `serde_json 1`, `windows-sys 0.59` (много фич). Профиль release: lto, codegen-units=1, strip. edition 2024. `ort` без `load-dynamic` — dll грузится вручную и отдаётся в `ort::set_api` (ADR 0003); набор функций AGENTS.md велит не менять. Для Android с `alternative-backend` понадобится свой путь получения `OrtApi` (dlopen `libonnxruntime.so` из AAR/jniLibs + `OrtGetApiBase`), аналогично runtime.rs.

## 10. Окружение для Android (проверено)

- SDK: `C:\Users\Danil\AppData\Local\Android\Sdk` существует. Есть: `build-tools` 34.0.0, 35.0.0, 36.0.0; `platforms` android-34, android-36, android-36.1; `platform-tools` (adb.exe, fastboot.exe — есть); `emulator\emulator.exe` — есть; `sources`, `licenses`. НЕТ: `cmdline-tools` (нет sdkmanager.bat), `ndk`, `system-images`. AVD: `%USERPROFILE%\.android\avd` не существует -> эмулятор без образов и AVD бесполезен; ставить system-image без cmdline-tools можно только скачав cmdline-tools вручную (zip с dl.google.com) или через Android Studio.
- Android Studio: `C:\Program Files\Android\Android Studio` не существует (папка `C:\Program Files\Android` пуста); в `%LOCALAPPDATA%\Android` только `Sdk`. Встроенного jbr нет. Не искал в нестандартных местах.
- Java: `JAVA_HOME` не задан; `java -version` = Java(TM) SE Runtime 17.0.12 LTS (Oracle, HotSpot 64-Bit) — в PATH. Подходит для AGP 8.x.
- `ANDROID_HOME` и `ANDROID_SDK_ROOT` не заданы.
- Gradle: глобального `gradle` нет (`where gradle` пусто); есть `~/.gradle` (wrapper/dists: `gradle-8.12-bin`, `gradle-8.13-bin`; каталоги android, caches, daemon, jdks (пусто), kotlin-profile, native, workers) — значит дистрибутивы Gradle 8.12/8.13 уже скачивались, кэш зависимостей возможен (не проверял глубоко).
- rustup: тулчейны `stable-x86_64-pc-windows-gnu` (активный) и `stable-x86_64-pc-windows-msvc`; установлена только цель `x86_64-pc-windows-gnu`. Android-цели в списке доступны для добавления (`aarch64-linux-android`, `armv7-linux-androideabi`, `i686-linux-android`, `x86_64-linux-android`) — НЕ добавлял. Для линковки нужен NDK (clang из `ndk\...\toolchains\llvm`), которого нет.
- Сеть: `dl.google.com/android/repository/repository2-1.xml` -> `HTTP/1.1 200 Connection Established` (HEAD через прокси/туннель вернул 200; это ответ CONNECT, не самого сервера — сеть, судя по всему, есть, но через прокси); `repo1.maven.org .../onnxruntime-android/maven-metadata.xml` -> тот же 200, при этом GET вернул metadata (latest/release = 1.32.0, lastUpdated 20261113101826), т.е. Maven Central доступен; `services.gradle.org/distributions/` -> 200 (CONNECT).
- `gh`: не установлен (`which gh` пусто), поэтому авторизации нет (`gh_auth=no`). `git` есть (`/ucrt64/bin/git`), `cargo` есть. `git remote -v`: `origin https://github.com/ddyakovlev1/voice-bridge.git` (fetch/push). В git status: переименованный `.autopilot/state.js`, изменённые `.autopilot/README.md`, `dashboard.html`, неотслеживаемая эта папка.

## 11. Оценка

- Переносимо как есть (после выноса в отдельный крейт без Win32): `cleanup.rs` (чистый std, 365 строк), `asr/features.rs`, `chunks.rs`, вокабулярный парсер, логика `Engine::decode/encode/predict` (зависит только от ort), `wav.rs::resample_to_16k` (rubato), `lang.rs` (тривиально). Всё это не использует Win32.
- Мешает: `asr/runtime.rs` (kernel32 `LoadLibraryExW`/`GetProcAddress`, `std::os::windows`) — нужно заменить на dlopen или статическую линковку; `cpal`/`audio` (на Android запись всё равно надо делать через `AudioRecord` на Kotlin, тогда `audio/mod.rs` отдаёт только `has_sound/level` — их 15 строк); `#[cfg]` нигде не расставлены, lib целиком не соберётся под Android; `app/hook/inject/overlay/tray/theme(partly)/autostart/config(Hotkey)` — только Windows.
- Тулчейн: активен `windows-gnu` без gcc/windres/cmake/`as`; для Android нужны NDK (нет), `cargo-ndk` или линкер clang, крейт `ort` с `alternative-backend` (свой OrtApi) и нативная `libonnxruntime.so` под arm64-v8a (AAR 1.32.0 уже есть на Maven Central). Сборка C-зависимостей на этой машине невозможна (AGENTS.md) — `rustfft/rubato/hound/serde` чистые, проблем нет; `cpal` для Android исключить.
- Объём при переписывании на Kotlin: features ~90 строк (FFT придётся писать самим или брать библиотеку; на 320 точек можно простой радикс-2 не получится — 320 = 2^6·5, нужен смешанный радикс либо DFT 161 бин × 320 = 51 тыс. умножений на кадр, ~5 000 кадров на 50 с — допустимо, но медленно в Kotlin), chunks ~35, decode+vocab ~120 (на ORT Java API: OnnxTensor/ OrtSession.run, аналогично), cleanup ~300 строк (портируется построчно, но 85 тестовых пар переносить обязательно) — итого ~550–650 строк Kotlin. Альтернатива JNI: оставить Rust (~700 строк ядра, 1 крейт `cdylib`, JNI-обёртка ~80 строк), риск — сборка NDK/ort на этой машине и размер/линковка ORT.
- Отдельно: модель ~249 МБ в APK — не помещается в AAB base (200 МБ), нужен install-time asset pack или распаковка при первом запуске; int8-энкодер ORT на ARM работает на CPU (XNNPACK не нужен). Тех. долг: каждый шаг joint/predict — отдельный `session.run` с копиями; на телефоне это узкое место — при переносе стоит батчить/переиспользовать буферы.
