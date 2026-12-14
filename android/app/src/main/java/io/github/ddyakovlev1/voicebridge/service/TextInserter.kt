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

/** Итог пробы курсора: приняло ли поле выделение за концом отданного текста. */
enum class Probe { Accepted, Refused }

/**
 * Какой текст поля считать настоящим. Некоторые приложения (Telegram) отдают подсказку как `text`
 * и не говорят, что это подсказка; верить `hintText` нельзя, поэтому спрашиваем само поле —
 * пробой курсора (см. [TextInserter]).
 */
object FieldText {
    /** Нужна ли проба: текст есть, подсказка не объявлена, а курсор не дальше начала. */
    fun needsProbe(text: CharSequence?, isShowingHint: Boolean, selStart: Int, selEnd: Int): Boolean =
        !isShowingHint && !text.isNullOrEmpty() && selStart <= 0 && selEnd <= 0

    /**
     * Текст пуст, если система сказала, что показана подсказка, текста нет или проба курсора
     * отказала (у пустого поля нет места для курсора за отданным текстом). Иначе — текст как есть:
     * [probe] `null` — пробы не было (курсор дальше начала либо она не нужна).
     */
    fun current(text: CharSequence?, isShowingHint: Boolean, selStart: Int, selEnd: Int, probe: Probe?): String {
        if (isShowingHint) return ""
        val value = text?.toString().orEmpty()
        if (value.isEmpty()) return ""
        return if (probe == Probe.Refused) "" else value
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
        val selStart = node.textSelectionStart
        val selEnd = node.textSelectionEnd
        val fieldText = node.text
        val probe = if (FieldText.needsProbe(fieldText, node.isShowingHintText, selStart, selEnd)) {
            probeCursor(node, fieldText!!.length, selStart, selEnd)
        } else {
            null
        }
        val current = FieldText.current(fieldText, node.isShowingHintText, selStart, selEnd, probe)
        val composed = TextComposer.compose(current, selStart, selEnd, text)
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

    /**
     * Проба курсора: просим поставить курсор в конец отданного текста длиной [length]. Поле с
     * настоящим текстом согласится, пустое (текст — подсказка) откажет или курсор не встанет.
     * Настоящий текст — курсор возвращается на исходное место ([selStart]/[selEnd], −1 — в начало).
     */
    private fun probeCursor(node: AccessibilityNodeInfo, length: Int, selStart: Int, selEnd: Int): Probe {
        val moved = setSelection(node, length, length)
        node.refresh()
        val accepted = moved && node.textSelectionStart == length && node.textSelectionEnd == length
        if (accepted) setSelection(node, maxOf(selStart, 0), maxOf(selEnd, 0))
        return if (accepted) Probe.Accepted else Probe.Refused
    }

    private fun setSelection(node: AccessibilityNodeInfo, start: Int, end: Int): Boolean = node.performAction(
        AccessibilityNodeInfo.ACTION_SET_SELECTION,
        Bundle().apply {
            putInt(AccessibilityNodeInfo.ACTION_ARGUMENT_SELECTION_START_INT, start)
            putInt(AccessibilityNodeInfo.ACTION_ARGUMENT_SELECTION_END_INT, end)
        },
    )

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
