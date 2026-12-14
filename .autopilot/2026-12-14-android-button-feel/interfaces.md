# Границы и правила проекта

## Правила проекта

- `AGENTS.md`, «Подводные камни», Android-пункты — обязательны: тексты через `Lang.tr`, hex-цвета только в `ui/Theme.kt` (`ThemeTest`), `android/` не трогает код ПК, INTERNET не возвращать, `noCompress` модели не менять, служба обязана отвечать `DictationMachine` (`modelLoaded`, `discarded`, `failed`, `recordingFailed`), команды машины — через очередь `exec`.
- Комментарии в коде — по-русски, имена — по-английски.
- Договорились (из `PROGRESS.md`, дословно):
  - «Пока держишь — записывается, отпускаешь — сразу вставляет»; повёл пальцем — перетаскивание; увёл далеко во время записи — отмена
  - После распознавания — галочка, вставка по нажатию, сброс через 10 с или при уходе из поля; прямой режим — в настройках; по умолчанию «режим с галочкой»
  - Кнопка — «квадратной со сглаженными углами, как у Whisper» (не круг)
  - Вибрация при нажатии — переключатель в настройках, по умолчанию выключена; системный тактильный отклик при нажатии убран
  - Мобильная версия — «только Андроид»; модель в APK, без INTERNET
  - Android: теги `android-vX.Y.Z`; релиз на GitHub разрешён, `--latest=false`
- Чистые классы (без `android.*`) проверяются JVM-тестами в `android/app/src/test`; поведение службы — на эмуляторе `vb_test` (`connectedDebugAndroidTest`). Эмулятор не поднялся — стоп и сообщение, не пропуск.
- Код как есть — `notes.md` этой сборки.

## Границы, решённые в спецификации

### `service/TextInserter.kt` — `FieldText` (чистый)
- `FieldText.current(text: CharSequence?, isShowingHint: Boolean, selStart: Int, selEnd: Int, probe: Probe?): String`
  - `enum class Probe { Accepted, Refused }` — итог пробы курсора; `null` — пробы не было.
  - `FieldText.needsProbe(text, isShowingHint, selStart, selEnd): Boolean` — текст не пуст, подсказка не показана, `selStart <= 0 && selEnd <= 0`.
  - `Refused` → `""`; `Accepted` или курсор дальше начала → текст как есть.
- `TextInserter.insert(context, node, text)` — снаружи не меняется; внутри проба и возврат курсора.
- Стенд: `debug/…/debug/HintAsTextEditText` (подсказка как текст) и `TestFieldActivity` с extra `EXTRA_HINT_AS_TEXT = "hintAsText"`.

### `dictation/GestureController.kt` (чистый)
- `down(x, y, t, centerX = x, centerY = y, instant: Boolean = false): List<Gesture>` — при `instant` отдаёт `[HoldStart]`.
- `companion`: `HOLD_DELAY_MS = 300L`, `DRAG_WINDOW_MS = 250L`, `CANCEL_DISTANCE_FACTOR = 1.5f`.
- Ранний сдвиг в мгновенном режиме: `[HoldCancel, DragBy(dx, dy)]`. Новых видов `Gesture` нет.

### `dictation/Haptics.kt` (новый, чистый)
- `enum class HapticKind { Press, Release }`
- `sealed interface HapticSpec { data class Primitive(val id: Int, val scale: Float); data class Predefined(val id: Int); data class OneShot(val ms: Long, val amplitude: Int) }` — `id` — значения констант `VibrationEffect` (копии числами, чтобы класс оставался без `android.*`; совпадение с SDK проверить тестом на эмуляторе или комментарием с источником).
- `object HapticPlan { fun choose(kind: HapticKind, sdk: Int, primitivesSupported: Boolean, amplitudeControl: Boolean): HapticSpec }`
- Служба: `private fun haptic(kind: HapticKind)` — читает `settings.vibrateOnPress`, переводит спецификацию в `VibrationEffect`.

### `ui/Ripples.kt` (новый, чистый)
- `class Ripples(periodMs: Long, lifeMs: Long, maxGrow: Float)`; `fun start(t: Long)`, `fun stop()`, `fun level(value: Float, t: Long)`, `fun rings(t: Long): List<Ring>`, `val active: Boolean`.
- `data class Ring(val scale: Float, val alpha: Float)` — `scale` от 1,0 до `1 + maxGrow` (0,2).

### `ui/FloatingButtonView.kt`
- `companion fun sizePx(context)` — размер **кнопки**; новое `fun haloPx(context): Int` и `fun windowPx(context) = sizePx + 2 * haloPx`.
- `fun press(down: Boolean)` — проседание/пружина; волны и дыхание — от `state` и `pushLevel`.

