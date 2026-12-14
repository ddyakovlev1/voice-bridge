package io.github.ddyakovlev1.voicebridge

import android.app.Instrumentation
import android.app.UiAutomation
import android.content.ClipData
import android.content.ClipboardManager
import android.content.Context
import android.content.Intent
import android.os.SystemClock
import androidx.test.core.app.ActivityScenario
import androidx.test.ext.junit.runners.AndroidJUnit4
import androidx.test.platform.app.InstrumentationRegistry
import io.github.ddyakovlev1.voicebridge.debug.TestFieldActivity
import io.github.ddyakovlev1.voicebridge.dictation.ButtonState
import io.github.ddyakovlev1.voicebridge.dictation.InsertMode
import io.github.ddyakovlev1.voicebridge.service.DictationService
import java.io.File
import org.junit.AfterClass
import org.junit.Assert.assertEquals
import org.junit.Assert.assertNotNull
import org.junit.Assert.assertNull
import org.junit.Assert.assertTrue
import org.junit.Before
import org.junit.BeforeClass
import org.junit.Test
import org.junit.runner.RunWith

/**
 * Весь путь на эмуляторе: служба специальных возможностей включена командами `settings`,
 * отладочный приёмник подаёт wav вместо записи, настоящая модель из APK (`ApkModelSource`)
 * распознаёт, текст чистится и попадает в поле `TestFieldActivity`.
 */
@RunWith(AndroidJUnit4::class)
class DictationEndToEndTest {
    private val instrumentation: Instrumentation = InstrumentationRegistry.getInstrumentation()
    private val context: Context = instrumentation.targetContext
    private val settings = Settings(PreferencesStore(context.getSharedPreferences(PreferencesStore.FILE_NAME, Context.MODE_PRIVATE)))

    companion object {
        private const val SERVICE = "io.github.ddyakovlev1.voicebridge/io.github.ddyakovlev1.voicebridge.service.DictationService"
        private const val EXPECTED = "Привет. Это проверка распознавания речи. "
        private var previousServices: String? = null

        private fun shell(command: String): String {
            val automation = InstrumentationRegistry.getInstrumentation()
                .getUiAutomation(UiAutomation.FLAG_DONT_SUPPRESS_ACCESSIBILITY_SERVICES)
            val pipe = automation.executeShellCommand(command)
            return android.os.ParcelFileDescriptor.AutoCloseInputStream(pipe).use { it.readBytes().toString(Charsets.UTF_8) }
        }

        @BeforeClass
        @JvmStatic
        fun enableService() {
            previousServices = shell("settings get secure enabled_accessibility_services").trim()
            // сброс, чтобы система заново связалась со службой, даже если запись уже стояла
            shell("settings delete secure enabled_accessibility_services")
            shell("settings put secure enabled_accessibility_services $SERVICE")
            shell("settings put secure accessibility_enabled 1")
            waitFor(30_000) { DictationService.instance != null }
        }

        @AfterClass
        @JvmStatic
        fun restoreServices() {
            val before = previousServices.orEmpty()
            if (before.isEmpty() || before == "null") {
                shell("settings delete secure enabled_accessibility_services")
            } else {
                shell("settings put secure enabled_accessibility_services $before")
            }
        }

        private fun waitFor(timeoutMs: Long, condition: () -> Boolean) {
            val end = SystemClock.uptimeMillis() + timeoutMs
            while (!condition() && SystemClock.uptimeMillis() < end) Thread.sleep(50)
            assertTrue("условие не наступило за $timeoutMs мс", condition())
        }
    }

    @Before
    fun clean() {
        settings.insertMode = InsertMode.DIRECT
        settings.language = io.github.ddyakovlev1.voicebridge.lang.Language.RU
    }

    private fun service(): DictationService = DictationService.instance ?: error("служба не включена")

    private fun wavPath(): String {
        val target = File(context.cacheDir, "privet-16k-mono.wav")
        instrumentation.context.assets.open("privet-16k-mono.wav").use { input ->
            target.outputStream().use { input.copyTo(it) }
        }
        return target.path
    }

    private fun dictate() {
        context.sendBroadcast(
            Intent("io.github.ddyakovlev1.voicebridge.debug.DICTATE")
                .setPackage(context.packageName)
                .putExtra("wav", wavPath()),
        )
    }

    private fun launch(password: Boolean = false): ActivityScenario<TestFieldActivity> =
        ActivityScenario.launch<TestFieldActivity>(
            Intent(context, TestFieldActivity::class.java)
                .putExtra(TestFieldActivity.EXTRA_PASSWORD, password)
                .addFlags(Intent.FLAG_ACTIVITY_NEW_TASK),
        )

    private fun fieldText(scenario: ActivityScenario<TestFieldActivity>): String {
        var text = ""
        scenario.onActivity { text = it.field.text.toString() }
        return text
    }

    @Test
    fun directModePutsTheRecognizedTextIntoTheField() {
        ActivityScenario.launch<TestFieldActivity>(Intent(context, TestFieldActivity::class.java)).use { scenario ->
            waitFor(20_000) { service().buttonCenter() != null }
            dictate()
            // первая загрузка модели на эмуляторе медленная
            waitFor(240_000) { fieldText(scenario).isNotEmpty() }
            assertEquals(EXPECTED, fieldText(scenario))
            assertTrue("после распознавания кнопка снова ждёт", service().buttonState is ButtonState.Idle)
        }
    }

