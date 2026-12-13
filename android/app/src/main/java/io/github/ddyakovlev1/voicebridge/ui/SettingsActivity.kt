package io.github.ddyakovlev1.voicebridge.ui

import android.Manifest
import android.app.Activity
import android.content.ComponentName
import android.content.Context
import android.content.Intent
import android.content.pm.PackageManager
import android.content.res.ColorStateList
import android.graphics.Color
import android.graphics.Typeface
import android.graphics.drawable.GradientDrawable
import android.net.Uri
import android.os.Build
import android.os.Bundle
import android.provider.Settings as AndroidSettings
import android.text.InputType
import android.util.TypedValue
import android.view.Gravity
import android.view.View
import android.view.ViewGroup
import android.widget.Button
import android.widget.CompoundButton
import android.widget.EditText
import android.widget.LinearLayout
import android.widget.RadioButton
import android.widget.RadioGroup
import android.widget.ScrollView
import android.widget.Switch
import android.widget.TextView
import io.github.ddyakovlev1.voicebridge.PreferencesStore
import io.github.ddyakovlev1.voicebridge.Settings
import io.github.ddyakovlev1.voicebridge.dictation.InsertMode
import io.github.ddyakovlev1.voicebridge.lang.Lang
import io.github.ddyakovlev1.voicebridge.lang.Language
import io.github.ddyakovlev1.voicebridge.service.DictationService

/**
 * Экран настроек: шаги разрешений со статусом, режим вставки, язык, выгрузка модели в простое
 * и поле пробной диктовки. Всё рисуется в коде; цвета — из [Theme], тексты — через [Lang.tr].
 */
class SettingsActivity : Activity() {
    private lateinit var settings: Settings
    private lateinit var micStatus: TextView
    private lateinit var micButton: Button
    private lateinit var serviceStatus: TextView
    private lateinit var serviceButton: Button

    override fun onCreate(savedInstanceState: Bundle?) {
        super.onCreate(savedInstanceState)
        settings = Settings(PreferencesStore(getSharedPreferences(PreferencesStore.FILE_NAME, Context.MODE_PRIVATE)))
        Lang.current = settings.language
        setContentView(buildContent())
        refreshStatus()
    }

    override fun onResume() {
        super.onResume()
        refreshStatus()
    }

    @Deprecated("Deprecated in Java")
    override fun onRequestPermissionsResult(requestCode: Int, permissions: Array<out String>, grantResults: IntArray) {
        super.onRequestPermissionsResult(requestCode, permissions, grantResults)
        refreshStatus()
    }

    // ---- состояние ----------------------------------------------------------------------

    private fun micGranted() = checkSelfPermission(Manifest.permission.RECORD_AUDIO) == PackageManager.PERMISSION_GRANTED

    private fun serviceEnabled(): Boolean {
        val enabled = AndroidSettings.Secure.getString(contentResolver, AndroidSettings.Secure.ENABLED_ACCESSIBILITY_SERVICES)
            ?: return false
        val mine = ComponentName(this, DictationService::class.java)
        return enabled.split(':').any { ComponentName.unflattenFromString(it) == mine }
    }

    private fun refreshStatus() {
        showStatus(micStatus, micButton, micGranted())
        showStatus(serviceStatus, serviceButton, serviceEnabled())
    }

    private fun showStatus(status: TextView, button: Button, on: Boolean) {
        status.text = if (on) Lang.tr("включено", "on") else Lang.tr("выключено", "off")
        status.setTextColor(if (on) Theme.SUCCESS else Theme.WARNING)
        button.text = if (on) Lang.tr("Настроить", "Open settings") else Lang.tr("Включить", "Turn on")
    }

