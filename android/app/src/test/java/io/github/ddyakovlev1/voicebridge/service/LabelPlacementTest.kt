package io.github.ddyakovlev1.voicebridge.service

import io.github.ddyakovlev1.voicebridge.ui.ButtonPoint
import io.github.ddyakovlev1.voicebridge.ui.SafeArea
import kotlin.test.Test
import kotlin.test.assertEquals

/** Экран 1080×2400, строка состояния 100, жестовая панель 60, вырез слева 80; кнопка 150, подпись 300×90, зазор 20. */
class LabelPlacementTest {
    private val safe = SafeArea(left = 80, top = 100, right = 0, bottom = 60)

    private fun place(button: ButtonPoint, width: Int = 300, height: Int = 90, area: SafeArea = safe) =
        LabelPlacement.place(button, 150, width, height, 1080, area, 20)

    @Test
    fun theLabelStandsCenteredAboveTheButton() {
        // центр кнопки 600 → x = 600 - 150; над кнопкой: 1000 - 90 - 20
        assertEquals(ButtonPoint(450, 890), place(ButtonPoint(525, 1000)))
    }

    @Test
    fun theLabelNeverGoesUnderTheStatusBar() {
        // над кнопкой было бы 225 - 90 - 20 = 115 — заходит под строку состояния с зазором (100 + 20): значит под кнопкой
        assertEquals(ButtonPoint(450, 225 + 150 + 20), place(ButtonPoint(525, 225)))
    }

    @Test
    fun theLabelFitsAboveRightBelowTheStatusBar() {
        // 240 - 90 - 20 = 130 ≥ 100 + 20: сверху помещается
        assertEquals(ButtonPoint(450, 130), place(ButtonPoint(525, 240)))
    }

    @Test
    fun theLabelStaysOutOfTheSideCutout() {
        // у левого края подпись прижата к вырезу (80 + 20), а не к краю экрана
        assertEquals(100, place(ButtonPoint(80, 1000)).x)
        assertEquals(1080 - 300 - 20, place(ButtonPoint(1080 - 150, 1000), area = SafeArea(0, 100, 0, 60)).x)
        assertEquals(1080 - 50 - 300 - 20, place(ButtonPoint(1080 - 50 - 150, 1000), area = SafeArea(0, 100, 50, 60)).x)
    }

    @Test
    fun withoutSafeAreaTheScreenEdgesAreTheLimit() {
        assertEquals(ButtonPoint(20, 300 - 90 - 20), place(ButtonPoint(0, 300), area = SafeArea.NONE))
    }
}
