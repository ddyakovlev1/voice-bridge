package io.github.ddyakovlev1.voicebridge.service

import android.content.Context
import android.content.Intent
import androidx.test.core.app.ActivityScenario
import androidx.test.ext.junit.runners.AndroidJUnit4
import androidx.test.platform.app.InstrumentationRegistry
import io.github.ddyakovlev1.voicebridge.debug.TestFieldActivity
import io.github.ddyakovlev1.voicebridge.dictation.ButtonState
import org.junit.AfterClass
import org.junit.Assert.assertEquals
import org.junit.BeforeClass
import org.junit.Test
import org.junit.runner.RunWith

@RunWith(AndroidJUnit4::class)
class ServiceShutdownTest {
    companion object {
        @BeforeClass
        @JvmStatic
        fun enableService() = ServiceHarness.enable()

        @AfterClass
        @JvmStatic
        fun restoreServices() = ServiceHarness.restore()
    }

    @Test
    fun answersOfTheWorkerAfterShutdownChangeNothing() {
        val instrumentation = InstrumentationRegistry.getInstrumentation()
        val context: Context = instrumentation.targetContext
        val old = DictationService.instance ?: error("служба не включена")
        ActivityScenario.launch<TestFieldActivity>(Intent(context, TestFieldActivity::class.java)).use {
            ServiceHarness.waitFor(20_000) { old.buttonCenter() != null }
            ServiceHarness.disable()
            var after: ButtonState = ButtonState.Loading
            instrumentation.runOnMainSync {
                val before = old.buttonState
                old.onLoading() // запоздалый ответ нити, которая ещё дорабатывала
                after = old.buttonState
                assertEquals("старая служба не должна ничего рисовать", before, after)
            }
        }
    }
}
