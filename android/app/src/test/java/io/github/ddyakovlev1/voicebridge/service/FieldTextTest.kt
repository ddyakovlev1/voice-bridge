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
        assertTrue(FieldText.needsProbe("Сообщение", false, 0, 0, true))
        assertTrue(FieldText.needsProbe("Сообщение", false, -1, -1, true))
        assertFalse(FieldText.needsProbe("Сообщение", false, 3, 3, true))
        assertFalse(FieldText.needsProbe("Сообщение", false, 0, 4, true))
        assertFalse(FieldText.needsProbe("Сообщение", true, 0, 0, true), "подсказка показана системой — проба не нужна")
        assertFalse(FieldText.needsProbe("", false, 0, 0, true))
        assertFalse(FieldText.needsProbe(null, false, -1, -1, true))
    }

    @Test
    fun noProbeWhenTheFieldCannotSetTheSelection() {
        // поле, которое не умеет ставить курсор, отказало бы и с настоящим текстом: такой отказ ничего не значит
        assertFalse(FieldText.needsProbe("Привет", false, 0, 0, false))
        assertFalse(FieldText.needsProbe("Привет", false, -1, -1, false))
    }

    @Test
    fun aNonStandardFieldWithoutSelectionGetsTheTextAtTheRealCursor() {
        // чужое поле: не узнать, подсказка это или текст человека — вставка в место курсора, ничего не заменяя
        assertTrue(FieldText.pasteAtCursor("Привет", false, 0, 0, false, standardField = false))
        assertTrue(FieldText.pasteAtCursor("Сообщение", false, -1, -1, false, standardField = false))
        assertFalse(FieldText.pasteAtCursor("Привет", false, 0, 0, true, standardField = false), "умеет ставить курсор — решает проба")
        assertFalse(FieldText.pasteAtCursor("Привет", false, 3, 3, false, standardField = false), "курсор дальше начала — текст настоящий")
        assertFalse(FieldText.pasteAtCursor("Сообщение", true, -1, -1, false, standardField = false), "подсказка объявлена — поле пусто")
        assertFalse(FieldText.pasteAtCursor("", false, 0, 0, false, standardField = false))
        assertFalse(FieldText.pasteAtCursor(null, false, -1, -1, false, standardField = false))
    }

    @Test
    fun aStandardFieldWithoutSelectionHandsOutItsHint() {
        // TextView объявляет ACTION_SET_SELECTION только при непустом настоящем тексте: без него текст — подсказка
        assertFalse(FieldText.pasteAtCursor("Сообщение", false, -1, -1, false, standardField = true), "без буфера обмена")
        assertEquals("", FieldText.current("Сообщение", false, -1, -1, null, canSetSelection = false, standardField = true))
        assertEquals("", FieldText.current("Сообщение", false, 0, 0, null, canSetSelection = false, standardField = true))
        assertEquals("Привет", FieldText.current("Привет", false, 3, 3, null, canSetSelection = false, standardField = true))
        assertEquals("Привет", FieldText.current("Привет", false, 0, 0, Probe.Accepted, canSetSelection = true, standardField = true))
        assertEquals("Привет", FieldText.current("Привет", false, -1, -1, null, canSetSelection = false, standardField = false))
    }

    @Test
    fun standardFieldsAreTheAndroidWidgetFamily() {
        assertTrue(FieldText.isStandardField("android.widget.EditText", isEditable = true))
        assertTrue(FieldText.isStandardField("android.widget.TextView", isEditable = false))
        assertTrue(FieldText.isStandardField("android.widget.AutoCompleteTextView", isEditable = true))
        assertFalse(FieldText.isStandardField("android.widget.Button", isEditable = false))
        assertFalse(FieldText.isStandardField("android.view.View", isEditable = true))
        assertFalse(FieldText.isStandardField("org.example.CustomField", isEditable = true))
        assertFalse(FieldText.isStandardField(null, isEditable = true))
    }
}
