package com.gamevault.remote.ui

import android.widget.LinearLayout
import android.widget.TextView
import com.gamevault.remote.App
import com.gamevault.remote.MainActivity
import com.gamevault.remote.MirrorService
import com.gamevault.remote.S

/** Share the phone's screen with the PC (always asks Android for permission first). */
class MirrorScreen(act: MainActivity) : Screen(act) {
    private lateinit var state: TextView
    private lateinit var actions: LinearLayout
    private val onEnd: () -> Unit = { act.runOnUiThread { refresh() } }

    override fun build() = with(act) {
        val store = App.instance.store
        body.addView(title(S.t("Bildschirm teilen", "Share screen")))
        body.addView(hint(S.t(
            "Zeigt deinen Handybildschirm live in GAMEVAULT auf dem PC – z. B. für Handyspiele auf dem großen Monitor. Android fragt jedes Mal um Erlaubnis; du kannst jederzeit hier, in der Benachrichtigung oder am PC beenden. Es wird nichts gespeichert.",
            "Shows your phone screen live in GAMEVAULT on the PC – e.g. for phone games on the big monitor. Android asks for permission every time; you can stop anytime here, in the notification or on the PC. Nothing is recorded.",
        )), lp(top = dp(4)))

        body.addView(section(S.t("Qualität", "Quality")))
        body.addView(card {
            addView(text(S.t("Auflösung", "Resolution"), 13f, C.fg2))
            addView(segmented(listOf("480" to "480p", "720" to "720p", "1080" to "1080p"), store.mirrorHeight.toString()) {
                store.mirrorHeight = it.toInt()
                store.mirrorBitrate = defaultBitrate(store.mirrorHeight, store.mirrorFps)
            }, lp(top = dp(6)))
            addView(text(S.t("Bilder pro Sekunde", "Frames per second"), 13f, C.fg2), lp(top = dp(14)))
            addView(segmented(listOf("30" to "30 fps", "60" to "60 fps"), store.mirrorFps.toString()) {
                store.mirrorFps = it.toInt()
                store.mirrorBitrate = defaultBitrate(store.mirrorHeight, store.mirrorFps)
            }, lp(top = dp(6)))
            addView(text(S.t("Datenrate", "Data rate"), 13f, C.fg2), lp(top = dp(14)))
            addView(segmented(listOf("low" to S.t("Sparsam", "Low"), "mid" to S.t("Ausgewogen", "Balanced"), "high" to S.t("Hoch", "High")), level(store.mirrorBitrate, store.mirrorHeight, store.mirrorFps)) {
                val base = defaultBitrate(store.mirrorHeight, store.mirrorFps)
                store.mirrorBitrate = when (it) { "low" -> base / 2; "high" -> base * 2; else -> base }
            }, lp(top = dp(6)))
            addView(hint(S.t("Höhere Werte sehen besser aus, brauchen aber gutes WLAN (5 GHz empfohlen).", "Higher values look better but need good Wi-Fi (5 GHz recommended).")), lp(top = dp(10)))
        })

        state = text("", 14f, C.fg2)
        actions = vbox()
        body.addView(card {
            addView(state)
            addView(actions, lp(top = dp(10)))
        }, lp(top = dp(16)))
        Unit
    }

    private fun defaultBitrate(h: Int, fps: Int): Int {
        val base = when (h) { 480 -> 2500; 1080 -> 10000; else -> 5000 }
        return if (fps >= 60) base * 3 / 2 else base
    }

    private fun level(kbps: Int, h: Int, fps: Int): String {
        val base = defaultBitrate(h, fps)
        return when {
            kbps <= base * 3 / 4 -> "low"
            kbps >= base * 3 / 2 -> "high"
            else -> "mid"
        }
    }

    override fun reload() = refresh()
    override fun onState(state: com.gamevault.remote.net.RemoteClient.State) = refresh()
    override fun onEvent(event: String, data: Any?) { if (event == "perms" || event == "mirrorStop") act.contentRoot.postDelayed({ refresh() }, 300) }

    fun refresh() {
        if (!::state.isInitialized) return
        MirrorService.listeners.remove(onEnd)
        MirrorService.listeners.add(onEnd)
        actions.removeAllViews()
        val online = client.state == com.gamevault.remote.net.RemoteClient.State.ONLINE
        when {
            MirrorService.running -> {
                state.text = S.t("● Dein Bildschirm wird an den PC gesendet.", "● Your screen is being sent to the PC.")
                state.setTextColor(C.danger)
                actions.addView(act.button(S.t("Teilen beenden", "Stop sharing"), Style.DANGER) { MirrorService.stopFromPhone(act); act.contentRoot.postDelayed({ refresh() }, 400) })
            }
            !online -> {
                state.text = S.t("Nicht mit dem PC verbunden.", "Not connected to the PC.")
                state.setTextColor(C.fg2)
            }
            !client.can("mirror") -> {
                state.text = S.t("Dieses Handy darf seinen Bildschirm nicht teilen.", "This phone may not share its screen.")
                state.setTextColor(C.fg2)
                actions.addView(act.hint(S.t("Freigeben am PC: Remote → Gerät → „Bildschirm teilen“.", "Allow it on the PC: Remote → device → \"Share screen\".")))
            }
            else -> {
                state.text = S.t("Bereit.", "Ready.")
                state.setTextColor(C.fg2)
                actions.addView(act.button(S.t("Bildschirm teilen starten", "Start sharing screen"), Style.PRIMARY) { act.requestScreenCapture() })
            }
        }
    }
}
