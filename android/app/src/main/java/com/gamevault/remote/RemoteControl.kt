package com.gamevault.remote

import android.app.Activity
import android.app.AlertDialog
import android.app.PendingIntent
import android.content.Intent
import android.provider.Settings
import com.gamevault.remote.control.GvControlService
import com.gamevault.remote.net.RemoteClient
import com.gamevault.remote.net.str

/**
 * "Control this phone from the PC": the PC asks, the phone owner allows (each time),
 * a frame and a stop button stay visible, and it ends with screen sharing, a lost
 * connection, a tap on "Stop" or when the PC stops.
 */
object RemoteControl {
    @Volatile var active = false
        private set
    @Volatile private var asking = false
    private val app get() = App.instance
    private const val ID_ASK = 4100

    private fun reply(state: String) = app.client.request("controlState", mapOf("state" to state)) {}

    val serviceOn: Boolean get() = GvControlService.instance != null

    /** Events from the PC: request · input · stop. */
    fun fromPc(a: App, m: Map<String, Any?>) {
        when (m.str("action")) {
            "request" -> request()
            "input" -> if (active && MirrorService.running) GvControlService.instance?.perform(m)
            "stop" -> end("pc")
        }
    }

    private fun request() {
        if (active) { reply("allowed"); return }
        if (!MirrorService.running) { reply("no_mirror"); return }
        if (!serviceOn) {
            reply("needs_service")
            val open = PendingIntent.getActivity(
                app, 4101, Intent(Settings.ACTION_ACCESSIBILITY_SETTINGS).addFlags(Intent.FLAG_ACTIVITY_NEW_TASK),
                PendingIntent.FLAG_IMMUTABLE,
            )
            app.notifier.file(
                S.t("Steuerung vom PC einschalten", "Turn on control from the PC"),
                S.t("Einstellungen → Bedienungshilfen → GAMEVAULT-Steuerung einschalten. Android 13+: vorher in den App-Infos „Eingeschränkte Einstellungen zulassen“.", "Settings → Accessibility → turn on GAMEVAULT control. Android 13+: first allow restricted settings in the app info."),
                ID_ASK, open,
            )
            return
        }
        asking = true
        val act = app.resumedActivity
        if (act != null) {
            askFromActivity(act)
        } else {
            val open = PendingIntent.getActivity(
                app, 4102, Intent(app, MainActivity::class.java).putExtra("open", "control").addFlags(Intent.FLAG_ACTIVITY_NEW_TASK or Intent.FLAG_ACTIVITY_SINGLE_TOP),
                PendingIntent.FLAG_IMMUTABLE or PendingIntent.FLAG_UPDATE_CURRENT,
            )
            app.notifier.file(S.t("${app.pcName()} möchte dieses Handy steuern", "${app.pcName()} wants to control this phone"), S.t("Tippen, um zu erlauben oder abzulehnen", "Tap to allow or decline"), ID_ASK, open)
        }
    }

    /** Shows the question (from the notification or when the app is open). */
    fun askFromActivity(act: Activity) {
        if (!asking || active) return
        AlertDialog.Builder(act, android.R.style.Theme_DeviceDefault_Dialog_Alert)
            .setTitle(S.t("${app.pcName()} steuern lassen?", "Let ${app.pcName()} control this phone?"))
            .setMessage(S.t(
                "Der PC kann dann tippen, wischen und Text eingeben – solange die Bildschirmübertragung läuft. Ein lila Rahmen und ein „Beenden“-Knopf bleiben sichtbar. Gib keine Passwörter ein, während jemand anderes zusieht.",
                "The PC can then tap, swipe and type – as long as screen sharing runs. A purple frame and a 'Stop' button stay visible. Do not enter passwords while someone else is watching.",
            ))
            .setPositiveButton(S.t("Erlauben", "Allow")) { _, _ -> start() }
            .setNegativeButton(S.t("Ablehnen", "Decline")) { _, _ -> asking = false; reply("denied") }
            .setOnCancelListener { asking = false; reply("denied") }
            .show()
        app.notifier.cancel(ID_ASK)
    }

    private fun start() {
        asking = false
        val svc = GvControlService.instance
        if (svc == null || !MirrorService.running) { reply(if (svc == null) "needs_service" else "no_mirror"); return }
        active = true
        svc.showOverlay(app.pcName())
        reply("allowed")
    }

    /** Ends the session (phone, PC, sharing stopped or connection lost). */
    fun end(by: String) {
        asking = false
        if (!active) return
        active = false
        app.main.post { GvControlService.instance?.hideOverlay() }
        if (by != "pc") reply("stopped")
    }

    /** Sharing or the connection ended → control ends too. */
    fun check() {
        if (active && (!MirrorService.running || app.client.state != RemoteClient.State.ONLINE)) end("auto")
    }

    fun serviceChanged() {
        if (!serviceOn) end("service")
    }
}
