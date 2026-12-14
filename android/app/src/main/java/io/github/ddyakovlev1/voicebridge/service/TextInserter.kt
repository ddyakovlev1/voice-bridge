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
    /**
     * Нужна ли проба: текст есть, подсказка не объявлена, курсор не дальше начала и поле объявляет
     * `ACTION_SET_SELECTION` ([canSetSelection]). Поле, которое курсор ставить не умеет, откажет и с
     * настоящим текстом — такой отказ ничего не говорит, и пробы нет.
     */
    fun needsProbe(text: CharSequence?, isShowingHint: Boolean, selStart: Int, selEnd: Int, canSetSelection: Boolean): Boolean =
        canSetSelection && textAtStart(text, isShowingHint, selStart, selEnd)

    /**
     * Не узнать, подсказка это или текст человека: текст у начала, а нестандартное поле курсор ставить
     * не умеет. Тогда текст поля не заменяется вовсе — вставка в настоящее место курсора через буфер
     * обмена: подсказка в поле не попадёт, текст человека не сотрётся. Стандартное поле так не
     * вставляется: у него отсутствие `ACTION_SET_SELECTION` само говорит, что текст — подсказка.
     */
    fun pasteAtCursor(
        text: CharSequence?,
        isShowingHint: Boolean,
        selStart: Int,
        selEnd: Int,
        canSetSelection: Boolean,
        standardField: Boolean,
    ): Boolean = !standardField && !canSetSelection && textAtStart(text, isShowingHint, selStart, selEnd)

    /**
     * Поле семейства `android.widget` (Telegram и большинство приложений — подклассы `EditText`, их
     * узел так и называется). `TextView` объявляет `ACTION_SET_SELECTION` только при непустом
     * настоящем тексте (`TextView.onInitializeAccessibilityNodeInfoInternal`).
     */
    fun isStandardField(className: CharSequence?, isEditable: Boolean): Boolean {
        val name = className?.toString() ?: return false
        return name == "android.widget.EditText" || name == "android.widget.TextView" ||
            (isEditable && name.startsWith("android.widget."))
    }

    private fun textAtStart(text: CharSequence?, isShowingHint: Boolean, selStart: Int, selEnd: Int): Boolean =
        !isShowingHint && !text.isNullOrEmpty() && selStart <= 0 && selEnd <= 0

    /**
     * Текст пуст, если система сказала, что показана подсказка, текста нет или проба курсора
     * отказала (у пустого поля нет места для курсора за отданным текстом). Иначе — текст как есть:
     * [probe] `null` — пробы не было (курсор дальше начала либо она не нужна). Стандартное поле
     * ([standardField]) без `ACTION_SET_SELECTION` ([canSetSelection]) с текстом у начала — пусто:
     * это подсказка, отданная как текст.
     */
    fun current(
        text: CharSequence?,
        isShowingHint: Boolean,
        selStart: Int,
        selEnd: Int,
        probe: Probe?,
        canSetSelection: Boolean = true,
        standardField: Boolean = true,
    ): String {
        if (isShowingHint) return ""
        val value = text?.toString().orEmpty()
        if (value.isEmpty()) return ""
        if (standardField && !canSetSelection && textAtStart(text, isShowingHint, selStart, selEnd)) return ""
        return if (probe == Probe.Refused) "" else value
    }
}

/**
 * Вставка текста в поле чужого приложения. Порядок: `ACTION_SET_TEXT` с текстом, собранным из
 * текущего и выделения (подсказка поля считается пустым текстом), затем курсор за вставленным;
 * не вышло — буфер обмена и `ACTION_PASTE`; не вышло и это — только буфер обмена. Нестандартное
 * поле, где не узнать, подсказка в нём или текст ([FieldText.pasteAtCursor]), сразу идёт путём буфера.
 */
object TextInserter {
    fun insert(context: Context, node: AccessibilityNodeInfo, text: String): InsertResult {
        node.refresh()
        val selStart = node.textSelectionStart
        val selEnd = node.textSelectionEnd
        val fieldText = node.text
        val canSetSelection = node.actionList.any { it.id == AccessibilityNodeInfo.ACTION_SET_SELECTION }
        val standard = FieldText.isStandardField(node.className, node.isEditable)
        if (FieldText.pasteAtCursor(fieldText, node.isShowingHintText, selStart, selEnd, canSetSelection, standard)) {
            return paste(context, node, text)
        }
        val probe = if (FieldText.needsProbe(fieldText, node.isShowingHintText, selStart, selEnd, canSetSelection)) {
            probeCursor(node, fieldText!!.length, selStart, selEnd)
        } else {
            null
        }
        val current = FieldText.current(fieldText, node.isShowingHintText, selStart, selEnd, probe, canSetSelection, standard)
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
        return paste(context, node, text)
    }

    /** Буфер обмена и `ACTION_PASTE` в место курсора; не вставилось — текст остаётся в буфере. */
    private fun paste(context: Context, node: AccessibilityNodeInfo, text: String): InsertResult {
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
