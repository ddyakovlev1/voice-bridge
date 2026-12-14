# Заметки по коду Android (состояние на 2026-12-14, a05a707)

`P` = `android/app/src/main/java/io/github/ddyakovlev1/voicebridge/`, `T` = `android/app/src/test/java/io/github/ddyakovlev1/voicebridge/` (JVM), `AT` = `android/app/src/androidTest/java/io/github/ddyakovlev1/voicebridge/` (эмулятор), `DBG` = `android/app/src/debug/java/io/github/ddyakovlev1/voicebridge/debug/`.

## 1. Вставка — `P/service/TextInserter.kt`
- `TextComposer.compose(current, selStart, selEnd, insert): Composed(text, cursor)` — чистая; границы вне текста (−1) → в конец.
- `FieldText.current(text, hint, isShowingHint, selStart, selEnd): String` — `""` при `isShowingHint` или при `text.trim()==hint.trim()` и `selStart<=0 && selEnd<=0`; иначе текст. **Срабатывает, только если приложение отдаёт `hintText`.** Telegram, по всей видимости, отдаёт «Сообщение» как `text` без `hintText`/`isShowingHintText` → правило не срабатывает (баг R01). То же правило стирает настоящее слово, равное подсказке, с курсором в начале (G01).
- `TextInserter.insert(context, node, text)`: `node.refresh()` → `FieldText.current` → `compose` → `ACTION_SET_TEXT` → `ACTION_SET_SELECTION(cursor)` → `Inserted`; иначе буфер + `ACTION_PASTE` → `Pasted`/`Copied`/`Failed`. `copy()` ставит `EXTRA_IS_SENSITIVE` на API 33+.
- Зовётся из `DictationService.insert(command: Command.Insert)` (~стр. 324): оба режима сходятся в `Command.Insert`. DIRECT — `DictationMachine.recognized()` сразу даёт `Insert`; CONFIRM — `pending`, `Insert` по `Gesture.Tap` в состоянии `Confirm`.
- Тесты: `T/service/FieldTextTest.kt` (5, JVM); `AT/service/TextComposerTest.kt` (5, почему-то на эмуляторе); `AT/service/TextInserterTest.kt` (флаг sensitive).

## 2. Жест — `P/dictation/GestureController.kt`
- `GestureController(touchSlopPx, buttonDiameterPx)`, фазы `IDLE, PRESSED, DRAGGING, RECORDING`, `HOLD_DELAY_MS = 300L`, `CANCEL_DISTANCE_FACTOR = 1.5f`.
- `down(x,y,t,centerX,centerY)` → PRESSED, пусто. `move`: PRESSED и прошло 300 мс → `HoldStart`; PRESSED и сдвиг > slop → DRAGGING + `DragBy`; RECORDING и дальше 1,5 диаметра от центра → `HoldCancel`. `up`: PRESSED → `[HoldStart, HoldEnd]` или `[Tap]`; RECORDING → `[HoldEnd]`. `tick(t)`, `cancel(t)`, `deadline()` (= `downAt + 300` в PRESSED).
- `Gesture` (`P/dictation/Gesture.kt`): `DragBy(dx,dy)`, `HoldStart`, `HoldEnd`, `HoldCancel`, `Tap`.
- **Задержка R03:** запись начинается через 300 мс удержания, потом синхронный `recorder.start()` (AudioRecord) на главной нити; до этого кнопка никак не меняется, вибрация — внутри `startRecording()`.
- `DictationService.onButtonTouch(event)` (~505): DOWN → `touching=true`, `dragged=false`, `readScreen()`, центр из `buttonParams` (`x + buttonSize/2f`), `runGestures(gestures.down(...))`, `scheduleGestureTick()`; MOVE/UP/CANCEL; `endTouch()` сохраняет позицию при `dragged`. `runGestures`: `DragBy` → `drag(dx,dy)`, прочее → `exec(machine.gesture(g, now()))`.
- `DictationMachine.gesture` (~54): `HoldStart` (нужны `visible`, `field`, нет записи) → `pending=null`, `message=null`, `StartRecording`; `HoldEnd` → `StopAndRecognize(jobId, fieldId)`; `HoldCancel` → `CancelRecording` (без сообщения); `Tap` → `Insert` только в `Confirm` и том же поле. **В `Confirm` удержание начинает новую запись и сбрасывает `pending`.**
- `startRecording()` (~244): `vibrate()` если `settings.vibrateOnPress`; `worker.preload()`; `recorder.start()` или `injectedStart`; `Ok` → `beginRecordingUi()` (`recording=true`, `levelTick`, `limitTick` 300 с); иначе `machine.recordingFailed(...)`.
- Тесты: `T/dictation/GestureControllerTest.kt` (12, `GestureController(touchSlopPx = 10f, buttonDiameterPx = 100f)`), `T/dictation/DictationMachineTest.kt` (36).

