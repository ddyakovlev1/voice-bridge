package io.github.ddyakovlev1.voicebridge.service

import android.accessibilityservice.AccessibilityService
import android.content.Context
import android.content.SharedPreferences
import android.graphics.PixelFormat
import android.graphics.Point
import android.os.Handler
import android.os.Looper
import android.os.Build
import android.os.SystemClock
import android.os.VibrationAttributes
import android.os.VibrationEffect
import android.os.Vibrator
import android.os.VibratorManager
import android.view.Gravity
import android.view.MotionEvent
import android.view.ViewConfiguration
import android.view.WindowInsets
import android.view.WindowManager
import android.view.accessibility.AccessibilityEvent
import android.view.accessibility.AccessibilityNodeInfo
import io.github.ddyakovlev1.voicebridge.PreferencesStore
import io.github.ddyakovlev1.voicebridge.Settings
import io.github.ddyakovlev1.voicebridge.audio.AudioRules
import io.github.ddyakovlev1.voicebridge.audio.Recorder
import io.github.ddyakovlev1.voicebridge.audio.Recording
import io.github.ddyakovlev1.voicebridge.audio.StartResult
import io.github.ddyakovlev1.voicebridge.audio.isDigitalSilence
import io.github.ddyakovlev1.voicebridge.dictation.ButtonState
import io.github.ddyakovlev1.voicebridge.dictation.Command
import io.github.ddyakovlev1.voicebridge.dictation.DictationMachine
import io.github.ddyakovlev1.voicebridge.dictation.Gesture
import io.github.ddyakovlev1.voicebridge.dictation.GestureController
import io.github.ddyakovlev1.voicebridge.dictation.HapticKind
import io.github.ddyakovlev1.voicebridge.dictation.HapticPlan
import io.github.ddyakovlev1.voicebridge.dictation.HapticSpec
import io.github.ddyakovlev1.voicebridge.lang.Lang
import io.github.ddyakovlev1.voicebridge.text.Cleanup
import io.github.ddyakovlev1.voicebridge.ui.ButtonPoint
import io.github.ddyakovlev1.voicebridge.ui.ButtonPosition
import io.github.ddyakovlev1.voicebridge.ui.FloatingButtonView
import io.github.ddyakovlev1.voicebridge.ui.LabelView
import io.github.ddyakovlev1.voicebridge.ui.SafeArea
import java.util.concurrent.LinkedBlockingQueue
import java.util.concurrent.RejectedExecutionException
import java.util.concurrent.ThreadPoolExecutor
import java.util.concurrent.TimeUnit
import java.util.concurrent.atomic.AtomicLong

/**
 * Служба специальных возможностей: следит за фокусом редактируемого поля, показывает кнопку
 * окном `TYPE_ACCESSIBILITY_OVERLAY`, пишет голос, отдаёт запись [RecognitionWorker] и вставляет
 * текст в поле. Единственная, кто знает про `AccessibilityNodeInfo`, окна кнопки и буфер обмена.
 * Всё решает [DictationMachine]; здесь только исполнение её команд. Работает в главной нити.
 */
class DictationService : AccessibilityService(), RecognitionListener, SharedPreferences.OnSharedPreferenceChangeListener {
    private val handler = Handler(Looper.getMainLooper())
    private lateinit var prefs: SharedPreferences
    private lateinit var store: PreferencesStore
    private lateinit var settings: Settings
    private lateinit var windowManager: WindowManager
    private lateinit var machine: DictationMachine
    private lateinit var gestures: GestureController
    private lateinit var recorder: Recorder
    private lateinit var worker: RecognitionWorker

    private var button: FloatingButtonView? = null
    private var label: LabelView? = null
    private var buttonParams: WindowManager.LayoutParams? = null
    private var labelParams: WindowManager.LayoutParams? = null
    private var buttonSize = 0
    private var halo = 0
    private var safe = SafeArea.NONE
    private var vibrator: Vibrator? = null
    private var forcedStart: StartResult? = null
    private var startPending = false

