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
        field = EditText(this).apply {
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
    }

    companion object {
        /** `true` — поле пароля. */
        const val EXTRA_PASSWORD = "password"
    }
}
