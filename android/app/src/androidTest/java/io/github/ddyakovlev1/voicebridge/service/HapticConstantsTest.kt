package io.github.ddyakovlev1.voicebridge.service

import android.os.Build
import android.os.VibrationEffect
import androidx.test.ext.junit.runners.AndroidJUnit4
import io.github.ddyakovlev1.voicebridge.dictation.HapticPlan
import org.junit.Assert.assertEquals
import org.junit.Test
import org.junit.runner.RunWith

/** Числа в чистом [HapticPlan] совпадают с константами `VibrationEffect` этой версии Android. */
@RunWith(AndroidJUnit4::class)
class HapticConstantsTest {
    @Test
    fun planConstantsMatchTheSdk() {
        assertEquals(VibrationEffect.DEFAULT_AMPLITUDE, HapticPlan.DEFAULT_AMPLITUDE)
        if (Build.VERSION.SDK_INT >= 29) {
            assertEquals(VibrationEffect.EFFECT_TICK, HapticPlan.EFFECT_TICK)
            assertEquals(VibrationEffect.EFFECT_HEAVY_CLICK, HapticPlan.EFFECT_HEAVY_CLICK)
        }
        if (Build.VERSION.SDK_INT >= 30) {
            assertEquals(VibrationEffect.Composition.PRIMITIVE_CLICK, HapticPlan.PRIMITIVE_CLICK)
            assertEquals(VibrationEffect.Composition.PRIMITIVE_TICK, HapticPlan.PRIMITIVE_TICK)
        }
    }
}
