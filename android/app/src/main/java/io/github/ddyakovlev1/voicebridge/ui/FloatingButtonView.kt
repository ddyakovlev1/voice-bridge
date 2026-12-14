package io.github.ddyakovlev1.voicebridge.ui

import android.animation.ValueAnimator
import android.content.Context
import android.graphics.Canvas
import android.graphics.Paint
import android.graphics.Path
import android.graphics.RectF
import android.os.SystemClock
import android.view.MotionEvent
import android.view.View
import android.view.animation.OvershootInterpolator
import android.view.animation.PathInterpolator
import kotlin.math.PI
import kotlin.math.cos
import io.github.ddyakovlev1.voicebridge.dictation.ButtonState
import io.github.ddyakovlev1.voicebridge.lang.Lang

/**
 * Кнопка диктовки — скруглённый квадрат. Рисует [ButtonState] по образцу индикатора ПК: микрофон, когда ничего
 * не идёт; 8 столбиков громкости (новое справа, старые бледнее) во время записи; вращающаяся дуга
 * при загрузке модели и распознавании; галочка, когда текст ждёт подтверждения; значок ошибки.
 * Подписи рисует [LabelView] рядом, в отдельном окне. Касания отдаёт [touchListener].
 *
 * Вид больше самой кнопки на поле [haloPx] с каждой стороны: в нём расходятся волны записи
 * ([Ripples], до +20 % стороны). Кнопка проседает под пальцем ([press]), пружинит при отпускании
 * и «дышит» при загрузке и распознавании. Кадры идут только пока что-то движется; при выключенных
 * системных анимациях волн и дыхания нет, проседание мгновенное.
 */
class FloatingButtonView(context: Context) : View(context) {
    /** Получает сырые касания; результат — «касание обработано». */
    var touchListener: ((MotionEvent) -> Boolean)? = null

    var state: ButtonState = ButtonState.Idle
        set(value) {
            val kindChanged = field::class != value::class || (field as? ButtonState.Message)?.isError !=
                (value as? ButtonState.Message)?.isError
            field = value
            if (value is ButtonState.Recording) {
                if (kindChanged) history.fill(0f)
            }
            if (kindChanged) onKindChanged()
            invalidate()
        }

    private val density = resources.displayMetrics.density
    private val side = sizePx(context).toFloat()
    private val halo = haloPx(context).toFloat()
    private val history = FloatArray(Theme.BARS)
    private val fill = Paint(Paint.ANTI_ALIAS_FLAG).apply { style = Paint.Style.FILL }
    private val stroke = Paint(Paint.ANTI_ALIAS_FLAG).apply {
        style = Paint.Style.STROKE
        strokeCap = Paint.Cap.ROUND
        strokeJoin = Paint.Join.ROUND
    }
    private val path = Path()
    private val rect = RectF()

    private var spin = 0f
    private val spinner = ValueAnimator.ofFloat(0f, 360f).apply {
        duration = Theme.DURATION_SPIN
        repeatCount = ValueAnimator.INFINITE
        interpolator = PathInterpolator(Theme.EASE_IN_OUT[0], Theme.EASE_IN_OUT[1], Theme.EASE_IN_OUT[2], Theme.EASE_IN_OUT[3])
        addUpdateListener {
            spin = it.animatedValue as Float
            invalidate()
        }
    }
    private var pop = 1f
    private val popper = ValueAnimator.ofFloat(0f, 1f).apply {
        duration = Theme.DURATION_CHECK
        interpolator = PathInterpolator(Theme.EASE_OUT[0], Theme.EASE_OUT[1], Theme.EASE_OUT[2], Theme.EASE_OUT[3])
        addUpdateListener {
            pop = it.animatedValue as Float
            invalidate()
        }
    }

    // волны записи
    private val ripples = Ripples(Theme.RIPPLE_PERIOD_MS, Theme.RIPPLE_LIFE_MS, Theme.RIPPLE_GROW)
    private var rippling = false

    // проседание под пальцем и пружина
    private var pressScale = 1f
    private var pressAnim: ValueAnimator? = null

    /** Палец на кнопке (последний вызов [press]). */
    var pressedDown = false
        private set

