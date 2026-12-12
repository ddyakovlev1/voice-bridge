package io.github.ddyakovlev1.voicebridge.service

import org.junit.Assert.assertEquals
import org.junit.Test

class TextComposerTest {
    @Test
    fun insertsAtTheCursorWithoutErasingTheRest() {
        val result = TextComposer.compose("Hello world", 5, 5, ", dear")
        assertEquals("Hello, dear world", result.text)
        assertEquals(11, result.cursor)
    }

    @Test
    fun replacesTheSelection() {
        val result = TextComposer.compose("abcdef", 1, 4, "X ")
        assertEquals("aX ef", result.text)
        assertEquals(3, result.cursor)
    }

    @Test
    fun reversedSelectionBoundsAreSwapped() {
        val result = TextComposer.compose("abcdef", 4, 1, "X")
        assertEquals("aXef", result.text)
        assertEquals(2, result.cursor)
    }

    @Test
    fun noCursorMeansTheEnd() {
        val result = TextComposer.compose("abc", -1, -1, "d")
        assertEquals("abcd", result.text)
        assertEquals(4, result.cursor)
    }

    @Test
    fun emptyFieldOrHintTakesTheTextAlone() {
        val result = TextComposer.compose("", 0, 0, "Привет. ")
        assertEquals("Привет. ", result.text)
        assertEquals(8, result.cursor)
    }
}
