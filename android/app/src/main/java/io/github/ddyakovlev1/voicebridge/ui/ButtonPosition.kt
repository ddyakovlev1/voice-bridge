package io.github.ddyakovlev1.voicebridge.ui

import io.github.ddyakovlev1.voicebridge.KeyValueStore

/** Отступы от краёв экрана, куда кнопку ставить нельзя. */
data class SafeArea(val left: Int, val top: Int, val right: Int, val bottom: Int) {
    companion object {
        val NONE = SafeArea(0, 0, 0, 0)
    }
}

/** Левый верхний угол кнопки в экранных пикселях. */
data class ButtonPoint(val x: Int, val y: Int)

/**
 * Где кнопка появляется. Хранится то место, куда её поставили, а в пределы экрана оно
 * подправляется только при чтении: после поворота туда-обратно кнопка возвращается на своё место.
 */
object ButtonPosition {
    private const val KEY_X = "buttonX"
    private const val KEY_Y = "buttonY"

    fun load(store: KeyValueStore, screenW: Int, screenH: Int, buttonSize: Int, safe: SafeArea = SafeArea.NONE): ButtonPoint {
        val saved = if (store.contains(KEY_X) && store.contains(KEY_Y)) {
            ButtonPoint(store.getInt(KEY_X, 0), store.getInt(KEY_Y, 0))
        } else {
            // первый запуск: у правого края, ниже середины — под большой палец
            ButtonPoint(screenW - safe.right - buttonSize, screenH * 6 / 10)
        }
        return clamp(saved, screenW, screenH, buttonSize, safe)
    }

    fun save(store: KeyValueStore, p: ButtonPoint) {
        store.putInt(KEY_X, p.x)
        store.putInt(KEY_Y, p.y)
    }

    /** Левый верхний угол кнопки в пределах экрана без [safe]; не помещается — прижимается к левому/верхнему краю области. */
    fun clamp(p: ButtonPoint, screenW: Int, screenH: Int, buttonSize: Int, safe: SafeArea = SafeArea.NONE) = ButtonPoint(
        p.x.coerceIn(safe.left, maxOf(safe.left, screenW - safe.right - buttonSize)),
        p.y.coerceIn(safe.top, maxOf(safe.top, screenH - safe.bottom - buttonSize)),
    )
}
