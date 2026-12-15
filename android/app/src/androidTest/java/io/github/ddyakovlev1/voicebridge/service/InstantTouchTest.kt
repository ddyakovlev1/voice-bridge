package io.github.ddyakovlev1.voicebridge.service

import android.content.Context
import android.content.Intent
import android.os.SystemClock
import android.view.MotionEvent
import androidx.test.core.app.ActivityScenario
import androidx.test.ext.junit.runners.AndroidJUnit4
import androidx.test.platform.app.InstrumentationRegistry
import io.github.ddyakovlev1.voicebridge.PreferencesStore
import io.github.ddyakovlev1.voicebridge.Settings
import io.github.ddyakovlev1.voicebridge.audio.StartResult
import io.github.ddyakovlev1.voicebridge.debug.TestFieldActivity
import io.github.ddyakovlev1.voicebridge.dictation.ButtonState
import io.github.ddyakovlev1.voicebridge.dictation.GestureController
import io.github.ddyakovlev1.voicebridge.dictation.Command
import io.github.ddyakovlev1.voicebridge.dictation.HapticKind
import io.github.ddyakovlev1.voicebridge.dictation.InsertMode
import io.github.ddyakovlev1.voicebridge.lang.Language
import org.junit.After
import org.junit.AfterClass
import org.junit.Assert.assertEquals
import org.junit.Assert.assertNotEquals
import org.junit.Assert.assertTrue
import org.junit.Before
import org.junit.BeforeClass
import org.junit.Test
import org.junit.runner.RunWith

/**
 * Касание кнопки, поданное в службу так, как его отдаёт окно кнопки: запись начинается на самом
 * `down` (а не через 300 мс), ранний сдвиг перетаскивает кнопку и выбрасывает начатую запись.
 * Микрофон не трогается: старт записи подменён, время — настоящее (прошедшее меньше окна в 250 мс).
 */
