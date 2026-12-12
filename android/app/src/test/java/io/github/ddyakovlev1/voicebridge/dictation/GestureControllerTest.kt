package io.github.ddyakovlev1.voicebridge.dictation

import kotlin.test.Test
import kotlin.test.assertEquals
import kotlin.test.assertNull

class GestureControllerTest {
    // порог касания 10 пикселей, кнопка 100 пикселей: отмена дальше 150 от центра
    private fun controller() = GestureController(touchSlopPx = 10f, buttonDiameterPx = 100f)

    @Test
    fun holdInPlaceStartsRecordingAfterDelayAndEndsOnRelease() {
        val c = controller()
        assertEquals(emptyList(), c.down(100f, 100f, 0))
        assertEquals(emptyList(), c.tick(299))
        assertEquals(listOf(Gesture.HoldStart), c.tick(300))
        assertEquals(emptyList(), c.tick(900)) // повторно не стартует
        assertEquals(listOf(Gesture.HoldEnd), c.up(100f, 100f, 1000))
    }

    @Test
    fun shortTouchIsTapAndNeverRecords() {
        val c = controller()
        c.down(100f, 100f, 0)
        assertEquals(listOf(Gesture.Tap), c.up(100f, 100f, 299))
        assertEquals(emptyList(), c.tick(1000)) // таймер после отпускания не оживает
    }

    @Test
    fun smallJitterBeforeHoldIsNotDrag() {
        val c = controller()
        c.down(100f, 100f, 0)
        assertEquals(emptyList(), c.move(106f, 108f, 50)) // расстояние ровно 10 — ещё не сдвиг
        assertEquals(listOf(Gesture.HoldStart), c.tick(300))
    }

    @Test
    fun movingPastSlopBeforeHoldDragsAndNeverRecords() {
        val c = controller()
        c.down(100f, 100f, 0)
        assertEquals(emptyList(), c.move(103f, 100f, 50))
        assertEquals(listOf(Gesture.DragBy(20f, 0f)), c.move(120f, 100f, 60)) // от точки касания
        assertEquals(listOf(Gesture.DragBy(10f, 10f)), c.move(130f, 110f, 70)) // дальше — от прошлой точки
        assertEquals(emptyList(), c.tick(500))
        assertEquals(emptyList(), c.up(130f, 110f, 600))
        assertNull(c.deadline())
    }

    @Test
    fun releaseAfterDragIsNotTap() {
        val c = controller()
        c.down(0f, 0f, 0)
        c.move(50f, 0f, 20)
        assertEquals(emptyList(), c.up(50f, 0f, 30))
    }

    @Test
    fun goingFarDuringRecordingCancelsIt() {
        val c = controller()
        c.down(100f, 100f, 0)
        c.tick(300)
        assertEquals(emptyList(), c.move(248f, 100f, 400)) // 148 < 150
        assertEquals(listOf(Gesture.HoldCancel), c.move(252f, 100f, 410)) // 152 > 150
        assertEquals(emptyList(), c.move(100f, 100f, 420)) // вернулся — запись не возобновляется
        assertEquals(emptyList(), c.up(100f, 100f, 430))
    }

    @Test
    fun cancelDistanceIsMeasuredFromButtonCenterNotFromTouchPoint() {
        val c = controller()
        c.down(150f, 100f, 0, centerX = 100f, centerY = 100f)
        c.tick(300)
        assertEquals(emptyList(), c.move(249f, 100f, 400)) // 149 от центра
        assertEquals(listOf(Gesture.HoldCancel), c.move(251f, 100f, 410))
    }

    @Test
    fun smallWiggleDuringRecordingDoesNotDrag() {
        val c = controller()
        c.down(100f, 100f, 0)
        c.tick(300)
        assertEquals(emptyList(), c.move(130f, 100f, 400))
        assertEquals(listOf(Gesture.HoldEnd), c.up(130f, 100f, 500))
    }

    @Test
    fun holdDelayIsHonouredEvenWithoutTick() {
        val c = controller()
        c.down(100f, 100f, 0)
        assertEquals(listOf(Gesture.HoldStart), c.move(101f, 100f, 400))
        val d = controller()
        d.down(100f, 100f, 0)
        assertEquals(listOf(Gesture.HoldStart, Gesture.HoldEnd), d.up(100f, 100f, 400))
    }

    @Test
    fun systemCancelEndsRecordingAsHoldCancel() {
        val c = controller()
        c.down(100f, 100f, 0)
        c.tick(300)
        assertEquals(listOf(Gesture.HoldCancel), c.cancel(500))
        val d = controller()
        d.down(100f, 100f, 0)
        assertEquals(emptyList(), d.cancel(100)) // ещё не писали — отменять нечего
        assertEquals(emptyList(), d.up(100f, 100f, 120))
    }

    @Test
    fun deadlineTellsWhenToTick() {
        val c = controller()
        assertNull(c.deadline())
        c.down(0f, 0f, 50)
        assertEquals(350L, c.deadline())
        c.tick(350)
        assertNull(c.deadline())
    }

    @Test
    fun secondTouchStartsFresh() {
        val c = controller()
        c.down(0f, 0f, 0)
        c.tick(300)
        c.up(0f, 0f, 400)
        c.down(0f, 0f, 1000)
        assertEquals(emptyList(), c.tick(1200))
        assertEquals(listOf(Gesture.HoldStart), c.tick(1300))
    }
}
