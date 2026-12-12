package io.github.ddyakovlev1.voicebridge

/** Хранилище в памяти вместо SharedPreferences для JVM-тестов. */
class MemoryStore : KeyValueStore {
    private val map = HashMap<String, Any>()

    override fun contains(key: String) = map.containsKey(key)

    override fun getString(key: String) = map[key] as? String

    override fun getBoolean(key: String, default: Boolean) = map[key] as? Boolean ?: default

    override fun getInt(key: String, default: Int) = map[key] as? Int ?: default

    override fun putString(key: String, value: String) {
        map[key] = value
    }

    override fun putBoolean(key: String, value: Boolean) {
        map[key] = value
    }

    override fun putInt(key: String, value: Int) {
        map[key] = value
    }
}
