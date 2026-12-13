package com.gamevault.remote.ui

import android.content.ClipData
import android.content.ClipboardManager
import android.content.Context
import android.widget.EditText
import android.widget.LinearLayout
import android.widget.TextView
import com.gamevault.remote.App
import com.gamevault.remote.MainActivity
import com.gamevault.remote.Notifier
import com.gamevault.remote.S
import com.gamevault.remote.net.RemoteClient
import com.gamevault.remote.net.asMap
import com.gamevault.remote.net.str

/** Clipboard, notifications, connection and pairing. */
class MoreScreen(act: MainActivity) : Screen(act) {
    private lateinit var clipBox: LinearLayout
    private lateinit var info: TextView
    private lateinit var rights: TextView

    override fun build() = with(act) {
        val app = App.instance
        body.addView(title(S.t("Mehr", "More")))

        body.addView(section(S.t("Zwischenablage", "Clipboard")))
        clipBox = vbox()
        body.addView(clipBox)

        body.addView(section(S.t("Benachrichtigungen", "Notifications")))
        body.addView(card {
            addView(hint(S.t("Kommen an, solange die App verbunden ist (Hintergrundverbindung unten).", "Arrive while the app is connected (background connection below).")))
            for (g in Notifier.GROUPS) addView(switchRow(g.label, null, app.store.notifyEnabled(g.id)) { app.store.setNotify(g.id, it) })
            addView(button(S.t("Test-Benachrichtigung vom PC", "Test notification from the PC")) {
                act.askNotificationPermission()
                call("notifyTest")
            }, lp(top = dp(8)))
        })

        body.addView(section(S.t("Verbindung", "Connection")))
        info = text("", 13.5f, C.fg2)
        rights = hint("")
        body.addView(card {
            addView(info)
            addView(rights, lp(top = dp(6)))
            addView(switchRow(
                S.t("Hintergrundverbindung", "Background connection"),
                S.t("Bleibt verbunden, wenn die App geschlossen ist (für Benachrichtigungen). Braucht etwas Akku.", "Stays connected when the app is closed (for notifications). Uses some battery."),
                app.store.background,
            ) { app.setBackground(it) }, lp(top = dp(8)))
        })

        body.addView(card {
            addView(text(S.t("Entkoppeln", "Unpair"), 14.5f, C.fg, true))
            addView(hint(S.t("Löscht die Kopplung auf diesem Handy. Entferne das Gerät auch am PC unter Remote.", "Deletes the pairing on this phone. Also remove the device on the PC under Remote.")))
            addView(button(S.t("Dieses Handy entkoppeln", "Unpair this phone"), Style.DANGER) {
                confirm(S.t("Entkoppeln?", "Unpair?"), S.t("Zum erneuten Verbinden musst du wieder einen QR-Code am PC scannen.", "To connect again you have to scan a QR code on the PC."), S.t("Entkoppeln", "Unpair")) {
                    App.instance.unpair()
                    act.showPairing()
                }
            }, lp(top = dp(10)))
        }, lp(top = dp(12)))

        body.addView(hint("GAMEVAULT Remote · Lauch Studio"), lp(top = dp(18)))
        Unit
    }

    override fun reload() = refresh()
    override fun onState(state: RemoteClient.State) = refresh()
    override fun onEvent(event: String, data: Any?) { if (event == "perms") refresh() }

    private fun refresh() {
        val app = App.instance
        val c = app.store.credentials
        val st = when (client.state) {
            RemoteClient.State.ONLINE -> S.t("Verbunden", "Connected")
            RemoteClient.State.CONNECTING -> S.t("Verbinde …", "Connecting …")
            RemoteClient.State.OFFLINE -> S.t("Nicht erreichbar", "Not reachable")
            RemoteClient.State.DENIED -> S.t("Nicht mehr gekoppelt", "No longer paired")
        }
        val dev = client.welcome.asMap()["device"].asMap().str("name")
        info.text = listOfNotNull(
            "${app.pcName()} – $st",
            client.connectedHost?.let { "$it:${c?.port}" },
            dev?.let { S.t("Dieses Handy: $it", "This phone: $it") },
            c?.fp?.let { S.t("Zertifikat: ", "Certificate: ") + it.take(16).chunked(4).joinToString(" ") + " …" },
        ).joinToString("\n")
        val names = mapOf(
            "view" to S.t("Ansehen", "View"), "launch" to S.t("Starten", "Launch"), "downloads" to "Downloads",
            "power" to S.t("Ein/Aus", "Power"), "clipboard" to S.t("Zwischenablage", "Clipboard"), "mirror" to S.t("Bildschirm", "Screen"),
        )
        rights.text = S.t("Rechte: ", "Rights: ") + client.permissions.mapNotNull { names[it] }.joinToString(", ")
        buildClipboard()
    }

    private fun buildClipboard() {
        clipBox.removeAllViews()
        if (!client.can("clipboard")) {
            clipBox.addView(missingRight(S.t("Dieses Handy darf die Zwischenablage nicht nutzen.", "This phone may not use the clipboard.")))
            return
        }
        val field: EditText = act.input(S.t("Text zum Senden", "Text to send"), singleLine = false).apply { minLines = 3 }
        val cm = act.getSystemService(Context.CLIPBOARD_SERVICE) as ClipboardManager
        clipBox.addView(act.card {
            addView(field)
            addView(act.hbox {
                addView(act.button(S.t("Aus Handy einfügen", "Paste from phone")) {
                    field.setText(cm.primaryClip?.takeIf { it.itemCount > 0 }?.getItemAt(0)?.coerceToText(act)?.toString().orEmpty())
                }, lp(0, WRAP, weight = 1f))
                addView(act.spacer(1), LinearLayout.LayoutParams(act.dp(10), 1))
                addView(act.button(S.t("An PC senden", "Send to PC"), Style.PRIMARY) {
                    val t = field.text.toString()
                    if (t.isEmpty()) return@button
                    call("clipboardSet", mapOf("text" to t)) { toast(S.t("Liegt jetzt in der Zwischenablage des PCs", "Now on the PC's clipboard")) }
                }, lp(0, WRAP, weight = 1f))
            }, lp(top = act.dp(10)))
            addView(act.button(S.t("Zwischenablage vom PC holen", "Get the PC's clipboard")) {
                call("clipboardGet") { d ->
                    val t = d.asMap().str("text").orEmpty()
                    field.setText(t)
                    cm.setPrimaryClip(ClipData.newPlainText("GAMEVAULT", t))
                    toast(if (t.isEmpty()) S.t("Die Zwischenablage des PCs ist leer", "The PC's clipboard is empty") else S.t("Auf dem Handy kopiert", "Copied on the phone"))
                }
            }, lp(top = act.dp(8)))
        })
    }
}