@RunWith(AndroidJUnit4::class)
class InstantTouchTest {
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
        ServiceHarness.waitFor(5_000) { service().buttonState is ButtonState.Idle }
        onMain { service().forceStartForTest(StartResult.Ok) }
    }

    @After
    fun closeField() {
        onMain {
            DictationService.instance?.forceStartForTest(null)
            DictationService.instance?.hooksForTest(null, null)
        }
        scenario?.close()
    }

    private fun service(): DictationService = DictationService.instance ?: error("служба не включена")

    private fun onMain(block: () -> Unit) = instrumentation.runOnMainSync(block)

    private fun event(action: Int, downTime: Long, x: Float, y: Float) =
        MotionEvent.obtain(downTime, SystemClock.uptimeMillis(), action, x, y, 0)

    @Test
    fun touchDownStartsRecordingAtOnceWithoutHoldDelay() {
        var afterDown: ButtonState = ButtonState.Idle
        var afterUp: ButtonState = ButtonState.Idle
        onMain {
            val c = service().buttonCenter()!!
            val t = SystemClock.uptimeMillis()
            service().touchForTest(event(MotionEvent.ACTION_DOWN, t, c.x.toFloat(), c.y.toFloat()))
            afterDown = service().buttonState // тут же, без ожидания 300 мс
            service().touchForTest(event(MotionEvent.ACTION_UP, t, c.x.toFloat(), c.y.toFloat()))
            afterUp = service().buttonState
        }
        assertTrue("после касания ожидалась запись, а не $afterDown", afterDown is ButtonState.Recording)
        // запись короче 300 мс выбрасывается без сообщения
        assertEquals(ButtonState.Idle, afterUp)
    }

    @Test
    fun recordingLooksAppearOnlyAfterTheDragWindow() {
        var shownAtDown: ButtonState? = null
        var t = 0L
        var c = android.graphics.Point()
        onMain {
            c = service().buttonCenter()!!
            t = SystemClock.uptimeMillis()
            service().touchForTest(event(MotionEvent.ACTION_DOWN, t, c.x.toFloat(), c.y.toFloat()))
            shownAtDown = service().shownStateForTest()
        }
        assertTrue("волны не должны появляться на касании: $shownAtDown", shownAtDown !is ButtonState.Recording)
        SystemClock.sleep(GestureController.DRAG_WINDOW_MS + 150)
        var shownLater: ButtonState? = null
        var state: ButtonState = ButtonState.Idle
        onMain {
            shownLater = service().shownStateForTest()
            state = service().buttonState
            service().touchForTest(event(MotionEvent.ACTION_CANCEL, t, c.x.toFloat(), c.y.toFloat()))
        }
        assertTrue("запись должна идти: $state", state is ButtonState.Recording)
        assertTrue("после окна запись видна: $shownLater", shownLater is ButtonState.Recording)
    }

    @Test
    fun earlyMoveDragsTheButtonAndThrowsTheRecordingAway() {
        var before = service().buttonCenter()!!
        var duringDrag: ButtonState = ButtonState.Idle
        var afterUp: ButtonState = ButtonState.Idle
        lateinit var moved: android.graphics.Point
        onMain {
            before = service().buttonCenter()!!
            val t = SystemClock.uptimeMillis()
            val x = before.x.toFloat()
            val y = before.y.toFloat()
            service().touchForTest(event(MotionEvent.ACTION_DOWN, t, x, y))
            service().touchForTest(event(MotionEvent.ACTION_MOVE, t, x - 90f, y))
            duringDrag = service().buttonState
            moved = service().buttonCenter()!!
            service().touchForTest(event(MotionEvent.ACTION_UP, t, x - 90f, y))
            afterUp = service().buttonState
        }
        assertNotEquals("кнопка должна переехать", before.x, moved.x)
        assertEquals(ButtonState.Idle, duringDrag)
        assertEquals(ButtonState.Idle, afterUp) // без сообщения и без распознавания
    }

    @Test
    fun onTheCheckmarkATouchDoesNotStartRecording() {
        var afterDown: ButtonState = ButtonState.Idle
        onMain {
            service().runCommandsForTest(listOf(Command.Render(ButtonState.Confirm("текст", Long.MAX_VALUE))))
            val c = service().buttonCenter()!!
            val t = SystemClock.uptimeMillis()
            service().touchForTest(event(MotionEvent.ACTION_DOWN, t, c.x.toFloat(), c.y.toFloat()))
            afterDown = service().buttonState
            service().touchForTest(event(MotionEvent.ACTION_UP, t, c.x.toFloat(), c.y.toFloat()))
        }
        assertTrue("на галочке касание не пишет сразу: $afterDown", afterDown is ButtonState.Confirm)
    }

    @Test
    fun theMicrophoneOpensAfterThePressIsShownNotInsideTheTouch() {
        var startedInsideTouch = false
        var startedAtAll = false
        var pressedWhenStarted = false
        val c = onMainResult { service().buttonCenter()!! }
        val t = SystemClock.uptimeMillis()
        onMain {
            service().hooksForTest(
                onStart = {
                    startedAtAll = true
                    pressedWhenStarted = service().buttonPressedForTest()
                },
                hapticLog = null,
            )
            service().touchForTest(event(MotionEvent.ACTION_DOWN, t, c.x.toFloat(), c.y.toFloat()))
            startedInsideTouch = startedAtAll
        }
        assertTrue("кнопка должна быть нажата сразу", onMainResult { service().buttonPressedForTest() })
        assertEquals("микрофон открылся прямо в касании, до кадра", false, startedInsideTouch)
        ServiceHarness.waitFor(2_000) { startedAtAll }
        assertTrue("кнопка проседает к моменту открытия микрофона", pressedWhenStarted)
        onMain { service().touchForTest(event(MotionEvent.ACTION_UP, t, c.x.toFloat(), c.y.toFloat())) }
    }

    @Test
    fun aReleaseBeforeTheMicrophoneOpenedNeverOpensIt() {
        var started = false
        onMain {
            service().hooksForTest({ started = true }, null)
            val c = service().buttonCenter()!!
            val t = SystemClock.uptimeMillis()
            service().touchForTest(event(MotionEvent.ACTION_DOWN, t, c.x.toFloat(), c.y.toFloat()))
            service().touchForTest(event(MotionEvent.ACTION_UP, t, c.x.toFloat(), c.y.toFloat()))
        }
        Thread.sleep(300)
        assertEquals(false, started)
        assertEquals(ButtonState.Idle, onMainResult { service().buttonState })
    }

    @Test
    fun aQuickTapGivesTheClickButNoReleaseTick() {
        val log = mutableListOf<HapticKind>()
        var started = false
        val c = onMainResult { service().buttonCenter()!! }
        val t = SystemClock.uptimeMillis()
        onMain {
            service().hooksForTest({ started = true }, log)
            service().touchForTest(event(MotionEvent.ACTION_DOWN, t, c.x.toFloat(), c.y.toFloat()))
        }
        ServiceHarness.waitFor(2_000) { started }
        onMain { service().touchForTest(event(MotionEvent.ACTION_UP, t, c.x.toFloat(), c.y.toFloat())) }
        assertEquals(listOf(HapticKind.Press), log.toList())
    }

    @Test
    fun theReleaseTickComesOnlyWhenTheRecordingGoesToRecognition() {
        val log = mutableListOf<HapticKind>()
        onMain {
            service().hooksForTest(null, log)
            service().dictateSamples(FloatArray(16000) { 0.0001f }) // тишина: выброшено
            service().dictateSamples(FloatArray(800) { 0.5f }) // слишком коротко: выброшено
        }
        assertEquals(emptyList<HapticKind>(), log.toList())
        onMain { service().dictateSamples(FloatArray(16000) { if (it % 2 == 0) 0.3f else -0.3f }) }
        assertEquals(listOf(HapticKind.Release), log.toList())
    }

    private fun <T> onMainResult(block: () -> T): T {
        var result: T? = null
        onMain { result = block() }
        @Suppress("UNCHECKED_CAST")
        return result as T
    }
}
