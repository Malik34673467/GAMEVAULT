package com.gamevault.remote.ui

import android.animation.ObjectAnimator
import android.animation.ValueAnimator
import android.graphics.Color
import android.graphics.drawable.GradientDrawable
import android.view.Gravity
import android.view.View
import android.widget.FrameLayout
import android.widget.LinearLayout
import android.widget.TextView
import com.gamevault.remote.App
import com.gamevault.remote.MainActivity
import com.gamevault.remote.MirrorService
import com.gamevault.remote.S
import com.gamevault.remote.net.RemoteClient

/** Share the phone's screen (and sound) with the PC – Android asks every time. */
class MirrorScreen(act: MainActivity) : Screen(act) {
    override val needsPc = false
    private lateinit var state: TextView
    private lateinit var sub: TextView
    private lateinit var bigButton: FrameLayout
    private lateinit var bigIcon: IconDrawable
    private lateinit var pulse: View
    private lateinit var note: LinearLayout
    private var pulseAnim: ObjectAnimator? = null
    private val onEnd: () -> Unit = { act.runOnUiThread { refresh() } }

    override fun build() = with(act) {
        val store = App.instance.store
        body.addView(header(S.t("Bildschirm", "Screen"), S.t("Teilen mit dem PC", "Share with the PC")))

        // Big start/stop button with a pulsing ring while live.
        state = text("", 18f, C.fg, true).apply { gravity = Gravity.CENTER }
        sub = text("", 13.5f, C.fg2).apply { gravity = Gravity.CENTER }
        pulse = View(this).apply { background = GradientDrawable().apply { shape = GradientDrawable.OVAL; setColor(Color.argb(60, 242, 85, 90)) } }
        bigIcon = IconDrawable(Ic.SCREEN, Color.WHITE, dp(44))
        bigButton = frame {
            addView(pulse, FrameLayout.LayoutParams(dp(150), dp(150), Gravity.CENTER))
            addView(android.widget.ImageView(context).apply {
                setImageDrawable(bigIcon)
                scaleType = android.widget.ImageView.ScaleType.CENTER
                background = GradientDrawable(GradientDrawable.Orientation.TL_BR, intArrayOf(C.accent, C.heroA)).apply { shape = GradientDrawable.OVAL }
                elevation = dp(8).toFloat()
                setOnClickListener { toggle() }
                contentDescription = S.t("Teilen starten oder beenden", "Start or stop sharing")
            }, FrameLayout.LayoutParams(dp(112), dp(112), Gravity.CENTER))
        }
        body.addView(vbox(18) {
            gravity = Gravity.CENTER_HORIZONTAL
            background = gradient(C.glow, C.card, radius = rad(26), orientation = GradientDrawable.Orientation.TOP_BOTTOM)
            addView(bigButton, LinearLayout.LayoutParams(dp(160), dp(160)))
            addView(state, lp(top = dp(4)))
            addView(sub, lp(top = dp(4)))
        }, lp(top = dp(16)))
        note = vbox()
        body.addView(note, lp(top = dp(10)))

        // The other direction: the PC screen on this phone.
        body.addView(section(S.t("PC-Bildschirm ansehen", "View the PC screen")))
        body.addView(card {
            addView(hint(S.t("Zeigt den Bildschirm des PCs live hier auf dem Handy – auch unterwegs (dann mit „Mobil“-Qualität). Der PC zeigt dabei an, dass zugesehen wird.", "Shows the PC's screen live on this phone – on the go too (then with 'Mobile' quality). The PC shows that someone is watching.")))
            addView(button(S.t("PC-Bildschirm öffnen", "Open PC screen"), Style.PRIMARY) {
                if (!client.can("screen")) toast(S.t("Dieses Handy darf den PC-Bildschirm nicht ansehen – am PC unter Remote das Recht „PC-Bildschirm ansehen“ geben.", "This phone may not view the PC screen – give it the 'View PC screen' right on the PC under Remote."))
                else act.startActivity(android.content.Intent(act, com.gamevault.remote.ScreenViewActivity::class.java))
            }, lp(top = dp(10)))
        })

        body.addView(section(S.t("Qualität", "Quality")))
        body.addView(card {
            addView(text(S.t("Auflösung", "Resolution"), 13f, C.fg2))
            addView(segmented(listOf("480" to "480p", "720" to "720p", "1080" to "1080p"), store.mirrorHeight.toString()) {
                store.mirrorHeight = it.toInt()
                store.mirrorBitrate = defaultBitrate(store.mirrorHeight, store.mirrorFps)
            }, lp(top = dp(6)))
            addView(text(S.t("Bilder pro Sekunde", "Frames per second"), 13f, C.fg2), lp(top = dp(14)))
            addView(segmented(listOf("30" to "30", "60" to "60", "90" to "90", "120" to "120 fps"), store.mirrorFps.toString()) {
                store.mirrorFps = it.toInt()
                store.mirrorBitrate = defaultBitrate(store.mirrorHeight, store.mirrorFps)
            }, lp(top = dp(6)))
            addView(text(S.t("Datenrate", "Data rate"), 13f, C.fg2), lp(top = dp(14)))
            addView(segmented(listOf("low" to S.t("Sparsam", "Low"), "mid" to S.t("Ausgewogen", "Balanced"), "high" to S.t("Hoch", "High")), level(store.mirrorBitrate, store.mirrorHeight, store.mirrorFps)) {
                val base = defaultBitrate(store.mirrorHeight, store.mirrorFps)
                store.mirrorBitrate = when (it) { "low" -> base / 2; "high" -> base * 2; else -> base }
            }, lp(top = dp(6)))
            addView(switchRow(
                S.t("Ton mitsenden", "Send sound"),
                S.t("Ton von Spielen und Videos (Android 10+). Manche Apps erlauben das nicht.", "Sound from games and videos (Android 10+). Some apps don't allow it."),
                store.mirrorAudio,
            ) { on ->
                store.mirrorAudio = on
                if (on) act.askAudioPermission()
            }, lp(top = dp(10)))
            addView(hint(S.t("Die Qualität passt sich automatisch an dein WLAN an, damit das Bild flüssig bleibt. 5-GHz-WLAN ist am besten.", "Quality adapts to your Wi-Fi automatically so the picture stays smooth. 5 GHz Wi-Fi works best.")), lp(top = dp(8)))
        })
        body.addView(hint(S.t("Android fragt jedes Mal um Erlaubnis. Beenden kannst du hier, in der Benachrichtigung oder am PC. Es wird nichts gespeichert.", "Android asks every time. Stop here, in the notification or on the PC. Nothing is recorded.")), lp(top = dp(12)))
        Unit
    }

