package io.github.ddyakovlev1.voicebridge

import io.github.ddyakovlev1.voicebridge.dictation.InsertMode
import io.github.ddyakovlev1.voicebridge.lang.Language
import kotlin.test.Test
import kotlin.test.assertEquals
import kotlin.test.assertTrue

class SettingsTest {
    @Test
    fun defaultsAfterInstall() {
        val s = Settings(MemoryStore())
        assertEquals(InsertMode.CONFIRM, s.insertMode)
        assertEquals(Language.RU, s.language)
        assertTrue(s.unloadIdle)
        assertEquals(false, s.vibrateOnPress)
    }

    @Test
    fun valuesSurviveNewSettingsOverSameStore() {
        val store = MemoryStore()
        val s = Settings(store)
        s.insertMode = InsertMode.DIRECT
        s.language = Language.EN
        s.unloadIdle = false
        s.vibrateOnPress = true
        val again = Settings(store)
        assertEquals(InsertMode.DIRECT, again.insertMode)
        assertEquals(Language.EN, again.language)
        assertEquals(false, again.unloadIdle)
        assertEquals(true, again.vibrateOnPress)
    }

    @Test
    fun unknownStoredValueFallsBackToDefault() {
        val store = MemoryStore()
        store.putString("insertMode", "SOMETHING")
        store.putString("language", "")
        val s = Settings(store)
        assertEquals(InsertMode.CONFIRM, s.insertMode)
        assertEquals(Language.RU, s.language)
    }
}
