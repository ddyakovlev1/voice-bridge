package io.github.ddyakovlev1.voicebridge.service

import android.app.UiAutomation
import android.os.SystemClock
import androidx.test.platform.app.InstrumentationRegistry
import org.junit.Assert.assertTrue

/** Включение и выключение службы специальных возможностей командами `settings`, как в сквозном тесте. */
object ServiceHarness {
    const val SERVICE = "io.github.ddyakovlev1.voicebridge/io.github.ddyakovlev1.voicebridge.service.DictationService"
    private var previous: String? = null

    fun shell(command: String): String {
        val automation = InstrumentationRegistry.getInstrumentation()
            .getUiAutomation(UiAutomation.FLAG_DONT_SUPPRESS_ACCESSIBILITY_SERVICES)
        val pipe = automation.executeShellCommand(command)
        return android.os.ParcelFileDescriptor.AutoCloseInputStream(pipe).use { it.readBytes().toString(Charsets.UTF_8) }
    }

    fun enable() {
        previous = shell("settings get secure enabled_accessibility_services").trim()
        disable()
        shell("settings put secure enabled_accessibility_services $SERVICE")
        shell("settings put secure accessibility_enabled 1")
        waitFor(30_000) { DictationService.instance != null }
    }

    /** Служба заново: система отвязывает старую и привязывает новую; сохранённое `previous` не трогается. */
    fun reconnect() {
        disable()
        // служба могла выключиться сама (instance уже null): даём системе её отвязать до нового включения
        Thread.sleep(2_000)
        shell("settings put secure enabled_accessibility_services $SERVICE")
        shell("settings put secure accessibility_enabled 1")
        waitFor(30_000) { DictationService.instance != null }
    }

    fun disable() {
        shell("settings delete secure enabled_accessibility_services")
        waitFor(30_000) { DictationService.instance == null }
    }

    fun restore() {
        val before = previous.orEmpty()
        if (before.isEmpty() || before == "null") {
            shell("settings delete secure enabled_accessibility_services")
        } else {
            shell("settings put secure enabled_accessibility_services $before")
        }
    }

    fun waitFor(timeoutMs: Long, condition: () -> Boolean) {
        val end = SystemClock.uptimeMillis() + timeoutMs
        while (!condition() && SystemClock.uptimeMillis() < end) Thread.sleep(50)
        assertTrue("условие не наступило за $timeoutMs мс", condition())
    }
}