    // дыхание: вес 0..1 плавно проявляется и затихает, фаза идёт от начала
    private var breathWeight = 0f
    private var breathOn = false
    private var breathStart = 0L
    private var breathFade: ValueAnimator? = null

    init {
        contentDescription = Lang.tr("Диктовка Voice Bridge", "Voice Bridge dictation")
    }

    /** Громкость очередного окна записи, 0..1: столбики сдвигаются влево, волны ярче. */
    fun pushLevel(level: Float) {
        history.copyInto(history, 0, 1, history.size)
        history[history.size - 1] = level.coerceIn(0f, 1f)
        if (rippling) ripples.level(level, SystemClock.uptimeMillis())
        if (state is ButtonState.Recording) invalidate()
    }

    /**
     * Палец лёг на кнопку ([down] = true) или поднялся: кнопка проседает за [Theme.DURATION_PRESS]
     * и пружинит обратно с лёгким перелётом.
     */
    fun press(down: Boolean) {
        pressedDown = down
        pressAnim?.cancel()
        pressAnim = null
        val from = pressScale
        val to = if (down) Theme.PRESS_SCALE else 1f
        if (from == to) return
        if (!ValueAnimator.areAnimatorsEnabled() || !isAttachedToWindow) {
            pressScale = to
            invalidate()
            return
        }
        pressAnim = ValueAnimator.ofFloat(0f, 1f).apply {
            duration = if (down) Theme.DURATION_PRESS else Theme.DURATION_RELEASE
            interpolator = if (down) {
                PathInterpolator(Theme.EASE_OUT[0], Theme.EASE_OUT[1], Theme.EASE_OUT[2], Theme.EASE_OUT[3])
            } else {
                OvershootInterpolator(Theme.RELEASE_OVERSHOOT)
            }
            addUpdateListener {
                pressScale = from + (to - from) * (it.animatedValue as Float)
                invalidate()
            }
            start()
        }
    }

    private fun onKindChanged() {
        val s = state
        val spinning = s is ButtonState.Loading || s is ButtonState.Processing
        if (spinning && isAttachedToWindow) {
            if (!spinner.isRunning) spinner.start()
        } else {
            spinner.cancel()
        }
        val checked = s is ButtonState.Confirm || (s is ButtonState.Message && !s.isError)
        if (checked) popper.start() else pop = 1f
        syncMotion()
    }

    /** Волны и дыхание — по состоянию; без системных анимаций их нет. */
    private fun syncMotion() {
        val animate = ValueAnimator.areAnimatorsEnabled() && isAttachedToWindow
        val wantRipples = animate && state is ButtonState.Recording
        if (wantRipples && !rippling) {
            ripples.start(SystemClock.uptimeMillis())
        } else if (!wantRipples && rippling) {
            ripples.stop()
        }
        rippling = wantRipples
        val s = state
        val wantBreath = animate && (s is ButtonState.Loading || s is ButtonState.Processing)
        if (wantBreath != breathOn) {
            breathOn = wantBreath
            if (wantBreath) breathStart = SystemClock.uptimeMillis()
            fadeBreathTo(if (wantBreath) 1f else 0f)
        }
    }

    private fun fadeBreathTo(target: Float) {
        breathFade?.cancel()
        val from = breathWeight
        if (from == target) return
        breathFade = ValueAnimator.ofFloat(from, target).apply {
            duration = Theme.DURATION_BREATH_FADE
            addUpdateListener {
                breathWeight = it.animatedValue as Float
                invalidate()
            }
            start()
        }
    }

    override fun onAttachedToWindow() {
        super.onAttachedToWindow()
        onKindChanged()
    }

    override fun onDetachedFromWindow() {
        spinner.cancel()
        popper.cancel()
        pressAnim?.cancel()
        breathFade?.cancel()
        breathWeight = 0f
        breathOn = false
        pressScale = 1f
        rippling = false
        super.onDetachedFromWindow()
    }

    override fun onMeasure(widthMeasureSpec: Int, heightMeasureSpec: Int) {
        val size = windowPx(context)
        setMeasuredDimension(size, size)
    }

    override fun onTouchEvent(event: MotionEvent): Boolean = touchListener?.invoke(event) ?: false

