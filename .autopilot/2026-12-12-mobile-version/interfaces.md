# Границы и правила проекта — Android-версия

Читается каждым исполнителем первым. Спецификация — `spec.md`, разведка кода ПК — `notes.md`, эталон — `reference.md`.

## Правила проекта (Договорились — не пересматривать)

- «всё локально на компьютере, бесплатно» — G04; облако и платные сервисы не берём
- «1-2 ГБ видеопамяти для меня это слишком много» — G07; видеокарта не используется
- Замена модели распознавания на Parakeet — только с согласия пользователя (ADR 0001)
- Публикация релизов на GitHub разрешена пользователем: «выпускай новый релиз», «Да: тег и GitHub Release»

Плюс из `AGENTS.md`: программа для ПК (`src/`, `Cargo.toml`, `build.ps1`, `setup.ps1`, `tests/`) в этой сборке **не меняется**; её проверка `cargo fmt --check && cargo clippy --all-targets -- -D warnings && cargo test` должна оставаться зелёной. Тексты для пользователя — на двух языках, имена в коде по-английски. Цвета в hex — только в `Theme.kt`. Настоящий `settings.json` и ключ `Run` не трогать.

## Границы, решённые в спецификации

Проект `android/` (Gradle, Kotlin, View без Compose). Пакет `io.github.ddyakovlev1.voicebridge`, далее `…`. `applicationId` тот же. minSdk 26, targetSdk 35, compileSdk 36 (стоит в SDK). Модуль один: `:app`. Чистая логика — в пакетах без `android.*` импортов, чтобы шла в JVM-тестах (`app/src/test`).

### `….asr` — распознавание (без `android.*`)
- `object MelFeatures { const val SAMPLE_RATE = 16000; const val N_MELS = 64; fun compute(samples: FloatArray): Array<FloatArray> }` — результат `[N_MELS][frames]`, параметры как в `src/asr/features.rs`.
- `object Chunks { fun split(samples: FloatArray): List<FloatArray> }` — как `src/asr/chunks.rs`.
- `interface ModelSource { fun encoder(): ByteBuffer; fun decoder(): ByteBuffer; fun joint(): ByteBuffer; fun vocab(): List<String> }` — прямые (direct) буферы.
- `class FileModelSource(dir: File) : ModelSource` — для JVM-тестов (`dist/model`).
- `class Engine private constructor(...) : AutoCloseable { companion object { fun load(source: ModelSource): Engine }; fun transcribe(samples: FloatArray): String }` — сырой текст модели; внутри `Chunks` → `MelFeatures` → энкодер → жадный RNN-T. Опции сессии как на ПК. Владеет `OrtSession`; кроме `asr` никто не знает про ONNX Runtime.

### `….text` — очистка (без `android.*`)
- `object Cleanup { fun clean(raw: String): String; fun forInsertion(text: String): String }` — повтор `src/cleanup.rs`.

### `….lang` (без `android.*`)
- `enum class Language { RU, EN }`; `object Lang { @Volatile var current: Language = Language.RU; fun tr(ru: String, en: String): String }`.

### `….audio` — запись
- `object AudioRules { const val MIN_RECORDING_MS; const val MAX_SECONDS; fun hasSound(samples: FloatArray): Boolean; fun level(chunk: FloatArray): Float }` — без `android.*`, числа как в `src/audio/mod.rs`.
- `class Recorder` (Android, `AudioRecord` 16 кГц моно, `VOICE_RECOGNITION`): `fun start(): StartResult` (`Ok`, `NoPermission`, `Busy`), `fun level(): Float` (0..1), `fun finish(): FloatArray`, `fun cancel()`.

### `….dictation` — логика кнопки (без `android.*`, время в мс параметром)
- `class GestureController(touchSlopPx: Float, buttonDiameterPx: Float)`: `fun down(x, y, t): List<Gesture>`, `move(x, y, t)`, `up(x, y, t)`, `tick(t)`. `sealed interface Gesture { DragBy(dx, dy); HoldStart; HoldEnd; HoldCancel; Tap }`. Константы: `HOLD_DELAY_MS = 300`, отмена дальше `1.5 * buttonDiameterPx` от центра кнопки.
- `class DictationMachine(mode: InsertMode, confirmTimeoutMs: Long = 10_000)`. `enum class InsertMode { CONFIRM, DIRECT }`.
  - Входы: `fieldFocused(fieldId: Long?)` (null — поля нет), `gesture(g: Gesture, t)`, `modelLoading()`, `recognized(jobId, text, t)`, `failed(jobId, message, t)`, `recordingLimit(t)`, `tick(t)`, `setMode(mode)`.
  - Выход каждого входа — `List<Command>`: `Show`, `Hide`, `StartRecording`, `StopAndRecognize(jobId, fieldId)`, `CancelRecording`, `Insert(fieldId, text)`, `Render(ButtonState)`.
  - `sealed interface ButtonState { Idle; Recording(level); Loading; Processing; Confirm(text, deadlineMs); Message(text, isError, untilMs) }` — `level` в `Recording` подставляет слой отрисовки, не машина.
  - Правила: ждущая галочка сбрасывается по сроку, при `fieldFocused` с другим/без поля и при новой записи; результат, пришедший для другого поля, в режиме CONFIRM сбрасывается, в DIRECT уходит `Insert(fieldId=null, …)` (буфер обмена).