    private fun defaultBitrate(h: Int, fps: Int): Int {
        val base = when (h) { 480 -> 2500; 1080 -> 10000; else -> 5000 }
        return when {
            fps >= 120 -> base * 2
            fps >= 90 -> base * 7 / 4
            fps >= 60 -> base * 3 / 2
            else -> base
        }
    }

    private fun level(kbps: Int, h: Int, fps: Int): String {
        val base = defaultBitrate(h, fps)
        return when {
            kbps <= base * 3 / 4 -> "low"
            kbps >= base * 3 / 2 -> "high"
            else -> "mid"
        }
    }

    private fun toggle() {
        when {
            MirrorService.running -> { MirrorService.stopFromPhone(act); act.contentRoot.postDelayed({ refresh() }, 400) }
            client.state != RemoteClient.State.ONLINE -> toast(S.t("Nicht mit dem PC verbunden", "Not connected to the PC"))
            !client.can("mirror") -> toast(S.t("Am PC unter Remote „Bildschirm teilen“ freigeben.", "Allow \"Share screen\" on the PC under Remote."))
            else -> act.requestScreenCapture()
        }
    }

    override fun reload() = refresh()
    override fun onState(state: RemoteClient.State) = refresh()
    override fun onEvent(event: String, data: Any?) { if (event == "perms" || event == "mirrorStop") act.contentRoot.postDelayed({ refresh() }, 300) }

    fun refresh() {
        if (!::state.isInitialized) return
        MirrorService.listeners.remove(onEnd)
        MirrorService.listeners.add(onEnd)
        note.removeAllViews()
        val live = MirrorService.running
        val online = client.state == RemoteClient.State.ONLINE
        when {
            live -> {
                state.text = S.t("Live auf ${App.instance.pcName()}", "Live on ${App.instance.pcName()}")
                sub.text = if (MirrorService.waiting) S.t("Verbindung weg – geht von selbst weiter, sobald der PC wieder da ist", "Connection lost – continues by itself when the PC is back") else if (MirrorService.audioOn) S.t("Bild und Ton · tippen zum Beenden", "Picture and sound · tap to stop") else S.t("Nur Bild · tippen zum Beenden", "Picture only · tap to stop")
            }
            !online -> { state.text = S.t("Nicht verbunden", "Not connected"); sub.text = S.t("Verbinde dich zuerst mit dem PC.", "Connect to the PC first.") }
            !client.can("mirror") -> {
                state.text = S.t("Nicht freigegeben", "Not allowed")
                sub.text = S.t("Am PC: Remote → Gerät → „Bildschirm teilen“.", "On the PC: Remote → device → \"Share screen\".")
            }
            else -> { state.text = S.t("Bereit", "Ready"); sub.text = S.t("Tippe auf den Knopf, um zu starten.", "Tap the button to start.") }
        }
        bigIcon.setColor(Color.WHITE)
        if (live) startPulse() else stopPulse()
        (bigButton.getChildAt(1)).alpha = if (online && client.can("mirror") || live) 1f else 0.5f
    }

    private fun startPulse() {
        if (pulseAnim != null) return
        pulse.visibility = View.VISIBLE
        pulseAnim = ObjectAnimator.ofFloat(pulse, View.SCALE_X, 0.75f, 1f).apply {
            duration = 900
            repeatMode = ValueAnimator.REVERSE
            repeatCount = ValueAnimator.INFINITE
            addUpdateListener { pulse.scaleY = pulse.scaleX }
            start()
        }
    }

    private fun stopPulse() {
        pulseAnim?.cancel()
        pulseAnim = null
        pulse.visibility = View.INVISIBLE
    }
}