    private fun onMicClicked() {
        // после двух отказов система больше не показывает запрос: ведём в параметры приложения
        if (!micGranted() && shouldShowRequestPermissionRationale(Manifest.permission.RECORD_AUDIO).not() &&
            getSharedPreferences(PreferencesStore.FILE_NAME, Context.MODE_PRIVATE).getBoolean(KEY_ASKED_MIC, false)
        ) {
            openAppDetails()
            return
        }
        if (micGranted()) {
            openAppDetails()
            return
        }
        getSharedPreferences(PreferencesStore.FILE_NAME, Context.MODE_PRIVATE).edit().putBoolean(KEY_ASKED_MIC, true).apply()
        requestPermissions(arrayOf(Manifest.permission.RECORD_AUDIO), REQUEST_MIC)
    }

    private fun openAppDetails() {
        startActivity(
            Intent(AndroidSettings.ACTION_APPLICATION_DETAILS_SETTINGS, Uri.parse("package:$packageName"))
                .addFlags(Intent.FLAG_ACTIVITY_NEW_TASK),
        )
    }

    private fun openAccessibility() {
        startActivity(Intent(AndroidSettings.ACTION_ACCESSIBILITY_SETTINGS).addFlags(Intent.FLAG_ACTIVITY_NEW_TASK))
    }

    // ---- вёрстка ------------------------------------------------------------------------

