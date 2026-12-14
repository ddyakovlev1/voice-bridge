package io.github.ddyakovlev1.voicebridge.ui

import kotlin.math.abs
import kotlin.test.Test
import kotlin.test.assertEquals
import kotlin.test.assertFalse
import kotlin.test.assertTrue

class RipplesTest {
    private fun ripples() = Ripples(periodMs = 600, lifeMs = 1400, maxGrow = 0.2f)

    private fun near(expected: Float, actual: Float, eps: Float = 0.01f) =
        assertTrue(abs(expected - actual) <= eps, "ожидалось $expected, получено $actual")

    @Test
    fun beforeStartThereAreNoRings() {
        val r = ripples()
        assertFalse(r.active)
        assertEquals(emptyList(), r.rings(1000))
    }

    @Test
    fun aNewRingEveryPeriodAndEachLivesItsLife() {
        val r = ripples()
        r.start(1000)
        assertTrue(r.active)
        assertEquals(1, r.rings(1000).size)
        assertEquals(1, r.rings(1599).size)
        assertEquals(2, r.rings(1600).size) // второе кольцо родилось в 1600
        assertEquals(3, r.rings(2800).size) // живы родившиеся в 1600, 2200, 2800; первое умерло в 2400
        assertEquals(3, r.rings(2399).size)
        assertEquals(2, r.rings(2400).size) // первое прожило 1400 мс
    }

    @Test
    fun ringGrowsFromOneToOnePointTwoAndFadesOut() {
        val r = ripples()
        r.start(0)
        val born = r.rings(0).single()
        near(1f, born.scale, 0.0001f)
        near(0f, born.alpha, 0.0001f) // рождается прозрачным, без щелчка
        val mid = r.rings(700).first() // самое старое: половина жизни
        assertTrue(mid.scale in 1.15f..1.2f, "быстро растёт и замедляется: ${mid.scale}")
        val late = r.rings(1399).first()
        near(1.2f, late.scale, 0.001f)
        near(0f, late.alpha, 0.01f)
        assertTrue(mid.alpha > late.alpha)
    }

    @Test
    fun scaleNeverLeavesTheOnePointZeroToOnePointTwoRange() {
        val r = ripples()
        r.start(0)
        for (t in 0L..6000L step 37) for (ring in r.rings(t)) {
            assertTrue(ring.scale in 1f..1.2001f, "scale ${ring.scale} в $t")
            assertTrue(ring.alpha in 0f..1f, "alpha ${ring.alpha} в $t")
        }
    }

    @Test
    fun loudSpeechMakesRingsBrighterThanSilence() {
        val quiet = ripples().apply { start(0) }
        val loud = ripples().apply { start(0) }
        // громкость 1 держится достаточно долго, чтобы сглаживание дошло до неё
        for (t in 50L..2000L step 50) {
            quiet.level(0f, t)
            loud.level(1f, t)
        }
        val q = quiet.rings(2000).maxOf { it.alpha }
        val l = loud.rings(2000).maxOf { it.alpha }
        assertTrue(l > q + 0.2f, "громко $l, тихо $q")
        assertTrue(q > 0.05f, "тишина — кольца едва заметны, но есть: $q")
    }

    @Test
    fun smoothedLevelFallsAboutByEOverThreeHundredMs() {
        val r = ripples()
        r.start(0)
        // отсчёт 1,0 с большим шагом доводит сглаженное значение до 1
        r.level(1f, 10_000)
        val peak = r.smoothedLevel()
        near(1f, peak, 0.001f)
        r.level(0f, 10_300) // спад 300 мс: 1 / e
        near(0.368f, r.smoothedLevel(), 0.01f)
    }

    @Test
    fun levelAttackIsFasterThanDecay() {
        val up = ripples().apply { start(0) }
        up.level(1f, 50)
        val down = ripples().apply { start(0) }
        down.level(1f, 10_000)
        down.level(0f, 10_050)
        assertTrue(up.smoothedLevel() > 1f - down.smoothedLevel() + 0.2f)
    }

    @Test
    fun afterStopExistingRingsFadeOutAndNoNewOnesAppear() {
        val r = ripples()
        r.start(0)
        r.rings(1000) // кадр, в котором view узнала время
        r.stop()
        assertTrue(r.active) // кольца ещё догорают
        assertEquals(2, r.rings(1100).size) // родились в 0 и 600
        assertEquals(2, r.rings(1399).size)
        assertEquals(1, r.rings(1400).size) // кольцо из 0 прожило 1400 мс; в 1200 нового нет: остановили в 1000
        assertEquals(1, r.rings(1999).size)
        assertTrue(r.active)
        assertEquals(emptyList(), r.rings(2000)) // и кольцо из 600 умерло
        assertFalse(r.active)
    }

    @Test
    fun startAgainBeginsFreshRings() {
        val r = ripples()
        r.start(0)
        r.rings(500)
        r.stop()
        r.rings(5000)
        r.start(10_000)
        assertEquals(1, r.rings(10_000).size)
        assertTrue(r.active)
    }
}
