package io.github.ddyakovlev1.voicebridge.service

import kotlin.test.Test
import kotlin.test.assertEquals
import kotlin.test.assertFalse
import kotlin.test.assertTrue

class FieldTextTest {
    @Test
    fun hintShownByTheSystemIsEmpty() {
        assertEquals("", FieldText.current("Сообщение", true, 9, 9, null))
    }

    @Test
    fun emptyOrMissingTextIsEmpty() {
        assertEquals("", FieldText.current(null, false, -1, -1, null))
        assertEquals("", FieldText.current("", false, 0, 0, null))
    }

    @Test
    fun hintHandedOutAsTextIsEmptyWhenTheProbeIsRefused() {
        assertEquals("", FieldText.current("Сообщение", false, 0, 0, Probe.Refused))
        assertEquals("", FieldText.current("Сообщение", false, -1, -1, Probe.Refused))
    }

    @Test
    fun realTextIsKeptWhenTheProbeIsAccepted() {
        assertEquals("Привет", FieldText.current("Привет", false, 0, 0, Probe.Accepted))
    }

    @Test
    fun aWordEqualToTheHintIsKeptWhenTheProbeIsAccepted() {
        // слово, которое человек набрал сам и оставил курсор в начале, не стирается
        assertEquals("Сообщение", FieldText.current("Сообщение", false, 0, 0, Probe.Accepted))
    }

    @Test
    fun cursorPastTheStartMeansRealTextWithoutAProbe() {
        assertEquals("Сообщение", FieldText.current("Сообщение", false, 9, 9, null))
        assertEquals("Привет", FieldText.current("Привет", false, 3, 6, null))
    }

    @Test
    fun theProbeIsNeededOnlyForNonEmptyTextWithTheCursorAtTheStart() {
        assertTrue(FieldText.needsProbe("Сообщение", false, 0, 0))
        assertTrue(FieldText.needsProbe("Сообщение", false, -1, -1))
        assertFalse(FieldText.needsProbe("Сообщение", false, 3, 3))
        assertFalse(FieldText.needsProbe("Сообщение", false, 0, 4))
        assertFalse(FieldText.needsProbe("Сообщение", true, 0, 0), "подсказка показана системой — проба не нужна")
        assertFalse(FieldText.needsProbe("", false, 0, 0))
        assertFalse(FieldText.needsProbe(null, false, -1, -1))
    }
}