- `Cleanup.clean` + `Cleanup.forInsertion` применяет вызывающий (служба) до передачи текста в `recognized`.

### `….service` — служба (Android)
- `class DictationService : AccessibilityService` — единственный, кто знает про `AccessibilityNodeInfo`, окно кнопки и буфер обмена. Следит за фокусом (`TYPE_VIEW_FOCUSED`, `TYPE_WINDOWS_CHANGED`, `TYPE_WINDOW_STATE_CHANGED`), даёт полю `fieldId` (хэш `windowId` + `sourceNodeId`/идентичность узла), исполняет `Command`.
- `object TextInserter { fun insert(node: AccessibilityNodeInfo, text: String): InsertResult }` (`Inserted`, `Pasted`, `Copied`) — `ACTION_SET_TEXT` с учётом выделения и подсказки → `ACTION_PASTE` → буфер обмена.
- `class RecognitionWorker` — своя нить, очередь `Job(jobId, samples)`, владеет `Engine`; загрузка по `preload()` при начале записи, выгрузка через 10 мин простоя, если включено. Ответы — в главную нить.
- `class ApkModelSource(context) : ModelSource` — несжатые assets `model/…` через `openFd` + `FileChannel.map`; запасной путь — копия в `noBackupFilesDir`.

### `….ui` — отрисовка и экран
- `object Theme` — цвета-токены ПК (`notes.md` §5), единственное место hex.
- `class FloatingButtonView : View` — рисует `ButtonState`: микрофон; столбики громкости (8, как на ПК); вращающийся круг; галочка; значок ошибки; подпись рядом с кнопкой для Loading/Processing/Message.
- `object ButtonPosition { fun load(prefs, screenW, screenH): Point; fun save(prefs, p) }` — с поправкой в пределы экрана.
- `class SettingsActivity` — единственная активность-лаунчер: шаги разрешений, режим вставки, язык, выгрузка модели, поле пробной диктовки.
- `object Settings` — `SharedPreferences`: `insertMode` (CONFIRM), `language` (RU), `unloadIdle` (true), `buttonX/buttonY`.

### Отладка (только `src/debug`)
- `DebugDictateReceiver` — `adb shell am broadcast -a io.github.ddyakovlev1.voicebridge.debug.DICTATE --es wav <путь>`: подаёт wav вместо записи, как будто кнопку подержали и отпустили.
- `TestFieldActivity` — экран с одним `EditText` для инструментальных тестов.

## Тестовые швы

- JVM (`gradlew test`): `CleanupTest` (пары из `tests/cleanup.rs` ПК), `MelFeaturesTest`, `EngineTest` (настольный `com.microsoft.onnxruntime:onnxruntime` той же версии в `testImplementation`, модель из `dist/model`, образец `tests/fixtures/privet-16k-mono.wav` → тот же текст, что `dist\voice-bridge.exe --transcribe`), `GestureControllerTest`, `DictationMachineTest`, `ButtonPositionTest`.
- Эмулятор (`gradlew connectedDebugAndroidTest`): служба включена через `adb`, `TestFieldActivity`, `DebugDictateReceiver` → текст в поле.

## Команды

- Сборка APK: `powershell -ExecutionPolicy Bypass -File build-android.ps1` → `dist\voice-bridge.apk`.
- Проверка Android: `cd android; .\gradlew.bat test`.
- Проверка ПК (не должна покраснеть): `cargo fmt --check && cargo clippy --all-targets -- -D warnings && cargo test`.

## Что построили таски

(дописывается по мере сдачи тасков)

