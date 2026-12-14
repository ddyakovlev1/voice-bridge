package io.github.ddyakovlev1.voicebridge.ui

/**
 * Токены оформления программы для ПК (Apricot · Black Oranje, только тёмная тема) —
 * единственное место с hex-цветами. Цвета — ARGB, как их ждёт Android.
 */
object Theme {
    const val BG = 0xFF0F0F10.toInt()
    const val SURFACE = 0xFF1C1C1E.toInt()
    const val SURFACE_2 = 0xFF2C2C2E.toInt()
    const val SURFACE_3 = 0xFF3A3A3C.toInt()
    const val LINE = 0xFF38383A.toInt()
    const val CONTROL_BORDER = 0xFF8A8A8E.toInt()
    const val TRACK_OFF = 0xFF48484C.toInt()
    const val KNOB = 0xFFFFFFFF.toInt()
    const val INK = 0xFFF5F5F7.toInt()
    const val INK_2 = 0xFFA1A1A6.toInt()
    const val INK_3 = 0xFF8A8A8E.toInt()
    const val ACCENT = 0xFFFF7A1A.toInt()
    const val ACCENT_HOVER = 0xFFFF8C3A.toInt()
    const val ACCENT_FILL = 0xFFC4500A.toInt()
    const val ACCENT_FILL_HOVER = 0xFFA8420A.toInt()
    const val ON_ACCENT = 0xFFFFFFFF.toInt()
    const val ACCENT_TEXT = 0xFFFF9A4D.toInt()
    const val ACCENT_SOFT = 0xFF3A2414.toInt()
    const val FOCUS_RING = 0x8CFF7A1A.toInt() // rgba(255,122,26, 140/255)
    const val DANGER = 0xFFFF6B61.toInt()
    const val SUCCESS = 0xFF3DD16A.toInt()
    const val WARNING = 0xFFFFCC33.toInt()
    const val SHADOW_COLOR = 0x80000000.toInt()
    const val SHADOW_RING = 0x0FFFFFFF

    // отступы и радиусы, dp
    const val SPACE_1 = 4
    const val SPACE_2 = 8
    const val SPACE_3 = 12
    const val SPACE_4 = 16
    const val SPACE_6 = 24
    const val SPACE_8 = 32
    const val RADIUS_SM = 6
    const val RADIUS_MD = 10
    const val RADIUS_LG = 14
    const val RADIUS_XL = 20
    const val BUTTON_RADIUS = 16 // угол плавающей кнопки диктовки

    // анимации, мс
    const val DURATION_HOVER = 140L
    const val DURATION_CHECK = 150L
    const val DURATION_TRACK = 200L
    const val DURATION_SWITCH = 220L
    const val DURATION_APPEAR = 320L
    const val DURATION_FLIP = 380L
    const val DURATION_SPIN = 750L

    // волны, проседание и дыхание плавающей кнопки
    const val RIPPLE_PERIOD_MS = 600L // новое кольцо
    const val RIPPLE_LIFE_MS = 1400L // жизнь кольца
    const val RIPPLE_GROW = 0.2f // до +20 % стороны кнопки
    const val RIPPLE_STROKE_DP = 1.5f
    const val PRESS_SCALE = 0.92f // кнопка под пальцем
    const val DURATION_PRESS = 90L // проседание
    const val DURATION_RELEASE = 260L // пружина обратно
    const val RELEASE_OVERSHOOT = 3.5f // сила «перелёта» пружины
    const val BREATH_SCALE = 1.03f // дыхание при загрузке и распознавании
    const val BREATH_PERIOD_MS = 1600L
    const val DURATION_BREATH_FADE = 220L // дыхание проявляется и затихает плавно

    // кривые cubic-bezier (x1, y1, x2, y2)
    val EASE_OUT = floatArrayOf(0.5f, 1f, 0.89f, 1f)
    val EASE_IN_OUT = floatArrayOf(0.65f, 0f, 0.35f, 1f)
    val EASE_SWITCH = floatArrayOf(0.3f, 0.7f, 0.4f, 1f)

    // столбики громкости, как в индикаторе ПК (dp)
    const val BARS = 8
    const val BAR_WIDTH = 3
    const val BAR_GAP = 3
    const val BAR_MIN_HEIGHT = 3
    const val BAR_MAX_HEIGHT = 24
    const val ICON_SIZE = 20
    const val TEXT_SIZE_CALLOUT = 13
    const val TEXT_SIZE_CAPTION = 12
}
