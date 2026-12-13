package io.github.ddyakovlev1.voicebridge

import android.content.SharedPreferences
import io.github.ddyakovlev1.voicebridge.dictation.InsertMode
import io.github.ddyakovlev1.voicebridge.lang.Language

/** Узкое хранилище «ключ — значение»: в приложении над SharedPreferences, в тестах в памяти. */
interface KeyValueStore {
    fun contains(key: String): Boolean

    fun getString(key: String): String?

    fun getBoolean(key: String, default: Boolean): Boolean

    fun getInt(key: String, default: Int): Int

    fun putString(key: String, value: String)

    fun putBoolean(key: String, value: Boolean)

    fun putInt(key: String, value: Int)
}

/** Тонкий адаптер над SharedPreferences; записи применяются асинхронно (`apply`). */
class PreferencesStore(private val prefs: SharedPreferences) : KeyValueStore {
    override fun contains(key: String) = prefs.contains(key)

    override fun getString(key: String): String? = prefs.getString(key, null)

    override fun getBoolean(key: String, default: Boolean) = prefs.getBoolean(key, default)

    override fun getInt(key: String, default: Int) = prefs.getInt(key, default)

    override fun putString(key: String, value: String) = prefs.edit().putString(key, value).apply()

    override fun putBoolean(key: String, value: Boolean) = prefs.edit().putBoolean(key, value).apply()

    override fun putInt(key: String, value: Int) = prefs.edit().putInt(key, value).apply()

    companion object {
        const val FILE_NAME = "voice_bridge"
    }
}

/** Настройки приложения. Умолчания: с галочкой, русский, выгрузка модели в простое включена, вибрация выключена. */
class Settings(private val store: KeyValueStore) {
    var insertMode: InsertMode
        get() = store.getString(KEY_INSERT_MODE).toEnum(InsertMode.CONFIRM)
        set(value) = store.putString(KEY_INSERT_MODE, value.name)

    var language: Language
        get() = store.getString(KEY_LANGUAGE).toEnum(Language.RU)
        set(value) = store.putString(KEY_LANGUAGE, value.name)

    var unloadIdle: Boolean
        get() = store.getBoolean(KEY_UNLOAD_IDLE, true)
        set(value) = store.putBoolean(KEY_UNLOAD_IDLE, value)

    var vibrateOnPress: Boolean
        get() = store.getBoolean(KEY_VIBRATE_ON_PRESS, false)
        set(value) = store.putBoolean(KEY_VIBRATE_ON_PRESS, value)

    private inline fun <reified E : Enum<E>> String?.toEnum(default: E): E =
        enumValues<E>().firstOrNull { it.name == this } ?: default

    private companion object {
        const val KEY_INSERT_MODE = "insertMode"
        const val KEY_LANGUAGE = "language"
        const val KEY_UNLOAD_IDLE = "unloadIdle"
        const val KEY_VIBRATE_ON_PRESS = "vibrateOnPress"
    }
}
