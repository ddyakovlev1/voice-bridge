package io.github.ddyakovlev1.voicebridge.ui

import java.io.File
import kotlin.test.Test
import kotlin.test.assertEquals
import kotlin.test.assertTrue

class ThemeTest {
    @Test
    fun coreColorsMatchTheDesktopTokens() {
        // значения из src/theme/mod.rs программы для ПК, в виде ARGB
        assertEquals(0xFF0F0F10.toInt(), Theme.BG)
        assertEquals(0xFF1C1C1E.toInt(), Theme.SURFACE)
        assertEquals(0xFFF5F5F7.toInt(), Theme.INK)
        assertEquals(0xFFA1A1A6.toInt(), Theme.INK_2)
        assertEquals(0xFFFF7A1A.toInt(), Theme.ACCENT)
        assertEquals(0xFFFF6B61.toInt(), Theme.DANGER)
        assertEquals(0xFF3DD16A.toInt(), Theme.SUCCESS)
    }

    @Test
    fun translucentTokensKeepTheirAlpha() {
        assertEquals(0x8CFF7A1A.toInt(), Theme.FOCUS_RING)
        assertEquals(0x80000000.toInt(), Theme.SHADOW_COLOR)
        assertEquals(0x0FFFFFFF, Theme.SHADOW_RING)
    }

    @Test
    fun spacingRadiiAndDurations() {
        assertEquals(listOf(4, 8, 12, 16, 24, 32), listOf(
            Theme.SPACE_1, Theme.SPACE_2, Theme.SPACE_3, Theme.SPACE_4, Theme.SPACE_6, Theme.SPACE_8,
        ))
        assertEquals(listOf(6, 10, 14, 20), listOf(Theme.RADIUS_SM, Theme.RADIUS_MD, Theme.RADIUS_LG, Theme.RADIUS_XL))
        assertEquals(320L, Theme.DURATION_APPEAR)
        assertEquals(750L, Theme.DURATION_SPIN)
        assertEquals(150L, Theme.DURATION_CHECK)
    }

    @Test
    fun levelBarsLikeTheDesktopIndicator() {
        assertEquals(8, Theme.BARS)
        assertEquals(3, Theme.BAR_MIN_HEIGHT)
        assertEquals(24, Theme.BAR_MAX_HEIGHT)
    }

    @Test
    fun rippleAndPressTokensMatchTheSpec() {
        assertEquals(600L, Theme.RIPPLE_PERIOD_MS)
        assertEquals(1400L, Theme.RIPPLE_LIFE_MS)
        assertEquals(0.2f, Theme.RIPPLE_GROW)
        assertEquals(0.92f, Theme.PRESS_SCALE)
        assertEquals(90L, Theme.DURATION_PRESS)
        assertEquals(1.03f, Theme.BREATH_SCALE)
        assertEquals(1600L, Theme.BREATH_PERIOD_MS)
    }

    @Test
    fun hexColorsLiveOnlyInThemeKt() {
        val hex = Regex("#[0-9a-fA-F]{6}\\b|#[0-9a-fA-F]{8}\\b|0x[0-9a-fA-F]{8}", RegexOption.IGNORE_CASE)
        val root = File("src/main")
        assertTrue(root.isDirectory, "тест запускается из каталога модуля app")
        // цвета значка приложения Android обязан хранить в XML-ресурсах; их сверяет тест ниже
        val launcherColors = File("src/main/res/values/colors.xml").canonicalFile
        val offenders = root.walkTopDown()
            .filter { it.isFile && it.extension in setOf("kt", "xml", "java") && it.name != "Theme.kt" }
            .filter { it.canonicalFile != launcherColors }
            .filter { hex.containsMatchIn(it.readText()) }
            .map { it.path }
            .toList()
        assertEquals(emptyList(), offenders, "hex-цвета только в Theme.kt и colors.xml значка")
    }

    @Test
    fun launcherIconColorsMatchDesktopTokens() {
        val text = File("src/main/res/values/colors.xml").readText()
        fun color(name: String): Int {
            val match = Regex("""<color name="$name">#([0-9a-fA-F]{6})</color>""").find(text)
                ?: throw AssertionError("нет цвета $name в colors.xml")
            return ("FF" + match.groupValues[1]).toLong(16).toInt()
        }
        assertEquals(Theme.SURFACE_2, color("launcher_background"))
        assertEquals(Theme.ACCENT, color("launcher_glyph"))
    }
}
