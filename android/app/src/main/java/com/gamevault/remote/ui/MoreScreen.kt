package com.gamevault.remote.ui

import android.graphics.Color
import android.widget.TextView
import com.gamevault.remote.App
import com.gamevault.remote.ClipSync
import com.gamevault.remote.Photos
import com.gamevault.remote.MainActivity
import com.gamevault.remote.Notifier
import com.gamevault.remote.S
import com.gamevault.remote.net.RemoteClient

/** Clipboard, notifications, connection and pairing. */
class MoreScreen(act: MainActivity) : Screen(act) {
    override val needsPc = false
    private lateinit var pcTitle: TextView
    private lateinit var info: TextView
    private lateinit var rights: FlowLayout
    private var photoSwitch: android.widget.Switch? = null

    override fun build() = with(act) {
        val app = App.instance
        body.addView(header(S.t("Mehr", "More"), "GAMEVAULT Remote"))

        // Connection card.
        pcTitle = text("", 18f, Color.WHITE, true)
        info = text("", 12.5f, Color.argb(200, 255, 255, 255))
        rights = FlowLayout(this)
        body.addView(vbox(18) {
            background = gradient(C.heroA, C.heroB, radius = rad(24))
            addView(hbox {
                addView(iconBubble(Ic.SCREEN, Color.WHITE, 44))
                addView(vbox {
                    setPadding(dp(12), 0, 0, 0)
                    addView(pcTitle)
                    addView(info)
                }, lp(0, WRAP, weight = 1f))
            })
            addView(rights, lp(top = dp(14)))
        }, lp(top = dp(16)))

        body.addView(section(S.t("App", "App")))
        body.addView(card {
            addView(iconRow(Ic.STAR, S.t("Design", "Design"), S.t("Farben, Hell/Dunkel/AMOLED, Größen, Hintergrundbild, Animationen", "Colours, light/dark/AMOLED, sizes, background image, animations"), C.accent2) { act.openPage(DesignScreen(act)) })
            addView(iconRow(Ic.HOME, "Widget", S.t("PC-Status, laufendes Spiel und Temperaturen auf dem Startbildschirm", "PC status, running game and temperatures on your home screen"), C.warning) {
                if (!com.gamevault.remote.widget.WidgetHub.pin(act)) toast(S.t("Halte den Startbildschirm gedrückt und wähle dort Widgets, dann GAMEVAULT Remote.", "Long-press your home screen, choose Widgets, then GAMEVAULT Remote."))
            })
            addView(iconRow(Ic.DOWNLOAD, S.t("Updates", "Updates"), S.t("Neue Versionen direkt hier installieren – ohne Deinstallieren", "Install new versions right here – no uninstalling"), C.success) { act.openPage(UpdateScreen(act)) })
            addView(iconRow(Ic.WIFI, S.t("Verbindung prüfen", "Check connection"), S.t("Adressen, USB-Kabel, letzte Verbindungsversuche", "Addresses, USB cable, last connection attempts"), C.info) { act.openPage(DiagnosticsScreen(act)) })
        })

        body.addView(section(S.t("Werkzeuge", "Tools")))
        body.addView(card {
            addView(iconRow(Ic.SEND, S.t("Dateien", "Files"), S.t("Dateien an den PC senden oder vom PC laden", "Send files to the PC or get them from it"), C.success) { act.openPage(FilesScreen(act)) })
            addView(iconRow(Ic.STAR, S.t("PC-Module", "PC modules"), S.t("Statistik, Erfolge, Spielstände, Regeln, Guardian, Einstellungen", "Statistics, achievements, saves, rules, Guardian, settings"), C.accent2) { act.openPage(ModulesScreen(act)) })
            addView(iconRow(Ic.CLIPBOARD, S.t("Zwischenablage", "Clipboard"), S.t("Text zwischen Handy und PC austauschen", "Exchange text between phone and PC"), C.info) { Sheets.clipboard(act) })
            addView(iconRow(Ic.POWER, S.t("PC ein/aus", "PC power"), S.t("Herunterfahren oder neu starten", "Shut down or restart"), C.danger) { Sheets.power(act) })
            addView(iconRow(Ic.BELL, S.t("Test-Benachrichtigung", "Test notification"), S.t("Prüft, ob Meldungen vom PC ankommen", "Checks that messages from the PC arrive"), C.warning) {
                act.askNotificationPermission()
                call("notifyTest")
            })
        })

        body.addView(section(S.t("Mit dem PC teilen", "Share with the PC")))
        body.addView(card {
            val row = switchRow(
                S.t("Neueste Fotos am PC zeigen", "Show newest photos on the PC"),
                S.t("Der PC zeigt sie auf seiner Remote-Seite als kleine Vorschau. Ein Klick dort holt das Original.", "The PC shows them as small previews on its Remote page. A click there gets the original."),
                Photos.on,
            ) { on -> photos(on) }
            photoSwitch = row.getChildAt(row.childCount - 1) as android.widget.Switch
            addView(row)
            addView(switchRow(
                S.t("Zwischenablage abgleichen", "Sync clipboard"),
                S.t("Wenn es am PC unter Remote an ist. Vom Handy zum PC geht es nur, solange diese App offen ist – so will es Android.", "If it is on at the PC under Remote. From the phone to the PC only works while this app is open – Android wants it that way."),
                app.store.clipSync,
            ) { ClipSync.setHere(it) })
        })

        body.addView(section(S.t("Benachrichtigungen", "Notifications")))
        body.addView(card {
            addView(hint(S.t("Kommen an, solange die App verbunden ist.", "Arrive while the app is connected.")))
            for (g in Notifier.GROUPS) addView(switchRow(g.label, null, app.store.notifyEnabled(g.id)) { app.store.setNotify(g.id, it) })
        })

        body.addView(section(S.t("Verbindung", "Connection")))
        body.addView(card {
            addView(switchRow(
                S.t("Hintergrundverbindung", "Background connection"),
                S.t("Bleibt verbunden, wenn die App geschlossen ist (für Benachrichtigungen). Braucht etwas Akku.", "Stays connected when the app is closed (for notifications). Uses some battery."),
                app.store.background,
            ) { app.setBackground(it) })
            addView(iconRow(Ic.TRASH, S.t("Dieses Handy entkoppeln", "Unpair this phone"), S.t("Zum Verbinden musst du dann neu koppeln.", "You will have to pair again to connect."), C.danger) {
                confirm(S.t("Entkoppeln?", "Unpair?"), S.t("Entferne das Gerät auch am PC unter Remote.", "Also remove the device on the PC under Remote."), S.t("Entkoppeln", "Unpair")) {
                    App.instance.unpair()
                    act.showPairing()
                }
            }, lp(top = dp(4)))
        })

        val version = try { act.packageManager.getPackageInfo(act.packageName, 0).versionName } catch (_: Exception) { null }
        body.addView(hint("GAMEVAULT Remote ${version ?: ""} · Lauch Studio").apply { gravity = android.view.Gravity.CENTER }, lp(top = dp(22)))
        Unit
    }