    override fun onDraw(canvas: Canvas) {
        val now = SystemClock.uptimeMillis()
        val mid = width / 2f
        if (rippling || ripples.active) drawRipples(canvas, mid, now)

        // проседание и дыхание: масштаб вокруг центра кнопки, а не окна
        val breath = if (breathWeight > 0f) {
            val phase = ((now - breathStart) % Theme.BREATH_PERIOD_MS).toFloat() / Theme.BREATH_PERIOD_MS
            1f + (Theme.BREATH_SCALE - 1f) * breathWeight * (0.5f - 0.5f * cos(2.0 * PI * phase).toFloat())
        } else {
            1f
        }
        val scale = pressScale * breath
        canvas.save()
        canvas.scale(scale, scale, mid, mid)
        canvas.translate(halo, halo)
        drawButton(canvas)
        canvas.restore()

        // кадры — только пока что-то движется; в покое ничего не планируем
        if (ripples.active || breathWeight > 0f) postInvalidateOnAnimation()
    }

    /** Кольца от края кнопки наружу: рамка кнопки растёт до +[Theme.RIPPLE_GROW] и гаснет. */
    private fun drawRipples(canvas: Canvas, mid: Float, now: Long) {
        val inset = dp(FRAME_INSET_DP)
        val half = side / 2f - inset
        stroke.strokeWidth = dp(Theme.RIPPLE_STROKE_DP)
        stroke.color = Theme.ACCENT
        for (ring in ripples.rings(now)) {
            val h = half * ring.scale
            rect.set(mid - h, mid - h, mid + h, mid + h)
            stroke.alpha = (255 * ring.alpha).toInt()
            val corner = dp(Theme.BUTTON_RADIUS.toFloat()) * ring.scale
            canvas.drawRoundRect(rect, corner, corner, stroke)
        }
        stroke.alpha = 255
    }

    /** Сама кнопка в квадрате `side`; канва уже сдвинута на [halo]. */
    private fun drawButton(canvas: Canvas) {
        val s = state
        val cx = side / 2f
        val cy = side / 2f
        val corner = dp(Theme.BUTTON_RADIUS.toFloat())

        // подложка и обводка — по одному прямоугольнику. Отступ = половина самой толстой обводки
        // (2 dp при записи) + 0.5 dp: внешний край обводки не ближе 0.5 dp к краю кнопки при любой толщине.
        val inset = dp(FRAME_INSET_DP)
        rect.set(inset, inset, side - inset, side - inset)
        fill.color = if (s is ButtonState.Confirm) Theme.ACCENT_FILL else Theme.SURFACE
        canvas.drawRoundRect(rect, corner, corner, fill)
        stroke.strokeWidth = dp(if (s is ButtonState.Recording) 2f else 1f)
        stroke.color = when {
            s is ButtonState.Recording -> Theme.ACCENT
            s is ButtonState.Message && s.isError -> Theme.DANGER
            else -> Theme.LINE
        }
        canvas.drawRoundRect(rect, corner, corner, stroke)

        when (s) {
            ButtonState.Idle -> drawMic(canvas, cx, cy, Theme.ACCENT)
            is ButtonState.Recording -> drawBars(canvas, cx, cy)
            ButtonState.Loading, ButtonState.Processing -> drawSpinner(canvas, cx, cy)
            is ButtonState.Confirm -> drawCheck(canvas, cx, cy, Theme.ON_ACCENT)
            is ButtonState.Message ->
                if (s.isError) drawAlert(canvas, cx, cy, Theme.DANGER) else drawCheck(canvas, cx, cy, Theme.SUCCESS)
        }
    }

