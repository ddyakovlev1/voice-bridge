package io.github.ddyakovlev1.voicebridge.lang

enum class Language { RU, EN }

/** Язык интерфейса; все тексты — парами «русский, английский» на месте вызова. */
object Lang {
    @Volatile
    var current: Language = Language.RU

    fun tr(ru: String, en: String): String = if (current == Language.EN) en else ru
}
