package io.github.ddyakovlev1.voicebridge.ui

import io.github.ddyakovlev1.voicebridge.MemoryStore
import kotlin.test.Test
import kotlin.test.assertEquals
import kotlin.test.assertTrue

class ButtonPositionTest {
    @Test
    fun savedPlaceSurvivesReload() {
        val store = MemoryStore()
        ButtonPosition.save(store, ButtonPoint(300, 700))
        assertEquals(ButtonPoint(300, 700), ButtonPosition.load(store, 1080, 2400, 150))
    }

    @Test
    fun placeIsPulledInsideSmallerScreen() {
        val store = MemoryStore()
        ButtonPosition.save(store, ButtonPoint(900, 2000))
        // поворот: экран 2400×1080, кнопка 150 — по высоте последняя допустимая точка 930
        assertEquals(ButtonPoint(900, 930), ButtonPosition.load(store, 2400, 1080, 150))
        assertEquals(ButtonPoint(450, 930), ButtonPosition.load(store, 600, 1080, 150))
    }

    @Test
    fun rotatingBackRestoresOriginalPlace() {
        val store = MemoryStore()
        ButtonPosition.save(store, ButtonPoint(900, 2000))
        ButtonPosition.load(store, 2400, 1080, 150)
        assertEquals(ButtonPoint(900, 2000), ButtonPosition.load(store, 1080, 2400, 150))
    }

    @Test
    fun negativeSavedPlaceIsPulledToEdge() {
        val store = MemoryStore()
        ButtonPosition.save(store, ButtonPoint(-40, -5))
        assertEquals(ButtonPoint(0, 0), ButtonPosition.load(store, 1080, 2400, 150))
    }

    @Test
    fun firstLaunchPlaceIsVisibleAtRightEdge() {
        val p = ButtonPosition.load(MemoryStore(), 1080, 2400, 150)
        assertTrue(p.x in 0..930 && p.y in 0..2250, "место $p вне экрана")
        assertTrue(p.x > 540, "по умолчанию кнопка у правого края: $p")
    }

    @Test
    fun buttonLargerThanScreenStaysAtZero() {
        val store = MemoryStore()
        ButtonPosition.save(store, ButtonPoint(50, 50))
        assertEquals(ButtonPoint(0, 0), ButtonPosition.load(store, 100, 100, 150))
    }
}