    private fun buildContent(): View {
        val column = LinearLayout(this).apply {
            orientation = LinearLayout.VERTICAL
            setPadding(dp(Theme.SPACE_4), dp(Theme.SPACE_4), dp(Theme.SPACE_4), dp(Theme.SPACE_8))
        }
        column.addView(title("Voice Bridge"))
        column.addView(
            body(
                Lang.tr(
                    "Держите кнопку над полем ввода и говорите — текст вставится туда, где курсор. Распознавание идёт на телефоне, без интернета.",
                    "Hold the button above a text field and speak: the text lands at the cursor. Recognition runs on the phone, offline.",
                ),
                Theme.INK_2,
            ),
        )

        column.addView(section(Lang.tr("Шаг 1. Микрофон", "Step 1. Microphone")))
        column.addView(
            card { card ->
                micStatus = statusText()
                micButton = actionButton { onMicClicked() }
                card.addView(statusRow(micStatus, micButton))
                card.addView(body(Lang.tr("Нужен, чтобы слышать вашу речь.", "Needed to hear your speech."), Theme.INK_2))
            },
        )

        column.addView(section(Lang.tr("Шаг 2. Служба специальных возможностей", "Step 2. Accessibility service")))
        column.addView(
            card { card ->
                serviceStatus = statusText()
                serviceButton = actionButton { openAccessibility() }
                card.addView(statusRow(serviceStatus, serviceButton))
                card.addView(
                    body(
                        Lang.tr(
                            "Откройте «Voice Bridge» в списке и включите. Служба показывает кнопку над полями ввода и вставляет в них текст; она ничего не читает и никуда не отправляет.",
                            "Open “Voice Bridge” in the list and turn it on. The service shows the button over text fields and inserts text into them; it reads nothing and sends nothing anywhere.",
                        ),
                        Theme.INK_2,
                    ),
                )
                if (Build.VERSION.SDK_INT >= 33) {
                    card.addView(
                        body(
                            Lang.tr(
                                "Если пункт серый: Настройки → Приложения → Voice Bridge → меню ⋮ → «Разрешить ограниченные настройки».",
                                "If the switch is grey: Settings → Apps → Voice Bridge → ⋮ menu → “Allow restricted settings”.",
                            ),
                            Theme.ACCENT_TEXT,
                        ),
                    )
                }
            },
        )

        column.addView(section(Lang.tr("Режим вставки", "Insert mode")))
        column.addView(
            card { card ->
                card.addView(
                    radioGroup(
                        listOf(
                            Lang.tr("С галочкой: нажмите галочку, чтобы вставить", "With a checkmark: tap it to insert") to InsertMode.CONFIRM,
                            Lang.tr("Сразу: вставлять без подтверждения", "Direct: insert right away") to InsertMode.DIRECT,
                        ),
                        settings.insertMode,
                    ) { settings.insertMode = it },
                )
            },
        )

        column.addView(section(Lang.tr("Язык интерфейса", "Interface language")))
        column.addView(
            card { card ->
                card.addView(
                    radioGroup(
                        listOf("Русский" to Language.RU, "English" to Language.EN),
                        settings.language,
                    ) {
                        settings.language = it
                        Lang.current = it
                        recreate()
                    },
                )
            },
        )

        column.addView(section(Lang.tr("Память", "Memory")))
        column.addView(
            card { card ->
                val toggle = Switch(this).apply {
                    text = Lang.tr("Выгружать модель в простое (через 10 минут)", "Unload the model when idle (after 10 minutes)")
                    setTextColor(Theme.INK)
                    setTextSize(TypedValue.COMPLEX_UNIT_SP, Theme.TEXT_SIZE_CALLOUT.toFloat() + 2f)
                    isChecked = settings.unloadIdle
                    thumbTintList = ColorStateList.valueOf(Theme.KNOB)
                    trackTintList = tint(Theme.ACCENT_FILL, Theme.TRACK_OFF)
                    setOnCheckedChangeListener { _: CompoundButton, checked -> settings.unloadIdle = checked }
                }
                card.addView(toggle)
                card.addView(
                    body(
                        Lang.tr(
                            "Модель занимает память телефона. Выгрузка освобождает её; следующая диктовка начнётся с короткой загрузки.",
                            "The model uses phone memory. Unloading frees it; the next dictation starts with a short load.",
                        ),
                        Theme.INK_2,
                    ),
                )
            },
        )

        column.addView(section(Lang.tr("Вибрация", "Vibration")))
        column.addView(
            card { card ->
                val toggle = Switch(this).apply {
                    text = Lang.tr("Вибрация при нажатии на кнопку", "Vibrate when the button is pressed")
                    setTextColor(Theme.INK)
                    setTextSize(TypedValue.COMPLEX_UNIT_SP, Theme.TEXT_SIZE_CALLOUT.toFloat() + 2f)
                    isChecked = settings.vibrateOnPress
                    thumbTintList = ColorStateList.valueOf(Theme.KNOB)
                    trackTintList = tint(Theme.ACCENT_FILL, Theme.TRACK_OFF)
                    setOnCheckedChangeListener { _: CompoundButton, checked -> settings.vibrateOnPress = checked }
                }
                card.addView(toggle)
            },
        )

        column.addView(section(Lang.tr("Попробовать", "Try it")))
        column.addView(
            card { card ->
                val field = EditText(this).apply {
                    hint = Lang.tr("Поставьте курсор сюда — появится кнопка", "Put the cursor here — the button appears")
                    setHintTextColor(Theme.INK_3)
                    setTextColor(Theme.INK)
                    inputType = InputType.TYPE_CLASS_TEXT or InputType.TYPE_TEXT_FLAG_MULTI_LINE or InputType.TYPE_TEXT_FLAG_CAP_SENTENCES
                    minLines = 3
                    gravity = Gravity.TOP or Gravity.START
                    backgroundTintList = ColorStateList.valueOf(Theme.ACCENT)
                    tag = "test-field"
                }
                card.addView(field)
            },
        )

        val scroll = ScrollView(this).apply {
            setBackgroundColor(Theme.BG)
            isFillViewport = true
            addView(column, ViewGroup.LayoutParams.MATCH_PARENT, ViewGroup.LayoutParams.WRAP_CONTENT)
            // с targetSdk 35 окно рисуется под системными панелями: отступаем от них
            setOnApplyWindowInsetsListener { view, insets ->
                @Suppress("DEPRECATION")
                view.setPadding(
                    insets.systemWindowInsetLeft,
                    insets.systemWindowInsetTop,
                    insets.systemWindowInsetRight,
                    insets.systemWindowInsetBottom,
                )
                insets
            }
        }
        window.statusBarColor = Color.TRANSPARENT
        window.navigationBarColor = Color.TRANSPARENT
        return scroll
    }

    private fun dp(value: Int) = Math.round(value * resources.displayMetrics.density)

    private fun tint(on: Int, off: Int) = ColorStateList(
        arrayOf(intArrayOf(android.R.attr.state_checked), intArrayOf()),
        intArrayOf(on, off),
    )