    private fun photos(on: Boolean) {
        val app = App.instance
        if (!on) {
            app.store.photos = false
            app.reportDeviceInfo()
            return
        }
        act.askPhotos { ok ->
            app.store.photos = ok
            if (!ok) {
                photoSwitch?.isChecked = false
                toast(S.t("Dafür braucht die App das Recht „Fotos“. Du kannst es in den App-Infos von Android geben.", "The app needs the \"Photos\" permission for this. You can grant it in Android's app info."))
            }
            app.reportDeviceInfo()
        }
    }

    override fun reload() = refresh()
    override fun onState(state: RemoteClient.State) = refresh()
    override fun onEvent(event: String, data: Any?) { if (event == "perms") refresh() }

    private fun refresh() {
        if (!::info.isInitialized) return
        val app = App.instance
        val c = app.store.credentials
        val st = when (client.state) {
            RemoteClient.State.ONLINE -> S.t("Verbunden", "Connected")
            RemoteClient.State.CONNECTING -> S.t("Verbinde …", "Connecting …")
            RemoteClient.State.OFFLINE -> if (app.pausedByPc) S.t("Vom PC getrennt", "Disconnected by the PC") else app.pausedUntil?.let { S.t("Pause bis $it", "Paused until $it") } ?: S.t("Nicht erreichbar", "Not reachable")
            RemoteClient.State.DENIED -> S.t("Nicht mehr gekoppelt", "No longer paired")
            RemoteClient.State.CERT_CHANGED -> S.t("PC neu eingerichtet – neu koppeln", "PC set up again – pair again")
        }
        pcTitle.text = app.pcName()
        info.text = listOfNotNull(
            st + (client.connectedHost?.let { " · $it:${c?.port}" } ?: ""),
            c?.fp?.let { S.t("Zertifikat ", "Certificate ") + it.take(16).chunked(4).joinToString(" ") + " …" },
        ).joinToString("\n")
        rights.removeAllViews()
        val names = mapOf(
            "view" to S.t("Ansehen", "View"), "launch" to S.t("Starten", "Launch"), "downloads" to "Downloads",
            "power" to S.t("Ein/Aus", "Power"), "clipboard" to S.t("Zwischenablage", "Clipboard"), "mirror" to S.t("Bildschirm teilen", "Share screen"),
            "close" to S.t("Spiele schließen", "Close games"), "files" to S.t("Dateien", "Files"), "settings" to S.t("Module & Einstellungen", "Modules & settings"),
            "screen" to S.t("PC-Bildschirm", "PC screen"),
        )
        for ((k, v) in names) {
            val on = client.permissions.contains(k)
            rights.addView(act.chip(v, if (on) Color.WHITE else Color.argb(120, 255, 255, 255), if (on) Color.argb(60, 255, 255, 255) else Color.argb(20, 255, 255, 255)))
        }
    }
}
