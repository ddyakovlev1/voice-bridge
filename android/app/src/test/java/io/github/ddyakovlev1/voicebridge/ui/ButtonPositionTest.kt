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

    // ---- безопасная область: строка состояния, вырез, жестовая панель ----

    private val safe = SafeArea(left = 0, top = 100, right = 0, bottom = 60)

    @Test
    fun clampKeepsTheButtonOutOfTheSafeAreaMargins() {
        assertEquals(ButtonPoint(300, 100), ButtonPosition.clamp(ButtonPoint(300, 20), 1080, 2400, 150, safe))
        assertEquals(ButtonPoint(300, 2190), ButtonPosition.clamp(ButtonPoint(300, 2300), 1080, 2400, 150, safe))
    }

    @Test
    fun clampKeepsTheButtonOutOfSideCutouts() {
        val landscape = SafeArea(left = 80, top = 0, right = 40, bottom = 0)
        assertEquals(ButtonPoint(80, 500), ButtonPosition.clamp(ButtonPoint(0, 500), 2400, 1080, 150, landscape))
        assertEquals(ButtonPoint(2210, 500), ButtonPosition.clamp(ButtonPoint(2300, 500), 2400, 1080, 150, landscape))
    }

    @Test
    fun savedPlaceUnderTheStatusBarIsPulledOutOnLoad() {
        val store = MemoryStore()
        ButtonPosition.save(store, ButtonPoint(300, 10))
        assertEquals(ButtonPoint(300, 100), ButtonPosition.load(store, 1080, 2400, 150, safe))
    }

    @Test
    fun firstLaunchPlaceIsInsideTheSafeAreaAtTheRightEdge() {
        val p = ButtonPosition.load(MemoryStore(), 1080, 2400, 150, SafeArea(left = 0, top = 100, right = 70, bottom = 60))
        assertEquals(1080 - 70 - 150, p.x)
        assertTrue(p.y in 100..2190, "место $p вне области")
    }

    @Test
    fun noneSafeAreaChangesNothing() {
        assertEquals(ButtonPoint(930, 2250), ButtonPosition.clamp(ButtonPoint(5000, 5000), 1080, 2400, 150, SafeArea.NONE))
    }

    @Test
    fun safeAreaTooBigForTheScreenStillGivesAPoint() {
        assertEquals(ButtonPoint(80, 100), ButtonPosition.clamp(ButtonPoint(0, 0), 200, 200, 150, SafeArea(80, 100, 80, 100)))
    }
}