    /**
     * Нить микрофона: `AudioRecord` открывается и закрывается здесь, а не в главной нити (открытие
     * занимает десятки миллисекунд и замораживало бы анимацию нажатия). Одна нить — открытия и
     * закрытия идут строго по очереди; без работы нить через несколько секунд уходит сама.
     */
    private val micThread = ThreadPoolExecutor(1, 1, MIC_THREAD_IDLE_S, TimeUnit.SECONDS, LinkedBlockingQueue()) { r ->
        Thread(r, "voice-bridge-mic")
    }.apply { allowCoreThreadTimeOut(true) }

    /** Номер старта, которого ждёт главная нить; 0 — не ждёт никакого (отпустили, скрыли, выключили). */
    private val wantedStart = AtomicLong(0)
    private var startCounter = 0L

    /** Только в нити микрофона: номер старта, чей `AudioRecord` сейчас может быть открыт. */
    private var openStart = 0L
    private var onRecorderStartForTest: (() -> Unit)? = null
    private var micOpenForTest: (() -> StartResult)? = null
    private var micCloseForTest: (() -> Unit)? = null
    private var hapticLogForTest: MutableList<HapticKind>? = null
    private var screenW = 0
    private var screenH = 0

    private var fieldId: Long? = null
    private var touching = false
    private var focusAttempts = 0
    private var dragged = false
    private var recording = false
    private var injected: FloatArray? = null
    private var injectedStart = StartResult.Ok
    private var injectedFailed = false
    private var state: ButtonState = ButtonState.Idle
    private val queue = ArrayDeque<Command>()
    private var executing = false

    private val tickRunnable = Runnable { tick() }
    private val gestureTick = Runnable { runGestures(gestures.tick(now())) }

    /** Показывает запись, отложенную на окно перетаскивания ([GestureController.revealAt]). */
    private val revealRecording = Runnable { if (state is ButtonState.Recording) button?.state = state }
    private val levelTick = object : Runnable {
        override fun run() {
            if (!recording) return
            if (injected == null && recorder.readFailed()) {
                micLost()
                return
            }
            button?.pushLevel(recorder.level())
            handler.postDelayed(this, LEVEL_INTERVAL_MS)
        }
    }
    private val limitTick = Runnable { exec(machine.recordingLimit(now())) }
    private val focusRetry = Runnable { if (!touching) recheckFocus() }
    private val poll = object : Runnable {
        override fun run() {
            if (button == null) return
            if (!touching) recheckFocus()
            handler.postDelayed(this, POLL_INTERVAL_MS)
        }
    }

    /** Состояние кнопки сейчас (для проверок). */
    val buttonState: ButtonState get() = state

    override fun onServiceConnected() {
        super.onServiceConnected()
        prefs = getSharedPreferences(PreferencesStore.FILE_NAME, Context.MODE_PRIVATE)
        store = PreferencesStore(prefs)
        settings = Settings(store)
        Lang.current = settings.language
        windowManager = getSystemService(Context.WINDOW_SERVICE) as WindowManager
        buttonSize = FloatingButtonView.sizePx(this)
        halo = FloatingButtonView.haloPx(this)
        readScreen()
        machine = DictationMachine(settings.insertMode)
        gestures = GestureController(ViewConfiguration.get(this).scaledTouchSlop.toFloat(), buttonSize.toFloat())
        recorder = Recorder(this)
        worker = RecognitionWorker(this, this, settings.unloadIdle).also { it.start() }
        prefs.registerOnSharedPreferenceChangeListener(this)
        instance = this
    }

    override fun onUnbind(intent: android.content.Intent?): Boolean {
        shutdown()
        return super.onUnbind(intent)
    }

    override fun onDestroy() {
        shutdown()
        super.onDestroy()
    }

    override fun onInterrupt() {}

    /** Поворот экрана: кнопка остаётся в пределах нового экрана. */
    override fun onConfigurationChanged(newConfig: android.content.res.Configuration) {
        super.onConfigurationChanged(newConfig)
        val view = button ?: return
        val params = buttonParams ?: return
        readScreen()
        val point = ButtonPosition.load(store, screenW, screenH, buttonSize, safe)
        params.x = point.x - halo
        params.y = point.y - halo
        runCatching { windowManager.updateViewLayout(view, params) }
        placeLabel()
    }

