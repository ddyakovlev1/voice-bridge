package io.github.ddyakovlev1.voicebridge.debug

import android.content.Context
import android.view.accessibility.AccessibilityNodeInfo
import android.widget.EditText

/**
 * Только отладка: поле, которое ведёт себя как в Telegram. Настоящий текст пуст, а службе
 * специальных возможностей поле отдаёт подсказку как обычный `text` — без `hintText` и с
 * `showingHintText = false`.
 */
class HintAsTextEditText(context: Context) : EditText(context) {
    override fun onInitializeAccessibilityNodeInfo(info: AccessibilityNodeInfo) {
        super.onInitializeAccessibilityNodeInfo(info)
        if (text.isNullOrEmpty()) {
            info.text = HINT
            info.hintText = null
            info.isShowingHintText = false
        }
    }

    companion object {
        const val HINT = "Сообщение"
    }
}
