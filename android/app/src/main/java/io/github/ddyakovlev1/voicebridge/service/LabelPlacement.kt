package io.github.ddyakovlev1.voicebridge.service

import io.github.ddyakovlev1.voicebridge.ui.ButtonPoint
import io.github.ddyakovlev1.voicebridge.ui.SafeArea

/** Где стоит подпись у кнопки; чистая, без Android, чтобы проверяться отдельно. */
object LabelPlacement {
    /**
     * Левый верхний угол подписи [width]×[height]: по центру над кнопкой ([button] — её левый верхний
     * угол, [buttonSize] — сторона) с зазором [gap], а если сверху не помещается — под ней.
     */
    fun place(
        button: ButtonPoint,
        buttonSize: Int,
        width: Int,
        height: Int,
        screenW: Int,
        safe: SafeArea,
        gap: Int,
    ): ButtonPoint {
        // границы — безопасная область (строка состояния, вырез, панели), а не край экрана
        val left = safe.left + gap
        val right = screenW - safe.right - width - gap
        val x = (button.x + buttonSize / 2 - width / 2).coerceIn(left, maxOf(left, right))
        val above = button.y - height - gap
        val y = if (above >= safe.top + gap) above else button.y + buttonSize + gap
        return ButtonPoint(x, y)
    }
}