    private fun shutdown() {
        if (instance !== this) return
        instance = null
        handler.removeCallbacksAndMessages(null)
        prefs.unregisterOnSharedPreferenceChangeListener(this)
        // отложенный старт микрофона больше не нужен: ни колбэк, ни нить микрофона его не откроют
        dropPendingStart()
        if (recording) closeMic()
        recording = false
        // открытие, которое уже шло в нити микрофона, закрывается там же, следом за ним
        onMicThread { closeMic() }
        removeWindows()
        worker.shutdown()
    }

    override fun onSharedPreferenceChanged(sharedPreferences: SharedPreferences?, key: String?) {
        Lang.current = settings.language
        exec(machine.setMode(settings.insertMode))
        worker.unloadIdle = settings.unloadIdle
        worker.refreshUnloadSetting()
    }

    // ---- фокус --------------------------------------------------------------------------

    override fun onAccessibilityEvent(event: AccessibilityEvent?) {
        when (event?.eventType) {
            AccessibilityEvent.TYPE_VIEW_FOCUSED,
            AccessibilityEvent.TYPE_WINDOWS_CHANGED,
            AccessibilityEvent.TYPE_WINDOW_STATE_CHANGED,
            -> if (!touching) {
                focusAttempts = 0
                recheckFocus()
            }
        }
    }

    /** Ищет редактируемое поле в фокусе ввода; пароли не в счёт. */
    private fun recheckFocus() {
        handler.removeCallbacks(focusRetry)
        val root = rootInActiveWindow
        if (root == null) {
            // окна переключаются: кнопку не трогаем, но событие второй раз не придёт — проверим позже
            retryFocusLater()
            return
        }
        val focused = root.findFocus(AccessibilityNodeInfo.FOCUS_INPUT)
        // событие пришло раньше, чем окно отдало узел с фокусом ввода: тоже проверим позже
        if (focused == null && fieldId == null) retryFocusLater()
        val id = if (focused != null && focused.isEditable && !focused.isPassword) idOf(focused) else null
        if (id == fieldId) return
        fieldId = id
        exec(machine.fieldFocused(id))
    }

    /** Повтор проверки фокуса через [FOCUS_RETRY_MS], не больше [FOCUS_RETRIES] раз за одно событие. */
    private fun retryFocusLater() {
        if (focusAttempts >= FOCUS_RETRIES) return
        focusAttempts++
        handler.postDelayed(focusRetry, FOCUS_RETRY_MS)
    }

    private fun idOf(node: AccessibilityNodeInfo): Long =
        (node.windowId.toLong() shl 32) or Integer.toUnsignedLong(node.hashCode())

    private fun focusedField(): AccessibilityNodeInfo? {
        val focused = rootInActiveWindow?.findFocus(AccessibilityNodeInfo.FOCUS_INPUT) ?: return null
        return if (focused.isEditable && !focused.isPassword) focused else null
    }

    // ---- команды ------------------------------------------------------------------------

    private fun now() = SystemClock.uptimeMillis()

    /**
     * Команды, порождённые во время исполнения (ответ машины на то, что только что сделала служба),
     * встают в очередь за текущим списком: иначе их `Render` обгонит `Render` из того же списка и
     * на кнопке останется устаревшая картинка.
     */
    private fun exec(commands: List<Command>) {
        queue.addAll(commands)
        if (executing) return
        executing = true
        try {
            while (queue.isNotEmpty()) execute(queue.removeFirst())
        } finally {
            executing = false
            queue.clear()
        }
        scheduleTick()
    }

    private fun execute(command: Command) {
        when (command) {
            Command.Show -> showButton()
            Command.Hide -> hideButton()
            Command.StartRecording -> startRecording()
            is Command.StopAndRecognize -> stopAndRecognize(command)
            Command.CancelRecording -> stopRecording(cancel = true)
            is Command.Insert -> insert(command)
            is Command.Render -> render(command.state)
        }
    }

    private fun vibratorOrNull(): Vibrator? = vibrator ?: runCatching {
        if (Build.VERSION.SDK_INT >= 31) {
            (getSystemService(Context.VIBRATOR_MANAGER_SERVICE) as VibratorManager).defaultVibrator
        } else {
            @Suppress("DEPRECATION")
            getSystemService(Context.VIBRATOR_SERVICE) as Vibrator
        }
    }.getOrNull()?.also { vibrator = it }