## 3. Вибрация
- `DictationService.vibrate()` (~224): `VibratorManager.defaultVibrator` (31+) / `VIBRATOR_SERVICE`; `hasVibrator()`; `createOneShot(VIBRATE_MS=30, DEFAULT_AMPLITUDE)`; API 33+ — `VibrationAttributes.USAGE_ACCESSIBILITY`. Только при начале записи.
- `Settings.vibrateOnPress` (`P/Settings.kt`, ключ `vibrateOnPress`, по умолчанию `false`), переключатель в `ui/SettingsActivity.kt` (~237). `T/SettingsTest.kt`.
- Манифест: `android.permission.VIBRATE`. `compileSdk 36`, `minSdk 26`, `targetSdk 35`.

## 4. Кнопка — `P/ui/FloatingButtonView.kt`, окно в `DictationService`
- `DIAMETER_DP = 56`, `sizePx(context)`; `onMeasure` — квадрат `sizePx`. `state: ButtonState` (сеттер → `onKindChanged()` + `invalidate`). `pushLevel(level)` сдвигает `history` (`Theme.BARS` = 8).
- Аниматоры: `spinner` (0→360, `DURATION_SPIN` 750, бесконечно) для `Loading/Processing`; `popper` (`DURATION_CHECK` 150) для `Confirm`/успешного `Message`. `onDetachedFromWindow` гасит оба.
- `onDraw`: `corner = dp(Theme.BUTTON_RADIUS)` (16), `FRAME_INSET_DP = 1.5f`; заливка `ACCENT_FILL` в `Confirm`, иначе `SURFACE`; обводка 2 dp `ACCENT` при записи, `DANGER` при ошибке, иначе 1 dp `LINE`. Idle — микрофон, Recording — 8 столбиков, Loading/Processing — дуга, Confirm — галочка `ON_ACCENT`, Message — `drawAlert(DANGER)`/`drawCheck(SUCCESS)`.
- `Theme` (`P/ui/Theme.kt`): цвета `BG, SURFACE, SURFACE_2, SURFACE_3, LINE, CONTROL_BORDER, TRACK_OFF, KNOB, INK, INK_2, INK_3, ACCENT (0xFFFF7A1A), ACCENT_HOVER, ACCENT_FILL, ACCENT_FILL_HOVER, ON_ACCENT, ACCENT_TEXT, ACCENT_SOFT, FOCUS_RING, DANGER, SUCCESS, WARNING, SHADOW_COLOR, SHADOW_RING`; размеры `SPACE_*`, `RADIUS_*`, `BUTTON_RADIUS=16`; длительности `DURATION_HOVER/CHECK/TRACK/SWITCH/APPEAR(320)/FLIP/SPIN`; кривые `EASE_OUT, EASE_IN_OUT, EASE_SWITCH`; `BARS, BAR_*`, `ICON_SIZE`. Hex только здесь (`ThemeTest`).
- `showButton()` (~414): `readScreen()`, `ButtonPosition.load(store, screenW, screenH, buttonSize)`, окно `baseParams(buttonSize, buttonSize, touchable=true)` + `x,y`; `LabelView` — отдельное окно, `FLAG_NOT_TOUCHABLE`. `baseParams`: `TYPE_ACCESSIBILITY_OVERLAY`, `TRANSLUCENT`, `TOP|START`, `FLAG_NOT_FOCUSABLE | FLAG_LAYOUT_IN_SCREEN | FLAG_LAYOUT_NO_LIMITS | FLAG_NOT_TOUCH_MODAL`. Появление: alpha 0, scale `APPEAR_SCALE 0.8` → 1 за `APPEAR_MS 320`; затем `poll` каждые 1,5 с.
- `hideButton()` (~445), `render(state)` (~464, подпись: «Загружаю модель…», «Распознаю…», текст сообщения, текст галочки), `placeLabel()` (~486: над кнопкой с зазором 8 dp, иначе под ней). `drag()` (~555) → `ButtonPosition.clamp`, `updateViewLayout`, `placeLabel`.
- `readScreen()` (~390): `getRealMetrics` — весь экран. `onConfigurationChanged` (~130) перечитывает экран и позицию.
- `P/ui/ButtonPosition.kt`: `ButtonPoint(x,y)`; `load` (по умолчанию `(screenW - size, screenH*6/10)`), `save` (`buttonX/buttonY`), `clamp(p, w, h, size)` — только края экрана. **Системные отступы (строка состояния, вырез, жестовая панель) нигде не учитываются** (G02). `T/ui/ButtonPositionTest.kt` (6).