### `ui/ButtonPosition.kt` (чистый)
- `data class SafeArea(val left: Int, val top: Int, val right: Int, val bottom: Int)`, `SafeArea.NONE`.
- `clamp(p, w, h, size, safe: SafeArea = SafeArea.NONE)`, `load(store, w, h, size, safe = SafeArea.NONE)`. Координаты — левый верхний угол **кнопки**.

### `audio/Recorder.kt`
- `fun finish(): Recording`, `data class Recording(val samples: FloatArray, val failed: Boolean)`; служба при `failed` идёт путём `micLost()` и не распознаёт.

## Что построили законченные таски

**T01:**
- `enum class Probe { Accepted, Refused }`; `FieldText.needsProbe(text, isShowingHint, selStart, selEnd)`; `FieldText.current(text, isShowingHint, selStart, selEnd, probe: Probe?)` — правило «текст == hintText» убрано.
- `class Recording(samples: FloatArray, failed: Boolean)`; `Recorder.finish(): Recording`; `internal bufferCapacity()`, `requestStopForTest()`.
- `DictationService.dictateSamples(samples, start, micFailed: Boolean = false)`; повтор `recheckFocus` через 200 мс до 10 раз (`focusAttempts`).
- `TestFieldActivity`: `EXTRA_HINT_AS_TEXT="hintAsText"`, `EXTRA_TEXT="text"`, `EXTRA_CURSOR="cursor"`; стенд `debug/HintAsTextEditText`.
- Тесты: JVM 224, инструментальных 37.

**T02:**
- `GestureController.down(x,y,t,centerX,centerY,instant=false)`, `DRAG_WINDOW_MS=250`.
- `dictation/Haptics.kt`: `HapticKind{Press,Release}`, `HapticSpec{Primitive,Predefined,OneShot}`, `HapticPlan.choose(kind,sdk,primitivesSupported,amplitudeControl)`.
- `ui/Ripples.kt`: `Ripples(periodMs,lifeMs,maxGrow)` — `start/stop/level/rings/active/smoothedLevel()`; `Ring(scale,alpha)`.
- `FloatingButtonView.press(down)`, `pressedDown`, `haloPx(ctx)`, `windowPx(ctx)`; `SafeArea(left,top,right,bottom)`, `SafeArea.NONE`, `ButtonPosition.clamp/load(..., safe)`.
- Theme: `RIPPLE_*`, `PRESS_SCALE`, `DURATION_PRESS/RELEASE`, `BREATH_*`.
- Служба: запись стартует после кадра проседания (`Choreographer`); тик «отпускание» — перед `worker.submit`. Тестовые входы `touchForTest`, `forceStartForTest`, `hooksForTest`, `buttonPressedForTest`.
- Версия 1.0.2 (versionCode 3). Тесты: JVM 280, инструментальных 45.

## Команды (Android, PowerShell из корня репозитория)

- JVM-тесты (проверка таска): `cd android; .\gradlew.bat test` — было 220 (110 × debug/release).
- Один JVM-класс: `cd android; .\gradlew.bat testDebugUnitTest --tests "io.github.ddyakovlev1.voicebridge.dictation.GestureControllerTest"`.
- Эмулятор: `& "$env:LOCALAPPDATA\Android\Sdk\emulator\emulator.exe" -avd vb_test -no-window -no-audio -no-snapshot -no-boot-anim` (в фоне), adb — `$env:LOCALAPPDATA\Android\Sdk\platform-tools\adb.exe`, ждать `sys.boot_completed`. Глушить по окончании таска только свой эмулятор.
- Инструментальные: `cd android; .\gradlew.bat connectedDebugAndroidTest` — было 27; один класс `-Pandroid.testInstrumentationRunnerArguments.class=<FQCN>`. Эмулятор после долгой работы может завалить 10 тестов разом — перезапуск с `-wipe-data`.
- Release-APK: `powershell -ExecutionPolicy Bypass -File build-android.ps1` (нужна `dist\model`).
- Настоящий телефон, `settings.json` ПК и реестр — не трогать. Не коммитить: коммитит оркестратор.

**F1:**
- `FieldText.isStandardField(className, isEditable)`; `FieldText.needsProbe(text, isShowingHint, selStart, selEnd, canSetSelection)`; `FieldText.pasteAtCursor(..., canSetSelection, standardField)`; `FieldText.current(text, isShowingHint, selStart, selEnd, probe, canSetSelection = true, standardField = true)`.
- `service/LabelPlacement.place(button, buttonSize, width, height, screenW, safe, gap)`.
- Микрофон открывается на нити `voice-bridge-mic` сразу после касания; поздний/брошенный старт закрывается по номеру старта; `shutdown()` ставит финальное закрытие. Тестовые входы `micForTest`, `shutdownForTest`, `ServiceHarness.reconnect()`.
- Тесты: JVM 298, инструментальных 52.
