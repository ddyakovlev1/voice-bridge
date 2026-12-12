package io.github.ddyakovlev1.voicebridge.service

import android.content.ClipDescription
import android.content.ClipboardManager
import android.content.Context
import android.content.Intent
import android.os.Build
import androidx.test.core.app.ActivityScenario
import androidx.test.ext.junit.runners.AndroidJUnit4
import androidx.test.platform.app.InstrumentationRegistry
import io.github.ddyakovlev1.voicebridge.debug.TestFieldActivity
import org.junit.Assert.assertNotNull
import org.junit.Assert.assertTrue
import org.junit.Assume.assumeTrue
import org.junit.Test
import org.junit.runner.RunWith

@RunWith(AndroidJUnit4::class)
class TextInserterTest {
    private val context: Context = InstrumentationRegistry.getInstrumentation().targetContext

    @Test
    fun dictatedTextInTheClipboardIsMarkedSensitive() {
        assumeTrue(Build.VERSION.SDK_INT >= 33)
        // читать буфер обмена может только приложение на переднем плане
        ActivityScenario.launch<TestFieldActivity>(Intent(context, TestFieldActivity::class.java)).use { scenario ->
            var copied = false
            var description: ClipDescription? = null
            scenario.onActivity {
                copied = TextInserter.copy(context, "личный текст")
                val clipboard = context.getSystemService(Context.CLIPBOARD_SERVICE) as ClipboardManager
                description = clipboard.primaryClipDescription
            }
            assertTrue(copied)
            assertNotNull("описание клипа должно читаться на переднем плане", description)
            assertTrue(
                "текст в буфере обмена должен быть помечен личным",
                description!!.extras?.getBoolean(ClipDescription.EXTRA_IS_SENSITIVE) == true,
            )
        }
    }
}