    private fun title(text: String) = TextView(this).apply {
        this.text = text
        setTextColor(Theme.INK)
        setTextSize(TypedValue.COMPLEX_UNIT_SP, 28f)
        typeface = Typeface.DEFAULT_BOLD
        setPadding(0, dp(Theme.SPACE_4), 0, dp(Theme.SPACE_2))
    }

    private fun section(text: String) = TextView(this).apply {
        this.text = text
        setTextColor(Theme.ACCENT_TEXT)
        setTextSize(TypedValue.COMPLEX_UNIT_SP, Theme.TEXT_SIZE_CALLOUT.toFloat() + 1f)
        typeface = Typeface.DEFAULT_BOLD
        setPadding(dp(Theme.SPACE_1), dp(Theme.SPACE_6), 0, dp(Theme.SPACE_2))
    }

    private fun body(text: String, color: Int) = TextView(this).apply {
        this.text = text
        setTextColor(color)
        setTextSize(TypedValue.COMPLEX_UNIT_SP, Theme.TEXT_SIZE_CALLOUT.toFloat() + 1f)
        setPadding(0, dp(Theme.SPACE_2), 0, 0)
    }

    private fun statusText() = TextView(this).apply {
        setTextSize(TypedValue.COMPLEX_UNIT_SP, Theme.TEXT_SIZE_CALLOUT.toFloat() + 3f)
        typeface = Typeface.DEFAULT_BOLD
    }

    private fun statusRow(status: TextView, button: Button) = LinearLayout(this).apply {
        orientation = LinearLayout.HORIZONTAL
        gravity = Gravity.CENTER_VERTICAL
        addView(status, LinearLayout.LayoutParams(0, ViewGroup.LayoutParams.WRAP_CONTENT, 1f))
        addView(button)
    }

    private fun actionButton(onClick: () -> Unit) = Button(this).apply {
        isAllCaps = false
        setTextColor(Theme.ON_ACCENT)
        background = rounded(Theme.ACCENT_FILL, Theme.RADIUS_MD)
        setOnClickListener { onClick() }
    }

    private fun rounded(color: Int, radiusDp: Int) = GradientDrawable().apply {
        setColor(color)
        cornerRadius = dp(radiusDp).toFloat()
    }

    private fun card(fill: (LinearLayout) -> Unit): LinearLayout = LinearLayout(this).apply {
        orientation = LinearLayout.VERTICAL
        background = GradientDrawable().apply {
            setColor(Theme.SURFACE)
            setStroke(dp(1), Theme.LINE)
            cornerRadius = dp(Theme.RADIUS_LG).toFloat()
        }
        setPadding(dp(Theme.SPACE_4), dp(Theme.SPACE_3), dp(Theme.SPACE_4), dp(Theme.SPACE_4))
        fill(this)
    }

    private fun <T> radioGroup(options: List<Pair<String, T>>, selected: T, onSelect: (T) -> Unit) =
        RadioGroup(this).apply {
            orientation = RadioGroup.VERTICAL
            val ids = options.map { View.generateViewId() }
            options.forEachIndexed { index, (label, value) ->
                addView(
                    RadioButton(this@SettingsActivity).apply {
                        id = ids[index]
                        text = label
                        setTextColor(Theme.INK)
                        setTextSize(TypedValue.COMPLEX_UNIT_SP, Theme.TEXT_SIZE_CALLOUT.toFloat() + 2f)
                        buttonTintList = tint(Theme.ACCENT, Theme.CONTROL_BORDER)
                        setPadding(dp(Theme.SPACE_2), dp(Theme.SPACE_2), 0, dp(Theme.SPACE_2))
                        isChecked = value == selected
                    },
                )
            }
            setOnCheckedChangeListener { _, checkedId ->
                val index = ids.indexOf(checkedId)
                if (index >= 0 && options[index].second != selected) onSelect(options[index].second)
            }
        }

    private companion object {
        const val REQUEST_MIC = 1
        const val KEY_ASKED_MIC = "askedMic"
    }
}