    @Test
    fun confirmModeInsertsOnlyAfterTheCheckmarkIsTapped() {
        settings.insertMode = InsertMode.CONFIRM
        ActivityScenario.launch<TestFieldActivity>(Intent(context, TestFieldActivity::class.java)).use { scenario ->
            waitFor(20_000) { service().buttonCenter() != null }
            dictate()
            waitFor(240_000) { service().buttonState is ButtonState.Confirm }
            assertEquals("до нажатия на галочку поле пусто", "", fieldText(scenario))
            tap(service().buttonCenter()!!)
            waitFor(20_000) { fieldText(scenario).isNotEmpty() }
            assertEquals(EXPECTED, fieldText(scenario))
        }
    }

    private fun launchWith(configure: Intent.() -> Unit): ActivityScenario<TestFieldActivity> =
        ActivityScenario.launch<TestFieldActivity>(
            Intent(context, TestFieldActivity::class.java).addFlags(Intent.FLAG_ACTIVITY_NEW_TASK).apply(configure),
        )

    private fun selectionOf(scenario: ActivityScenario<TestFieldActivity>): Pair<Int, Int> {
        var selection = 0 to 0
        scenario.onActivity { selection = it.field.selectionStart to it.field.selectionEnd }
        return selection
    }

    /** Буфер обмена глазами приложения на переднем плане (читать его может только оно). */
    private fun clipboardText(scenario: ActivityScenario<TestFieldActivity>): String? {
        var text: String? = null
        scenario.onActivity {
            val clipboard = it.getSystemService(Context.CLIPBOARD_SERVICE) as ClipboardManager
            text = clipboard.primaryClip?.takeIf { clip -> clip.itemCount > 0 }?.getItemAt(0)?.text?.toString()
        }
        return text
    }

    private fun putClipboard(scenario: ActivityScenario<TestFieldActivity>, text: String) {
        scenario.onActivity {
            val clipboard = it.getSystemService(Context.CLIPBOARD_SERVICE) as ClipboardManager
            clipboard.setPrimaryClip(ClipData.newPlainText("test", text))
        }
    }

    /** Стенд представляется службе стандартным полем, как подкласс `EditText` в Telegram. */
    private fun assertStandFieldClass() {
        val automation = instrumentation.getUiAutomation(UiAutomation.FLAG_DONT_SUPPRESS_ACCESSIBILITY_SERVICES)
        var className: CharSequence? = null
        waitFor(10_000) {
            className = automation.rootInActiveWindow?.findFocus(android.view.accessibility.AccessibilityNodeInfo.FOCUS_INPUT)?.className
            className != null
        }
        assertEquals("android.widget.EditText", className?.toString())
    }

    @Test
    fun aFieldThatHandsOutItsHintAsTextGetsOnlyTheRecognizedTextInDirectMode() {
        launchWith { putExtra(TestFieldActivity.EXTRA_HINT_AS_TEXT, true) }.use { scenario ->
            waitFor(20_000) { service().buttonCenter() != null }
            assertStandFieldClass()
            putClipboard(scenario, "буфер человека")
            dictate()
            waitFor(240_000) { fieldText(scenario).isNotEmpty() }
            assertEquals(EXPECTED, fieldText(scenario))
            assertEquals("буфер обмена не тронут", "буфер человека", clipboardText(scenario))
        }
    }

    @Test
    fun aFieldThatHandsOutItsHintAsTextGetsOnlyTheRecognizedTextAfterTheCheckmark() {
        settings.insertMode = InsertMode.CONFIRM
        launchWith { putExtra(TestFieldActivity.EXTRA_HINT_AS_TEXT, true) }.use { scenario ->
            waitFor(20_000) { service().buttonCenter() != null }
            assertStandFieldClass()
            putClipboard(scenario, "буфер человека")
            dictate()
            waitFor(240_000) { service().buttonState is ButtonState.Confirm }
            assertEquals("", fieldText(scenario))
            tap(service().buttonCenter()!!)
            waitFor(20_000) { fieldText(scenario).isNotEmpty() }
            assertEquals(EXPECTED, fieldText(scenario))
            assertEquals("буфер обмена не тронут", "буфер человека", clipboardText(scenario))
        }
    }

    @Test
    fun realTextWithTheCursorAtTheStartIsKeptAndTheRecognizedTextGoesBeforeIt() {
        launchWith {
            putExtra(TestFieldActivity.EXTRA_TEXT, "Привет")
            putExtra(TestFieldActivity.EXTRA_CURSOR, 0)
        }.use { scenario ->
            waitFor(20_000) { service().buttonCenter() != null }
            dictate()
            waitFor(240_000) { fieldText(scenario) != "Привет" }
            assertEquals(EXPECTED + "Привет", fieldText(scenario))
            assertEquals("курсор за вставленным", EXPECTED.length to EXPECTED.length, selectionOf(scenario))
        }
    }

    @Test
    fun aRealWordEqualToTheHintIsNotErasedWhenTheCursorIsAtTheStart() {
        launchWith {
            putExtra(TestFieldActivity.EXTRA_TEXT, "Сообщение")
            putExtra(TestFieldActivity.EXTRA_CURSOR, 0)
        }.use { scenario ->
            waitFor(20_000) { service().buttonCenter() != null }
            dictate()
            waitFor(240_000) { fieldText(scenario) != "Сообщение" }
            assertEquals(EXPECTED + "Сообщение", fieldText(scenario))
        }
    }

    @Test
    fun noButtonInAPasswordField() {
        launch(password = true).use {
            Thread.sleep(3000)
            assertNull(service().buttonCenter())
        }
    }

    @Test
    fun theButtonGoesAwayWhenTheFieldIsGone() {
        val scenario = launch()
        waitFor(20_000) { service().buttonCenter() != null }
        scenario.close()
        waitFor(10_000) { service().buttonCenter() == null }
        assertNotNull(service())
    }

    /** Касание тем же путём, что `adb shell input tap`. */
    private fun tap(point: android.graphics.Point) {
        shell("input tap ${point.x} ${point.y}")
    }
}
