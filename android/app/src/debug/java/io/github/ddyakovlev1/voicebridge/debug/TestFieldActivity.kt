package io.github.ddyakovlev1.voicebridge.debug

import android.app.Activity
import android.os.Bundle
import android.text.InputType
import android.widget.EditText
import android.widget.FrameLayout

/** Только отладка: экран с одним полем ввода для инструментальных тестов. */
class TestFieldActivity : Activity() {
    lateinit var field: EditText
        private set

    override fun onCreate(savedInstanceState: Bundle?) {
        super.onCreate(savedInstanceState)
        field = (if (intent.getBooleanExtra(EXTRA_HINT_AS_TEXT, false)) HintAsTextEditText(this) else EditText(this)).apply {
            inputType = if (intent.getBooleanExtra(EXTRA_PASSWORD, false)) {
                InputType.TYPE_CLASS_TEXT or InputType.TYPE_TEXT_VARIATION_PASSWORD
            } else {
                InputType.TYPE_CLASS_TEXT or InputType.TYPE_TEXT_FLAG_MULTI_LINE
            }
            contentDescription = "test-field"
            hint = "test field"
            // без экранной клавиатуры на эмуляторе поле всё равно получает фокус
            showSoftInputOnFocus = false
        }
        setContentView(FrameLayout(this).apply { addView(field) })
        field.requestFocus()
        // настоящий текст и место курсора в нём (по умолчанию — конец); после requestFocus, потому что
        // получение фокуса само уводит курсор в конец
        intent.getStringExtra(EXTRA_TEXT)?.let { initial ->
            field.setText(initial)
            val cursor = intent.getIntExtra(EXTRA_CURSOR, initial.length).coerceIn(0, initial.length)
            field.setSelection(cursor)
            field.post { field.setSelection(cursor) }
        }
    }

    companion object {
        /** `true` — поле пароля. */
        const val EXTRA_PASSWORD = "password"

        /** `true` — поле отдаёт подсказку «Сообщение» службе как текст, как в Telegram. */
        const val EXTRA_HINT_AS_TEXT = "hintAsText"

        /** Начальный настоящий текст поля. */
        const val EXTRA_TEXT = "text"

        /** Начальное место курсора в [EXTRA_TEXT]. */
        const val EXTRA_CURSOR = "cursor"
    }
}