### 01 — Android-проект и распознавание (сдан)
- `asr`: `MelFeatures` (SAMPLE_RATE, N_MELS, `compute` → `[64][frames]`), `Chunks.split`, `ModelSource` (direct ByteBuffer; `vocab()` — сырые строки «token id»), `ModelFiles` (имена файлов), `FileModelSource(dir)`, `AsrException(message, cause?)`, `Engine.load(source)` / `transcribe(FloatArray): String` / `close()`.
- `asr.ApkModelSource(context)` — лежит в `asr`, не в `service` (так и оставляем).
- `text.Cleanup.clean / forInsertion`; `lang.Language`, `Lang.current`, `Lang.tr`.
- `audio.AudioRules`: `MIN_RECORDING_MS = 300L`, `MAX_SECONDS = 300`, `hasSound`, `level`.
- `ui.Theme`: ARGB Int токены, `SPACE_*`, `RADIUS_*`, `DURATION_*` (Long), `EASE_*`, `BARS`, `BAR_*`, `ICON_SIZE`, `TEXT_SIZE_*`.
- В манифесте временная `StubActivity` (корневой пакет) — таск 03 заменяет её на `ui.SettingsActivity` и удаляет `StubActivity.kt`; службы в манифесте ещё нет.
- INTERNET и ACCESS_NETWORK_STATE от onnxruntime-android сняты `tools:node="remove"` — не возвращать.
- JVM-тесты идут на копии JDK в `app/build/test-jdk` с системным VC runtime (Oracle JDK 17 падает с ORT 1.32) — Windows-only.
- AGP 8.9.2, Gradle 8.13, Kotlin 2.1.20; `local.properties` пишет `settings.gradle.kts`. `versionName 1.1.0`, `versionCode 1`. Тесты гоняются в debug и release (96 = 48×2).

### 02 — Логика кнопки (сдан) — заменяет описание `….dictation`, `ButtonPosition`, `Settings` выше
- `GestureController(touchSlopPx, buttonDiameterPx)`: `down(x, y, t, centerX = x, centerY = y)`, `move`, `up`, `tick`, `cancel(t)`, `deadline(): Long?`; `HOLD_DELAY_MS = 300`, `CANCEL_DISTANCE_FACTOR = 1.5`. Возвращают `List<Gesture>`; координаты экранные (rawX/rawY). Службе нужно планировать `tick` по `deadline()`.
- `DictationMachine(mode, confirmTimeoutMs = 10_000)`: `fieldFocused(Long?)`, `gesture(g, t)`, `modelLoading()`, `modelLoaded()`, `recognized(jobId, text, t)`, `discarded(jobId)` (тишина/короткая запись), `failed(jobId, msg, t)`, `recordingFailed(msg, t)` (нет микрофона), `showMessage(text, isError, t)` (например «Скопировано»), `recordingLimit(t)`, `tick(t)`, `setMode(mode)`, `deadline(): Long?`; `MESSAGE_MS = 3000`. Возвращают `List<Command>`. **Служба обязана вызывать `modelLoaded`, `discarded`, `failed`, `recordingFailed`, иначе кнопка зависнет в Loading/Processing.**
- `Command.StopAndRecognize(jobId: Long, fieldId: Long)`, `Insert(fieldId: Long?, text)` (null — буфер обмена); `ButtonState.Recording(level: Float = 0f)`; `Render` только при смене картинки. Вставка по галочке — только в то же поле; `Message` приоритетнее Loading/Processing.
- `KeyValueStore` (contains/getString/getBoolean/getInt/put*), `PreferencesStore(prefs)` — адаптер над SharedPreferences, `FILE_NAME = "voice_bridge"`; `class Settings(store)`: `insertMode`, `language`, `unloadIdle` (CONFIRM, RU, true).
- `ui.ButtonPoint(x, y)`; `ButtonPosition.load(store, screenW, screenH, buttonSize)`, `save(store, p)`, `clamp(...)`; ключи `buttonX/buttonY`.
- Тестовый `MemoryStore` в `app/src/test/.../MemoryStore.kt`.

### 03 — Служба, кнопка, экран (сдан)
- `audio.Recorder(context)`: `start(): StartResult{Ok, NoPermission, Busy}`, `level()`, `finish()`, `cancel()`.
- `service.TextInserter.insert(context, node, text): InsertResult{Inserted, Pasted, Copied, Failed}`, `TextInserter.copy(context, text)`; `TextComposer.compose(current, selStart, selEnd, insert): Composed(text, cursor)`.
- `service.Recognizer` (интерфейс над Engine), `RecognitionListener{onLoading, onLoaded(error?), onRecognized, onFailed}`, `RecognitionWorker(context, listener, unloadIdle)`: `start/preload/submit/refreshUnloadSetting/shutdown`, `isLoaded`, `unloadCount`.
- `service.DictationService.instance`, `buttonState`, `dictateSamples(FloatArray)`, `buttonCenter()`; окно кнопки с `FLAG_LAYOUT_IN_SCREEN`.
- `ui.FloatingButtonView`, `ui.LabelView`, `ui.SettingsActivity` (лаунчер). Отладка: `DebugDictateReceiver` (`--es wav путь`), `TestFieldActivity` (extra `password`).
- `-PwithX86` — необязательное свойство Gradle: release с x86_64 для эмулятора; выпуск по умолчанию — только arm64.
- Эмулятор: cmdline-tools, образ `android-34 google_apis x86_64`, AVD `vb_test`. Инструментальные тесты — 14 (`connectedDebugAndroidTest`).
