package io.github.ddyakovlev1.voicebridge

import android.app.Activity
import android.graphics.Typeface
import android.os.Bundle
import android.view.Gravity
import android.widget.TextView
import io.github.ddyakovlev1.voicebridge.lang.Lang
import io.github.ddyakovlev1.voicebridge.ui.Theme

/** Временный экран: настоящий экран настроек появится в таске интерфейса и заменит его. */
class StubActivity : Activity() {
    override fun onCreate(savedInstanceState: Bundle?) {
        super.onCreate(savedInstanceState)
        setContentView(
            TextView(this).apply {
                text = Lang.tr("Voice Bridge: настройки появятся скоро", "Voice Bridge: settings coming soon")
                setTextColor(Theme.INK)
                setBackgroundColor(Theme.BG)
                gravity = Gravity.CENTER
                typeface = Typeface.DEFAULT_BOLD
            },
        )
    }
}
