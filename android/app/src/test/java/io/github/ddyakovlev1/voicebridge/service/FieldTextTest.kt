package io.github.ddyakovlev1.voicebridge.service

import kotlin.test.Test
import kotlin.test.assertEquals

class FieldTextTest {
    @Test
    fun hintShownByTheSystemIsEmpty() {
        assertEquals("", FieldText.current("Сообщение", "Сообщение", true, 9, 9))
    }

    @Test
    fun hintHandedOutAsTextIsEmptyWhenCursorIsAtTheStart() {
        assertEquals("", FieldText.current("Сообщение", "Сообщение", false, 0, 0))
        assertEquals("", FieldText.current(" Сообщение ", "Сообщение", false, -1, -1))
    }

    @Test
    fun typedTextEqualToTheHintIsKeptWhenCursorIsAfterIt() {
        assertEquals("Сообщение", FieldText.current("Сообщение", "Сообщение", false, 9, 9))
    }

    @Test
    fun realTextDifferentFromTheHintIsKeptEvenWithCursorAtTheStart() {
        assertEquals("Привет", FieldText.current("Привет", "Сообщение", false, 0, 0))
        assertEquals("Привет", FieldText.current("Привет", "Сообщение", false, -1, -1))
    }

    @Test
    fun noHintMeansTheTextAsIs() {
        assertEquals("Привет", FieldText.current("Привет", null, false, 6, 6))
        assertEquals("", FieldText.current(null, null, false, -1, -1))
    }
}
