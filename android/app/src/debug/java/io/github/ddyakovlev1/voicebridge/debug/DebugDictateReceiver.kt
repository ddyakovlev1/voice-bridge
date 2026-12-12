package io.github.ddyakovlev1.voicebridge.debug

import android.content.BroadcastReceiver
import android.content.Context
import android.content.Intent
import android.util.Log
import io.github.ddyakovlev1.voicebridge.service.DictationService
import java.io.File

/**
 * Только отладка: `adb shell am broadcast -a io.github.ddyakovlev1.voicebridge.debug.DICTATE
 * --es wav <путь>` подаёт wav вместо записи, как будто кнопку подержали и отпустили.
 * Кнопка должна быть на экране (курсор в поле), иначе ничего не произойдёт.
 */
class DebugDictateReceiver : BroadcastReceiver() {
    override fun onReceive(context: Context, intent: Intent) {
        val path = intent.getStringExtra("wav")
        val service = DictationService.instance
        if (path == null || service == null) {
            Log.w(TAG, "нет пути wav или служба не включена")
            return
        }
        try {
            service.dictateSamples(WavReader.read(File(path)))
        } catch (e: Exception) {
            Log.e(TAG, "не удалось подать $path", e)
        }
    }

    private companion object {
        const val TAG = "VoiceBridgeDebug"
    }
}
