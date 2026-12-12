package io.github.ddyakovlev1.voicebridge.ui

import io.github.ddyakovlev1.voicebridge.KeyValueStore

/** Левый верхний угол кнопки в экранных пикселях. */
data class ButtonPoint(val x: Int, val y: Int)

/**
 * Где кнопка появляется. Хранится то место, куда её поставили, а в пределы экрана оно
 * подправляется только при чтении: после поворота туда-обратно кнопка возвращается на своё место.
 */
object ButtonPosition {
    private const val KEY_X = "buttonX"
    private const val KEY_Y = "buttonY"

    fun load(store: KeyValueStore, screenW: Int, screenH: Int, buttonSize: Int): ButtonPoint {
        val saved = if (store.contains(KEY_X) && store.contains(KEY_Y)) {
            ButtonPoint(store.getInt(KEY_X, 0), store.getInt(KEY_Y, 0))
        } else {
            // первый запуск: у правого края, ниже середины — под большой палец
            ButtonPoint(screenW - buttonSize, screenH * 6 / 10)
        }
        return clamp(saved, screenW, screenH, buttonSize)
    }

    fun save(store: KeyValueStore, p: ButtonPoint) {
        store.putInt(KEY_X, p.x)
        store.putInt(KEY_Y, p.y)
    }

    fun clamp(p: ButtonPoint, screenW: Int, screenH: Int, buttonSize: Int) = ButtonPoint(
        p.x.coerceIn(0, maxOf(0, screenW - buttonSize)),
        p.y.coerceIn(0, maxOf(0, screenH - buttonSize)),
    )
}