    /**
     * Отклик кнопки: плотный «клик» при нажатии и лёгкий «тик» при отпускании (если включено в
     * настройках). Какой эффект — решает [HapticPlan] по возможностям телефона; нет вибромотора
     * или система отказала — молча ничего.
     */
    private fun haptic(kind: HapticKind) {
        hapticLogForTest?.add(kind)
        if (!settings.vibrateOnPress) return
        runCatching {
            val motor = vibratorOrNull() ?: return@runCatching
            if (!motor.hasVibrator()) return@runCatching
            val sdk = Build.VERSION.SDK_INT
            val primitives = sdk >= 30 && motor.areAllPrimitivesSupported(
                VibrationEffect.Composition.PRIMITIVE_CLICK,
                VibrationEffect.Composition.PRIMITIVE_TICK,
            )
            val amplitude = motor.hasAmplitudeControl()
            val effect = when (val spec = HapticPlan.choose(kind, sdk, primitives, amplitude)) {
                is HapticSpec.Primitive ->
                    if (sdk >= 30) {
                        VibrationEffect.startComposition().addPrimitive(spec.id, spec.scale).compose()
                    } else {
                        null
                    }
                is HapticSpec.Predefined ->
                    if (sdk >= 29) VibrationEffect.createPredefined(spec.id) else null
                is HapticSpec.OneShot -> VibrationEffect.createOneShot(spec.ms, spec.amplitude)
            } ?: return@runCatching
            if (sdk >= 33) {
                // назначение «специальные возможности»: система не глушит его ни для службы
                // в фоне, ни при выключенном отклике касаний
                motor.vibrate(effect, VibrationAttributes.createForUsage(VibrationAttributes.USAGE_ACCESSIBILITY))
            } else {
                motor.vibrate(effect)
            }
        }
    }

    private fun startRecording() {
        worker.preload()
        if (injected != null) {
            finishStart(injectedStart)
            return
        }
        // микрофон открывается в своей нити, главная только ждёт ответа: проседание и волны идут
        // своим ходом. Начало — сообщением, после касания: обработка касания не ждёт ничего
        val start = ++startCounter
        startPending = true
        wantedStart.set(start)
        handler.post {
            if (!stillWanted(start)) return@post
            onRecorderStartForTest?.invoke()
            val forced = forcedStart
            if (forced != null) {
                micOpened(start, forced)
                return@post
            }
            onMicThread {
                // отпустили, пока сообщение шло в очереди: микрофон не открываем вовсе
                if (wantedStart.get() != start) return@onMicThread
                // хвост прошлого брошенного старта, если его ещё не закрыли
                if (openStart != 0L) closeMic()
                openStart = 0L
                val result = micOpenForTest?.invoke() ?: recorder.start()
                if (result != StartResult.Ok) {
                    handler.post { micOpened(start, result) }
                    return@onMicThread
                }
                openStart = start
                if (wantedStart.get() != start) {
                    // пока открывали, отпустили, скрыли или выключили: сразу закрыть
                    closeMic()
                    openStart = 0L
                    return@onMicThread
                }
                handler.post { micOpened(start, result) }
            }
        }
    }

    /** Старт [start] всё ещё нужен: служба жива, его не отменили и не сменил новый. */
    private fun stillWanted(start: Long): Boolean =
        instance === this && startPending && wantedStart.get() == start

    /** Ответ нити микрофона, в главной нити. Опоздавший ответ (старт уже не нужен) закрывает микрофон. */
    private fun micOpened(start: Long, result: StartResult) {
        if (!stillWanted(start)) {
            // служба выключена — закроет её последняя задача в нити микрофона; иначе закрываем здесь
            if (result == StartResult.Ok && instance === this) {
                onMicThread { if (openStart == start) { closeMic(); openStart = 0L } }
            }
            return
        }
        startPending = false
        finishStart(result)
    }

    /** Старт, которого ждали, больше не нужен. */
    private fun dropPendingStart() {
        startPending = false
        wantedStart.set(0)
    }

    private fun onMicThread(task: () -> Unit) {
        try {
            micThread.execute(task)
        } catch (e: RejectedExecutionException) {
            // нить микрофона не принимает задач: значит и открывать нечего
        }
    }

