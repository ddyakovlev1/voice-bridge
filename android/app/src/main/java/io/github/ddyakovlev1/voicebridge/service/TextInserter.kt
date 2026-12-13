package io.github.ddyakovlev1.voicebridge.service

import android.content.ClipData
import android.content.ClipDescription
import android.content.ClipboardManager
import android.content.Context
import android.os.Build
import android.os.Bundle
import android.os.PersistableBundle
import android.view.accessibility.AccessibilityNodeInfo

/** Чем кончилась вставка. */
enum class InsertResult {
    /** Текст поставлен в позицию курсора, курсор за ним. */
    Inserted,

    /** Поле не приняло правку, но приняло вставку из буфера обмена. */
    Pasted,

    /** Вставить не вышло, текст лежит в буфере обмена: вставить вручную. */
    Copied,

    /** Не вышло ничего, даже буфер обмена. */
    Failed,
}

/** Что получилось после замены выделения: новый текст поля и место курсора за вставленным. */
data class Composed(val text: String, val cursor: Int)

/** Чистая сборка нового текста поля; без Android, чтобы проверяться отдельно. */
object TextComposer {
    /**
     * [current] — текст поля, [selStart]/[selEnd] — выделение (минус один или вне текста —
     * курсор в конец). Выделенное заменяется, при обратном порядке границ они меняются местами.
     */
    fun compose(current: String, selStart: Int, selEnd: Int, insert: String): Composed {
        val valid = selStart in 0..current.length && selEnd in 0..current.length
        val from = if (valid) minOf(selStart, selEnd) else current.length
        val to = if (valid) maxOf(selStart, selEnd) else current.length
        return Composed(current.substring(0, from) + insert + current.substring(to), from + insert.length)
    }
}

/** Какой текст поля считать настоящим: подсказка, отданная службе как текст, — это пустое поле. */
object FieldText {
    /**
     * [hint] — подсказка поля (`hintText`). Текст пуст, если система сама сказала, что показана
     * подсказка, либо текст равен подсказке (без пробелов по краям) и курсор не дальше начала.
     * Набранное человеком слово, равное подсказке, оставляет курсор после себя — оно сохраняется.
     */
    fun current(text: CharSequence?, hint: CharSequence?, isShowingHint: Boolean, selStart: Int, selEnd: Int): String {
        if (isShowingHint) return ""
        val value = text?.toString().orEmpty()
        val hintValue = hint?.toString()?.trim()
        if (!hintValue.isNullOrEmpty() && value.trim() == hintValue && selStart <= 0 && selEnd <= 0) return ""
        return value
    }
}

/**
 * Вставка текста в поле чужого приложения. Порядок: `ACTION_SET_TEXT` с текстом, собранным из
 * текущего и выделения (подсказка поля считается пустым текстом), затем курсор за вставленным;
 * не вышло — буфер обмена и `ACTION_PASTE`; не вышло и это — только буфер обмена.
 */
object TextInserter {
    fun insert(context: Context, node: AccessibilityNodeInfo, text: String): InsertResult {
        node.refresh()
        val hint = node.hintText
        val current = FieldText.current(node.text, hint, node.isShowingHintText, node.textSelectionStart, node.textSelectionEnd)
        val composed = TextComposer.compose(current, node.textSelectionStart, node.textSelectionEnd, text)
        val set = node.performAction(
            AccessibilityNodeInfo.ACTION_SET_TEXT,
            Bundle().apply {
                putCharSequence(AccessibilityNodeInfo.ACTION_ARGUMENT_SET_TEXT_CHARSEQUENCE, composed.text)
            },
        )
        if (set) {
            node.performAction(
                AccessibilityNodeInfo.ACTION_SET_SELECTION,
                Bundle().apply {
                    putInt(AccessibilityNodeInfo.ACTION_ARGUMENT_SELECTION_START_INT, composed.cursor)
                    putInt(AccessibilityNodeInfo.ACTION_ARGUMENT_SELECTION_END_INT, composed.cursor)
                },
            )
            return InsertResult.Inserted
        }
        if (!copy(context, text)) return InsertResult.Failed
        return if (node.performAction(AccessibilityNodeInfo.ACTION_PASTE)) InsertResult.Pasted else InsertResult.Copied
    }

    /** Кладёт текст в буфер обмена; `false`, если система отказала. */
    fun copy(context: Context, text: String): Boolean = try {
        val clipboard = context.getSystemService(Context.CLIPBOARD_SERVICE) as ClipboardManager
        val clip = ClipData.newPlainText("Voice Bridge", text)
        if (Build.VERSION.SDK_INT >= 33) {
            // продиктованное — личное: система не показывает его в подсказке буфера обмена
            clip.description.extras = PersistableBundle().apply {
                putBoolean(ClipDescription.EXTRA_IS_SENSITIVE, true)
            }
        }
        clipboard.setPrimaryClip(clip)
        true
    } catch (e: RuntimeException) {
        false
    }
}