    private fun drawBars(canvas: Canvas, cx: Float, cy: Float) {
        val barW = dp(Theme.BAR_WIDTH.toFloat())
        val gap = dp(Theme.BAR_GAP.toFloat())
        val total = Theme.BARS * barW + (Theme.BARS - 1) * gap
        var x = cx - total / 2f
        val minH = dp(Theme.BAR_MIN_HEIGHT.toFloat())
        val span = dp((Theme.BAR_MAX_HEIGHT - Theme.BAR_MIN_HEIGHT).toFloat())
        for (i in 0 until Theme.BARS) {
            val h = minH + history[i] * span
            fill.color = Theme.ACCENT
            fill.alpha = (255 * (0.35f + 0.65f * (i + 1) / Theme.BARS)).toInt()
            rect.set(x, cy - h / 2f, x + barW, cy + h / 2f)
            canvas.drawRoundRect(rect, barW / 2f, barW / 2f, fill)
            x += barW + gap
        }
        fill.alpha = 255
    }

    private fun drawSpinner(canvas: Canvas, cx: Float, cy: Float) {
        val r = iconPx() * 9f / 24f
        stroke.color = Theme.INK_2
        stroke.strokeWidth = iconPx() * 1.75f / 24f
        rect.set(cx - r, cy - r, cx + r, cy + r)
        canvas.drawArc(rect, spin - 90f, 270f, false, stroke)
    }

    /** Значок на сетке 24 в квадрате ICON_SIZE (Lucide, линия 1,75), как на ПК. */
    private inline fun icon(canvas: Canvas, cx: Float, cy: Float, color: Int, scale: Float = 1f, draw: (Float) -> Unit) {
        val unit = iconPx() / 24f
        stroke.color = color
        stroke.strokeWidth = 1.75f * unit
        canvas.save()
        canvas.translate(cx - 12f * unit * scale, cy - 12f * unit * scale)
        canvas.scale(unit * scale, unit * scale)
        stroke.strokeWidth = 1.75f
        draw(unit)
        canvas.restore()
    }

    private fun drawMic(canvas: Canvas, cx: Float, cy: Float, color: Int) = icon(canvas, cx, cy, color) {
        rect.set(9f, 2f, 15f, 15f)
        canvas.drawRoundRect(rect, 3f, 3f, stroke)
        path.reset()
        path.moveTo(19f, 10f)
        path.lineTo(19f, 12f)
        rect.set(5f, 5f, 19f, 19f)
        path.arcTo(rect, 0f, 180f)
        path.lineTo(5f, 10f)
        canvas.drawPath(path, stroke)
        canvas.drawLine(12f, 19f, 12f, 22f, stroke)
    }

    private fun drawCheck(canvas: Canvas, cx: Float, cy: Float, color: Int) = icon(canvas, cx, cy, color, 0.6f + 0.4f * pop) {
        path.reset()
        path.moveTo(20f, 6f)
        path.lineTo(9f, 17f)
        path.lineTo(4f, 12f)
        canvas.drawPath(path, stroke)
    }

    private fun drawAlert(canvas: Canvas, cx: Float, cy: Float, color: Int) = icon(canvas, cx, cy, color) {
        canvas.drawCircle(12f, 12f, 10f, stroke)
        canvas.drawLine(12f, 8f, 12f, 12f, stroke)
        canvas.drawLine(12f, 16f, 12.01f, 16f, stroke)
    }

    private fun iconPx() = dp(Theme.ICON_SIZE.toFloat() + 4f)

    private fun dp(value: Float) = value * density

    companion object {
        /** Сторона кнопки, dp. */
        const val DIAMETER_DP = 56

        /** Отступ подложки и обводки от края вида, dp: половина толщины 2 dp + 0.5 dp запаса. */
        private const val FRAME_INSET_DP = 1.5f

        /** Поле вокруг кнопки под волны, dp: толщина линии волны и запас. */
        private const val HALO_EXTRA_DP = 2

        /** Сторона самой кнопки, px. */
        fun sizePx(context: Context): Int = Math.round(DIAMETER_DP * context.resources.displayMetrics.density)

        /** Поле вокруг кнопки с каждой стороны, px: волна растёт на 20 % стороны, то есть на 10 % с каждого края. */
        fun haloPx(context: Context): Int =
            Math.ceil(Theme.RIPPLE_GROW / 2.0 * sizePx(context)).toInt() + Math.round(HALO_EXTRA_DP * context.resources.displayMetrics.density)

        /** Сторона окна кнопки: кнопка и поле для волн. */
        fun windowPx(context: Context): Int = sizePx(context) + 2 * haloPx(context)
    }
}