    /** Закрывает микрофон и выбрасывает записанное. Зовётся из главной нити или из нити микрофона. */
    private fun closeMic() {
        micCloseForTest?.invoke()
        recorder.cancel()
    }

    private fun finishStart(started: StartResult) {
        when (started) {
            StartResult.Ok -> beginRecordingUi()
            StartResult.NoPermission -> exec(
                machine.recordingFailed(
                    Lang.tr("Нет доступа к микрофону — откройте Voice Bridge", "No microphone access — open Voice Bridge"),
                    now(),
                ),
            )
            StartResult.Busy -> exec(
                machine.recordingFailed(Lang.tr("Микрофон занят", "The microphone is busy"), now()),
            )
        }
    }

    /** Микрофон отвалился посреди записи: запись брошена, человеку сказано. */
    private fun micLost() {
        stopRecording(cancel = true)
        exec(micLostCommands())
    }

    private fun micLostCommands(): List<Command> = machine.recordingFailed(
        Lang.tr("Микрофон перестал записывать", "The microphone stopped recording"),
        now(),
    )

    private fun beginRecordingUi() {
        recording = true
        handler.post(levelTick)
        handler.postDelayed(limitTick, AudioRules.MAX_SECONDS * 1000L)
    }

    private fun stopRecording(cancel: Boolean): Recording? {
        handler.removeCallbacks(limitTick)
        // микрофон ещё не открыт: открывать уже не нужно, а открывающийся закроется в своей нити
        dropPendingStart()
        if (!recording) return null
        recording = false
        return if (cancel) {
            closeMic()
            null
        } else {
            micCloseForTest?.invoke()
            recorder.finish()
        }
    }

    private fun stopAndRecognize(command: Command.StopAndRecognize) {
        val fed = injected
        val taken = if (fed != null) {
            recording = false
            handler.removeCallbacks(limitTick)
            Recording(fed, injectedFailed)
        } else {
            stopRecording(cancel = false) ?: Recording(FloatArray(0), false)
        }
        if (taken.failed) {
            // микрофон оборвался до отпускания (или в момент остановки): обрубок не распознаём
            exec(machine.discarded(command.jobId))
            exec(micLostCommands())
            return
        }
        val samples = taken.samples
        val millis = samples.size * 1000L / SAMPLE_RATE
        if (millis < AudioRules.MIN_RECORDING_MS) {
            exec(machine.discarded(command.jobId))
            return
        }
        if (isDigitalSilence(samples)) {
            // ни одна ошибка не молчит: микрофон есть, но отдаёт одни нули
            exec(machine.discarded(command.jobId))
            exec(
                machine.showMessage(
                    Lang.tr("Микрофон не слышит", "Microphone hears nothing"),
                    isError = true,
                    t = now(),
                ),
            )
            return
        }
        if (!AudioRules.hasSound(samples)) {
            exec(machine.discarded(command.jobId))
            return
        }
        // отпускание: запись правда ушла в распознавание (не тап, не тишина, не обрыв)
        haptic(HapticKind.Release)
        worker.submit(command.jobId, samples)
    }

    private fun insert(command: Command.Insert) {
        val text = command.text
        val node = if (command.fieldId != null) focusedField() else null
        val result = if (node != null && idOf(node) == command.fieldId) {
            TextInserter.insert(this, node, text)
        } else if (TextInserter.copy(this, text)) {
            InsertResult.Copied
        } else {
            InsertResult.Failed
        }
        when (result) {
            InsertResult.Inserted, InsertResult.Pasted -> {}
            InsertResult.Copied -> exec(
                machine.showMessage(
                    Lang.tr("Скопировано, вставьте вручную", "Copied, paste manually"),
                    isError = false,
                    t = now(),
                ),
            )
            InsertResult.Failed -> exec(
                machine.showMessage(
                    Lang.tr("Не удалось вставить текст", "Could not insert the text"),
                    isError = true,
                    t = now(),
                ),
            )
        }
    }

    private fun tick() {
        exec(machine.tick(now()))
    }