## 5. Запись — `P/audio/Recorder.kt`
- `samples = FloatArray(16000*10)`, растёт удвоением до `16000*300` (≈19,2 МБ) и **никогда не уменьшается** (G05); `Recorder` один на всю службу.
- `start(): StartResult {Ok, NoPermission, Busy}` — синхронно на вызывающей нити: `AudioRecord.Builder` (`VOICE_RECOGNITION`, `PCM_FLOAT`), `startRecording`, нить `voice-bridge-recorder` c `readLoop`.
- `readLoop`: `n <= 0` при `running` → `failed = true`, выход. `readFailed()`, `level()`. `finish()` → `stop()` + `samples.copyOf(count)`; `cancel()` → `stop()`. `stop()`: `running=false`, `audio.stop()`, `join(500)`, `release()`.
- **G04:** `failed` читает только `levelTick` раз в 50 мс; `stopAndRecognize` его не проверяет → обрыв перед отпусканием даёт обрезанную запись в распознавание. Сбой во время `stop()` теряется (`running` уже `false`).
- `DictationService.stopAndRecognize` (~291): `<300 мс` → `discarded`; цифровая тишина → `discarded` + «Микрофон не слышит»; `!hasSound` → `discarded`; иначе `worker.submit`. `micLost()` (~263) → `recordingFailed("Микрофон перестал записывать")`.
- `AudioRules`: `MIN_RECORDING_MS = 300`, `MAX_SECONDS = 300`. `AT/service/RecorderTest.kt` использует `pumpForTest`.

## 6. Отладка и тесты на эмуляторе
- `DBG/TestFieldActivity` — один `EditText` (`hint = "test field"`, `contentDescription = "test-field"`, `showSoftInputOnFocus = false`, `EXTRA_PASSWORD`). `DBG/DebugDictateReceiver` → `DictationService.instance.dictateSamples(WavReader.read(file))`.
- `dictateSamples(samples, start)` — `HoldStart` + `HoldEnd` через машину. `runCommandsForTest`, `buttonCenter()`.
- `AT/service/ServiceHarness` (`enable()`, `waitFor(timeout){}` с опросом 50 мс). `AT/service/ButtonStatesTest` (5): `@Before` открывает `TestFieldActivity`, ждёт `buttonCenter() != null` 20 с.
- **G06, гипотеза:** кнопка появляется только из `recheckFocus()` по событию доступности; если `rootInActiveWindow == null` в этот момент — тихий выход, повторной проверки нет (`poll` стартует только после `showButton`). Ещё: `fieldId` от закрытого окна прошлого теста.
- Прочие: `AT/DictationEndToEndTest.kt`, `RecognitionWorkerTest`, `ServiceShutdownTest`.

## 7. Версии и выпуск
- `android/app/build.gradle.kts`: `versionCode = 2`, `versionName = "1.0.1"`.
- `build-android.ps1` → `dist\voice-bridge.apk` (модель из `dist\model`).
- README: `README.md` стр. 11 (бейдж `android-v1.0.1`), 131 (`voice-bridge-android-1.0.1.apk`, ссылка на выпуск), «Настройки» ~137 — без вибрации; `README.en.md` стр. 11, 132, ~138.
- `res/xml/accessibility_service_config.xml`: события `typeViewFocused|typeWindowStateChanged|typeWindowsChanged`, `notificationTimeout=50`.
