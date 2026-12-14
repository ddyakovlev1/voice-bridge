package io.github.ddyakovlev1.voicebridge.dictation

import kotlin.test.Test
import kotlin.test.assertEquals

class HapticPlanTest {
    // значения id — из документации VibrationEffect: PRIMITIVE_CLICK = 1, PRIMITIVE_TICK = 7,
    // EFFECT_TICK = 2, EFFECT_HEAVY_CLICK = 5

    @Test
    fun api30WithPrimitivesPressIsAFullClickAndReleaseALightTick() {
        assertEquals(
            HapticSpec.Primitive(1, 1.0f),
            HapticPlan.choose(HapticKind.Press, sdk = 30, primitivesSupported = true, amplitudeControl = true),
        )
        assertEquals(
            HapticSpec.Primitive(7, 0.6f),
            HapticPlan.choose(HapticKind.Release, sdk = 35, primitivesSupported = true, amplitudeControl = false),
        )
    }

    @Test
    fun api29UsesPredefinedEffects() {
        assertEquals(
            HapticSpec.Predefined(5),
            HapticPlan.choose(HapticKind.Press, sdk = 29, primitivesSupported = false, amplitudeControl = true),
        )
        assertEquals(
            HapticSpec.Predefined(2),
            HapticPlan.choose(HapticKind.Release, sdk = 29, primitivesSupported = false, amplitudeControl = true),
        )
    }

    @Test
    fun api30WithoutPrimitivesFallsBackToPredefined() {
        assertEquals(
            HapticSpec.Predefined(5),
            HapticPlan.choose(HapticKind.Press, sdk = 33, primitivesSupported = false, amplitudeControl = true),
        )
    }

    @Test
    fun api26to28UsesAShortPulse() {
        assertEquals(
            HapticSpec.OneShot(20, 255),
            HapticPlan.choose(HapticKind.Press, sdk = 28, primitivesSupported = false, amplitudeControl = true),
        )
        assertEquals(
            HapticSpec.OneShot(10, 255),
            HapticPlan.choose(HapticKind.Release, sdk = 26, primitivesSupported = false, amplitudeControl = true),
        )
    }

    @Test
    fun withoutAmplitudeControlThePulseUsesTheDefaultAmplitude() {
        assertEquals(
            HapticSpec.OneShot(20, -1),
            HapticPlan.choose(HapticKind.Press, sdk = 27, primitivesSupported = false, amplitudeControl = false),
        )
    }
}