    private fun scheduleTick() {
        handler.removeCallbacks(tickRunnable)
        val deadline = machine.deadline() ?: return
        handler.postDelayed(tickRunnable, maxOf(0L, deadline - now()) + 20L)
    }

    // ---- ответы рабочей нити ---------------------------------------------------------------

    override fun onLoading() {
        if (instance !== this) return
        exec(machine.modelLoading())
    }

    override fun onLoaded(error: String?) {
        if (instance !== this) return
        val out = machine.modelLoaded()
        exec(out)
        if (error != null) exec(machine.showMessage(error, true, now()))
    }

    override fun onRecognized(jobId: Long, text: String) {
        if (instance !== this) return
        val cleaned = Cleanup.forInsertion(Cleanup.clean(text))
        exec(if (cleaned.isBlank()) machine.discarded(jobId) else machine.recognized(jobId, cleaned, now()))
    }

    override fun onFailed(jobId: Long, message: String) {
        if (instance !== this) return
        exec(machine.failed(jobId, message, now()))
    }

    // ---- окна ----------------------------------------------------------------------------

    private fun readScreen() {
        val metrics = android.util.DisplayMetrics()
        @Suppress("DEPRECATION")
        windowManager.defaultDisplay.getRealMetrics(metrics)
        screenW = metrics.widthPixels
        screenH = metrics.heightPixels
        safe = readSafeArea()
    }

    /** Куда кнопку ставить нельзя: строка состояния, вырез камеры, жестовая панель или кнопки навигации. */
    private fun readSafeArea(): SafeArea {
        if (Build.VERSION.SDK_INT >= 30) {
            return runCatching {
                val insets = windowManager.currentWindowMetrics.windowInsets.getInsetsIgnoringVisibility(
                    WindowInsets.Type.systemBars() or WindowInsets.Type.displayCutout(),
                )
                SafeArea(insets.left, insets.top, insets.right, insets.bottom)
            }.getOrDefault(SafeArea.NONE)
        }
        return SafeArea(0, systemDimen("status_bar_height"), 0, systemDimen("navigation_bar_height"))
    }

    private fun systemDimen(name: String): Int {
        val id = resources.getIdentifier(name, "dimen", "android")
        return if (id > 0) resources.getDimensionPixelSize(id) else 0
    }

    private fun baseParams(width: Int, height: Int, touchable: Boolean): WindowManager.LayoutParams {
        var flags = WindowManager.LayoutParams.FLAG_NOT_FOCUSABLE or
            // координаты окна — от левого верхнего угла экрана, а не от края под строкой состояния
            WindowManager.LayoutParams.FLAG_LAYOUT_IN_SCREEN or
            WindowManager.LayoutParams.FLAG_LAYOUT_NO_LIMITS or
            WindowManager.LayoutParams.FLAG_NOT_TOUCH_MODAL
        if (!touchable) flags = flags or WindowManager.LayoutParams.FLAG_NOT_TOUCHABLE
        return WindowManager.LayoutParams(
            width,
            height,
            WindowManager.LayoutParams.TYPE_ACCESSIBILITY_OVERLAY,
            flags,
            PixelFormat.TRANSLUCENT,
        ).apply { gravity = Gravity.TOP or Gravity.START }
    }

    private fun showButton() {
        if (button != null) return
        readScreen()
        val point = ButtonPosition.load(store, screenW, screenH, buttonSize, safe)
        val view = FloatingButtonView(this)
        view.touchListener = ::onButtonTouch
        // окно больше кнопки на поле под волны: ставим его так, чтобы сама кнопка стояла в point
        val window = FloatingButtonView.windowPx(this)
        val params = baseParams(window, window, touchable = true).apply {
            x = point.x - halo
            y = point.y - halo
        }
        val tag = LabelView(this).apply { visibility = android.view.View.GONE }
        val tagParams = baseParams(WindowManager.LayoutParams.WRAP_CONTENT, WindowManager.LayoutParams.WRAP_CONTENT, false)
        try {
            windowManager.addView(view, params)
            windowManager.addView(tag, tagParams)
        } catch (e: RuntimeException) {
            // окно не добавилось (служба на выходе); кнопки не будет, пока не придёт новый фокус
            runCatching { windowManager.removeView(view) }
            return
        }
        button = view
        label = tag
        buttonParams = params
        labelParams = tagParams
        view.alpha = 0f
        view.scaleX = APPEAR_SCALE
        view.scaleY = APPEAR_SCALE
        view.animate().alpha(1f).scaleX(1f).scaleY(1f).setDuration(APPEAR_MS).start()
        handler.postDelayed(poll, POLL_INTERVAL_MS)
    }

