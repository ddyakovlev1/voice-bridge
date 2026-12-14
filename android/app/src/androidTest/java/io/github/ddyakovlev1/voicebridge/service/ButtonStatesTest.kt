package io.github.ddyakovlev1.voicebridge.service

import android.content.Context
import android.content.Intent
import androidx.test.core.app.ActivityScenario
import androidx.test.ext.junit.runners.AndroidJUnit4
import androidx.test.platform.app.InstrumentationRegistry
import io.github.ddyakovlev1.voicebridge.PreferencesStore
import io.github.ddyakovlev1.voicebridge.Settings
import io.github.ddyakovlev1.voicebridge.audio.StartResult
import io.github.ddyakovlev1.voicebridge.debug.TestFieldActivity
import io.github.ddyakovlev1.voicebridge.dictation.ButtonState
import io.github.ddyakovlev1.voicebridge.dictation.Command
import io.github.ddyakovlev1.voicebridge.dictation.InsertMode
import io.github.ddyakovlev1.voicebridge.lang.Language
import org.junit.After
import org.junit.AfterClass
import org.junit.Assert.assertEquals
import org.junit.Assert.assertTrue
import org.junit.Before
import org.junit.BeforeClass
import org.junit.Test
import org.junit.runner.RunWith

/**
 * Что кнопка показывает после каждого исхода записи. Записи подаются через `dictateSamples`,
 * ответ машины исполняется службой на главной нити; состояние читается после возврата.
 */
@RunWith(AndroidJUnit4::class)
class ButtonStatesTest {
    private val instrumentation = InstrumentationRegistry.getInstrumentation()
    private val context: Context = instrumentation.targetContext
    private val settings = Settings(PreferencesStore(context.getSharedPreferences(PreferencesStore.FILE_NAME, Context.MODE_PRIVATE)))
    private var scenario: ActivityScenario<TestFieldActivity>? = null

    companion object {
        @BeforeClass
        @JvmStatic
        fun enableService() = ServiceHarness.enable()

        @AfterClass
        @JvmStatic
        fun restoreServices() = ServiceHarness.restore()
    }

    @Before
    fun openField() {
        settings.insertMode = InsertMode.DIRECT
        settings.language = Language.RU
        scenario = ActivityScenario.launch(Intent(context, TestFieldActivity::class.java))
        ServiceHarness.waitFor(20_000) { service().buttonCenter() != null }
        // ждущие сообщения прошлого теста не должны мешать
        ServiceHarness.waitFor(5_000) { service().buttonState is ButtonState.Idle }
    }

    @After
    fun closeField() {
        scenario?.close()
    }

    private fun service(): DictationService = DictationService.instance ?: error("служба не включена")

    private fun onMain(block: () -> Unit) = instrumentation.runOnMainSync(block)

    private fun stateAfter(block: () -> Unit): ButtonState {
        var result: ButtonState = ButtonState.Idle
        onMain {
            block()
            result = service().buttonState
        }
        return result
    }

    @Test
    fun aSilentRecordingLeavesTheButtonIdle() {
        val state = stateAfter { service().dictateSamples(FloatArray(16000) { 0.0001f }) }
        assertEquals(ButtonState.Idle, state)
    }

    @Test
    fun aTooShortRecordingLeavesTheButtonIdle() {
        val state = stateAfter { service().dictateSamples(FloatArray(800) { 0.5f }) }
        assertEquals(ButtonState.Idle, state)
    }

    @Test
    fun aMicrophoneThatGivesOnlyZerosSaysSo() {
        val state = stateAfter { service().dictateSamples(FloatArray(16000)) }
        assertTrue("ожидалось сообщение, а не $state", state is ButtonState.Message)
        state as ButtonState.Message
        assertTrue(state.isError)
        assertEquals("Микрофон не слышит", state.text)
    }

    @Test
    fun aMicrophoneThatDiedBeforeTheReleaseSaysSoInsteadOfRecognizing() {
        val state = stateAfter { service().dictateSamples(FloatArray(16000) { 0.3f }, micFailed = true) }
        assertTrue("ожидалось сообщение, а не $state", state is ButtonState.Message)
        state as ButtonState.Message
        assertTrue(state.isError)
        assertEquals("Микрофон перестал записывать", state.text)
    }

    @Test
    fun noPermissionKeepsItsMessageOnTheButton() {
        val state = stateAfter { service().dictateSamples(FloatArray(16000) { 0.3f }, StartResult.NoPermission) }
        assertTrue("ожидалось сообщение, а не $state", state is ButtonState.Message)
        state as ButtonState.Message
        assertTrue(state.isError)
        assertTrue(state.text, state.text.startsWith("Нет доступа к микрофону"))
    }

    @Test
    fun theCopiedNoticeSurvivesTheIdleThatFollowsIt() {
        // вставка в чужое поле: буфер обмена, затем машина шлёт Render(Idle)
        val state = stateAfter {
            service().runCommandsForTest(listOf(Command.Insert(null, "текст"), Command.Render(ButtonState.Idle)))
        }
        assertTrue("ожидалось сообщение, а не $state", state is ButtonState.Message)
        state as ButtonState.Message
        assertEquals("Скопировано, вставьте вручную", state.text)
    }
}
