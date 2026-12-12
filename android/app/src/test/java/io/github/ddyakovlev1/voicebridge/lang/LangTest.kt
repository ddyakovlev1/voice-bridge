package io.github.ddyakovlev1.voicebridge.lang

import kotlin.test.AfterTest
import kotlin.test.Test
import kotlin.test.assertEquals

class LangTest {
    @AfterTest
    fun restore() {
        Lang.current = Language.RU
    }

    @Test
    fun russianIsTheDefault() {
        assertEquals(Language.RU, Lang.current)
        assertEquals("Привет", Lang.tr("Привет", "Hello"))
    }

    @Test
    fun englishPicksTheSecondText() {
        Lang.current = Language.EN
        assertEquals("Hello", Lang.tr("Привет", "Hello"))
    }

    @Test
    fun switchingBackReturnsRussian() {
        Lang.current = Language.EN
        Lang.current = Language.RU
        assertEquals("Привет", Lang.tr("Привет", "Hello"))
    }
}