    private fun hideButton() {
        handler.removeCallbacks(poll)
        handler.removeCallbacks(levelTick)
        handler.removeCallbacks(gestureTick)
        if (recording) closeMic()
        recording = false
        dropPendingStart()
        touching = false
        removeWindows()
        state = ButtonState.Idle
    }

    private fun removeWindows() {
        button?.let { runCatching { windowManager.removeView(it) } }
        label?.let { runCatching { windowManager.removeView(it) } }
        button = null
        label = null
        buttonParams = null
        labelParams = null
    }

    private fun render(newState: ButtonState) {
        state = newState
        handler.removeCallbacks(revealRecording)
        val view = button ?: return
        // звук уже пишется, но волны — только когда ясно, что это не перетаскивание
        val revealAt = if (newState is ButtonState.Recording && ::gestures.isInitialized) gestures.revealAt() else null
        val wait = if (revealAt != null) revealAt - now() else 0L
        if (wait > 0) handler.postDelayed(revealRecording, wait) else view.state = newState
        val text = when (newState) {
            ButtonState.Loading -> Lang.tr("Загружаю модель…", "Loading model…")
            ButtonState.Processing -> Lang.tr("Распознаю…", "Recognizing…")
            is ButtonState.Message -> newState.text
            is ButtonState.Confirm -> newState.text.trim()
            else -> null
        }
        val tag = label ?: return
        if (text == null) {
            tag.visibility = android.view.View.GONE
            return
        }
        tag.maxWidthPx = screenW - 2 * Math.round(16 * resources.displayMetrics.density)
        tag.setLabel(text, (newState as? ButtonState.Message)?.isError == true)
        tag.visibility = android.view.View.VISIBLE
        placeLabel()
    }

    private fun placeLabel() {
        val tag = label ?: return
        val params = labelParams ?: return
        val anchor = buttonParams ?: return
        tag.measure(
            android.view.View.MeasureSpec.UNSPECIFIED,
            android.view.View.MeasureSpec.UNSPECIFIED,
        )
        // подпись стоит у самой кнопки, а не у края окна с полем под волны
        val at = LabelPlacement.place(
            ButtonPoint(anchor.x + halo, anchor.y + halo),
            buttonSize,
            tag.measuredWidth,
            tag.measuredHeight,
            screenW,
            safe,
            Math.round(8 * resources.displayMetrics.density),
        )
        params.x = at.x
        params.y = at.y
        runCatching { windowManager.updateViewLayout(tag, params) }
    }

    // ---- касания ---------------------------------------------------------------------------

    private fun onButtonTouch(event: MotionEvent): Boolean {
        val params = buttonParams ?: return false
        val t = now()
        when (event.actionMasked) {
            MotionEvent.ACTION_DOWN -> {
                touching = true
                dragged = false
                // отклик — первым делом, до экрана, жеста и микрофона: кнопка отзывается сразу
                button?.press(true)
                haptic(HapticKind.Press)
                readScreen()
                val cx = params.x + (buttonSize + 2 * halo) / 2f
                val cy = params.y + (buttonSize + 2 * halo) / 2f
                // на галочке касание не пишет сразу: тап вставляет текст, удержание начинает запись
                val instant = state !is ButtonState.Confirm
                runGestures(gestures.down(event.rawX, event.rawY, t, cx, cy, instant))
                scheduleGestureTick()
            }
            MotionEvent.ACTION_MOVE -> runGestures(gestures.move(event.rawX, event.rawY, t))
            MotionEvent.ACTION_UP -> {
                runGestures(gestures.up(event.rawX, event.rawY, t))
                button?.press(false)
                endTouch()
            }
            MotionEvent.ACTION_CANCEL -> {
                runGestures(gestures.cancel(t))
                button?.press(false)
                endTouch()
            }
        }
        return true
    }

