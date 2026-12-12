package io.github.ddyakovlev1.voicebridge.ui

import android.content.Context
import android.graphics.Canvas
import android.graphics.Paint
import android.graphics.RectF
import android.text.TextPaint
import android.util.TypedValue
import android.view.View

/** Подпись рядом с кнопкой: «пилюля» с одной строкой текста, как плашка индикатора ПК. */
class LabelView(context: Context) : View(context) {
    private val density = resources.displayMetrics.density
    private val background = Paint(Paint.ANTI_ALIAS_FLAG)
    private val ring = Paint(Paint.ANTI_ALIAS_FLAG).apply {
        style = Paint.Style.STROKE
        strokeWidth = density
    }
    private val paint = TextPaint(Paint.ANTI_ALIAS_FLAG).apply {
        textSize = TypedValue.applyDimension(
            TypedValue.COMPLEX_UNIT_SP,
            Theme.TEXT_SIZE_CALLOUT.toFloat(),
            resources.displayMetrics,
        )
    }
    private val rect = RectF()
    private var shown = ""
    private var isError = false

    var maxWidthPx = resources.displayMetrics.widthPixels

    fun setLabel(text: String, error: Boolean) {
        shown = text
        isError = error
        requestLayout()
        invalidate()
    }

    private fun padX() = Theme.SPACE_3 * density
    private fun padY() = Theme.SPACE_2 * density

    private fun fitted(): String {
        val room = maxWidthPx - 2 * padX()
        return android.text.TextUtils.ellipsize(shown, paint, room, android.text.TextUtils.TruncateAt.END).toString()
    }

    override fun onMeasure(widthMeasureSpec: Int, heightMeasureSpec: Int) {
        val width = paint.measureText(fitted()) + 2 * padX()
        val height = paint.fontMetrics.let { it.descent - it.ascent } + 2 * padY()
        setMeasuredDimension(Math.ceil(width.toDouble()).toInt(), Math.ceil(height.toDouble()).toInt())
    }

    override fun onDraw(canvas: Canvas) {
        val r = height / 2f
        rect.set(density / 2f, density / 2f, width - density / 2f, height - density / 2f)
        background.color = Theme.SURFACE
        canvas.drawRoundRect(rect, r, r, background)
        ring.color = if (isError) Theme.DANGER else Theme.LINE
        canvas.drawRoundRect(rect, r, r, ring)
        paint.color = if (isError) Theme.DANGER else Theme.INK
        canvas.drawText(fitted(), padX(), padY() - paint.fontMetrics.ascent, paint)
    }
}
