package io.github.ddyakovlev1.voicebridge.service

import android.app.UiAutomation
import android.content.Context
import android.content.Intent
import android.os.Bundle
import android.text.InputType
import android.view.accessibility.AccessibilityNodeInfo
import android.widget.EditText
import android.widget.FrameLayout
import androidx.test.core.app.ActivityScenario
import androidx.test.ext.junit.runners.AndroidJUnit4
import androidx.test.platform.app.InstrumentationRegistry
import io.github.ddyakovlev1.voicebridge.debug.TestFieldActivity
import org.junit.Assert.assertEquals
import org.junit.Assert.assertFalse
import org.junit.Assert.assertNotNull
import org.junit.Test
import org.junit.runner.RunWith

/**
 * Нестандартное поле, которое не умеет ставить курсор (`ACTION_SET_SELECTION` не объявлено и отклоняется), с
 * настоящим текстом и курсором в начале. Проба курсора здесь отказала бы и с настоящим текстом —
 * вставка не должна стирать текст человека.
 */
@RunWith(AndroidJUnit4::class)
class NoSelectionFieldTest {
    private val instrumentation = InstrumentationRegistry.getInstrumentation()
    private val context: Context = instrumentation.targetContext

    /** Стенд: чужое (не `android.widget`) поле, курсор службам не ставит, остальное — как у обычного. */
    private class NoSelectionEditText(context: Context) : EditText(context) {
        override fun getAccessibilityClassName(): CharSequence = "io.github.ddyakovlev1.voicebridge.test.CustomField"

        override fun onInitializeAccessibilityNodeInfo(info: AccessibilityNodeInfo) {
            super.onInitializeAccessibilityNodeInfo(info)
            info.removeAction(AccessibilityNodeInfo.AccessibilityAction.ACTION_SET_SELECTION)
        }

        override fun performAccessibilityAction(action: Int, arguments: Bundle?): Boolean =
            if (action == AccessibilityNodeInfo.ACTION_SET_SELECTION) false else super.performAccessibilityAction(action, arguments)
    }

    @Test
    fun realTextInAFieldThatCannotSetTheCursorIsNotErased() {
        ActivityScenario.launch<TestFieldActivity>(Intent(context, TestFieldActivity::class.java)).use { scenario ->
            lateinit var field: EditText
            scenario.onActivity { activity ->
                field = NoSelectionEditText(activity).apply {
                    inputType = InputType.TYPE_CLASS_TEXT or InputType.TYPE_TEXT_FLAG_MULTI_LINE
                    showSoftInputOnFocus = false
                    setText("Привет")
                }
                activity.setContentView(FrameLayout(activity).apply { addView(field) })
                field.requestFocus()
                field.setSelection(0)
            }
            val automation = instrumentation.getUiAutomation(UiAutomation.FLAG_DONT_SUPPRESS_ACCESSIBILITY_SERVICES)
            var node: AccessibilityNodeInfo? = null
            ServiceHarness.waitFor(10_000) {
                node = automation.rootInActiveWindow?.findFocus(AccessibilityNodeInfo.FOCUS_INPUT)
                node?.text?.toString() == "Привет" && node?.textSelectionStart == 0
            }
            assertNotNull(node)
            assertFalse(
                "стенд не должен объявлять ACTION_SET_SELECTION",
                node!!.actionList.any { it.id == AccessibilityNodeInfo.ACTION_SET_SELECTION },
            )
            val result = TextInserter.insert(context, node!!, "Слово ")
            var text = ""
            ServiceHarness.waitFor(5_000) {
                scenario.onActivity { text = field.text.toString() }
                text != "Привет"
            }
            assertEquals("текст человека остался, вставленное — у курсора ($result)", "Слово Привет", text)
        }
    }
}