    private fun endTouch() {
        touching = false
        handler.removeCallbacks(gestureTick)
        if (dragged) {
            buttonParams?.let { ButtonPosition.save(store, ButtonPoint(it.x + halo, it.y + halo)) }
        }
    }

    private fun scheduleGestureTick() {
        handler.removeCallbacks(gestureTick)
        val deadline = gestures.deadline() ?: return
        handler.postDelayed(gestureTick, maxOf(0L, deadline - now()))
    }

    private fun runGestures(list: List<Gesture>) {
        for (gesture in list) {
            when (gesture) {
                is Gesture.DragBy -> drag(gesture.dx, gesture.dy)
                else -> exec(machine.gesture(gesture, now()))
            }
        }
        scheduleGestureTick()
    }

    private fun drag(dx: Float, dy: Float) {
        val view = button ?: return
        val params = buttonParams ?: return
        dragged = true
        val moved = ButtonPosition.clamp(
            ButtonPoint(params.x + halo + Math.round(dx), params.y + halo + Math.round(dy)),
            screenW,
            screenH,
            buttonSize,
            safe,
        )
        params.x = moved.x - halo
        params.y = moved.y - halo
        runCatching { windowManager.updateViewLayout(view, params) }
        placeLabel()
    }

    // ---- отладочный вход -------------------------------------------------------------------

    /**
     * Подаёт [samples] вместо записи, как будто кнопку подержали и отпустили. Вызывается только
     * отладочным приёмником; без поля в фокусе машина ничего не сделает.
     */
    fun dictateSamples(samples: FloatArray, start: StartResult = StartResult.Ok, micFailed: Boolean = false) {
        injected = samples
        injectedStart = start
        injectedFailed = micFailed
        exec(machine.gesture(Gesture.HoldStart, now()))
        exec(machine.gesture(Gesture.HoldEnd, now()))
        injected = null
        injectedStart = StartResult.Ok
        injectedFailed = false
    }

    /** Для проверок: исполняет готовый список команд так, как исполнил бы ответ машины. */
    internal fun runCommandsForTest(commands: List<Command>) = exec(commands)

    /** Центр кнопки на экране; `null`, если кнопки нет. */
    fun buttonCenter(): Point? {
        val params = buttonParams ?: return null
        return Point(params.x + halo + buttonSize / 2, params.y + halo + buttonSize / 2)
    }

    /** Для проверок: касание кнопки так, как его отдало бы окно. */
    internal fun touchForTest(event: MotionEvent): Boolean = onButtonTouch(event)

    /** Для проверок: запись «начинается» с этим исходом, не трогая микрофон; `null` — по-настоящему. */
    internal fun hooksForTest(onStart: (() -> Unit)?, hapticLog: MutableList<HapticKind>?) {
        onRecorderStartForTest = onStart
        hapticLogForTest = hapticLog
    }

    /** Для проверок: кнопка сейчас проседает под пальцем. */
    internal fun buttonPressedForTest(): Boolean = button?.pressedDown == true

    /** Что сейчас нарисовано на кнопке (может отставать от [buttonState] на окно перетаскивания). */
    internal fun shownStateForTest(): ButtonState? = button?.state

    internal fun forceStartForTest(result: StartResult?) {
        forcedStart = result
    }

    /**
     * Для проверок: микрофон «открывает» [open] (в нити микрофона, вместо `AudioRecord`), а каждое
     * закрытие сообщается в [close]; `null` — по-настоящему.
     */
    internal fun micForTest(open: (() -> StartResult)?, close: (() -> Unit)?) {
        micOpenForTest = open
        micCloseForTest = close
    }

    /** Для проверок: выключение службы так, как его делает система (`onUnbind`). */
    internal fun shutdownForTest() = shutdown()

    companion object {
        @Volatile
        var instance: DictationService? = null
            private set

        private const val SAMPLE_RATE = 16000
        private const val LEVEL_INTERVAL_MS = 50L
        private const val POLL_INTERVAL_MS = 1500L
        private const val FOCUS_RETRY_MS = 200L
        private const val FOCUS_RETRIES = 10
        private const val APPEAR_MS = 320L
        private const val APPEAR_SCALE = 0.8f
        private const val MIC_THREAD_IDLE_S = 5L
    }
}
