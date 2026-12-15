package com.gamevault.remote.ui

import android.content.ClipData
import android.content.ClipboardManager
import android.content.Context
import android.graphics.Typeface
import android.widget.LinearLayout
import android.widget.TextView
import com.gamevault.remote.App
import com.gamevault.remote.MainActivity
import com.gamevault.remote.S
import com.gamevault.remote.net.RemoteClient

/** "Verbindung prüfen": what the app tries, what answered, and how to use the cable. */
class DiagnosticsScreen(act: MainActivity) : Screen(act) {
    override val needsPc = false
    private lateinit var state: TextView
    private lateinit var via: TextView
    private lateinit var hosts: LinearLayout
    private lateinit var log: TextView
    private val tick = object : Runnable {
        override fun run() { refresh(); act.contentRoot.postDelayed(this, 2000) }
    }

    override fun build() = with(act) {
        body.addView(backHeader(S.t("Verbindung prüfen", "Check connection")))
        state = text("", 17f, C.fg, true)
        via = text("", 13f, C.fg2)
        body.addView(card {
            addView(state)
            addView(via, lp(top = dp(4)))
            addView(hbox {
                addView(button(S.t("Jetzt verbinden", "Connect now"), Style.PRIMARY) {
                    App.instance.resume()
                    App.instance.connectIfPaired()
                    client.kick()
                    refresh()
                }, lp(0, WRAP, weight = 1f))
                addView(spacer(1), LinearLayout.LayoutParams(dp(8), 1))
                addView(button(S.t("Protokoll kopieren", "Copy log")) { copy() }, lp(0, WRAP, weight = 1f))
            }, lp(top = dp(14)))
        }, lp(top = dp(14)))

        body.addView(section(S.t("Adressen des PCs", "PC addresses")))
        hosts = vbox()
        body.addView(card { addView(hosts) })

        body.addView(section(S.t("Per USB-Kabel", "Via USB cable")))
        body.addView(card {
            addView(text(S.t("Am schnellsten und stabilsten – auch für 120 fps.", "Fastest and most stable – also for 120 fps."), 14f, C.fg, true))
            addView(hint(S.t(
                "1. Auf dem Handy die Entwickleroptionen öffnen und „USB-Debugging“ einschalten.\n" +
                    "2. Handy per Kabel an den PC und „USB-Debugging zulassen“ bestätigen.\n" +
                    "3. Fertig: GAMEVAULT richtet die Verbindung selbst ein (braucht Android Studio oder die Android Platform-Tools auf dem PC).\n\n" +
                    "Ohne Entwickleroptionen: am Handy „USB-Tethering“ einschalten – dann läuft die Verbindung ebenfalls über das Kabel.",
                "1. On the phone open the developer options and turn on \"USB debugging\".\n" +
                    "2. Connect the phone to the PC and confirm \"Allow USB debugging\".\n" +
                    "3. Done: GAMEVAULT sets up the connection by itself (needs Android Studio or the Android platform tools on the PC).\n\n" +
                    "Without developer options: turn on \"USB tethering\" on the phone – the connection then also runs over the cable.",
            )), lp(top = dp(6)))
        })

        body.addView(section(S.t("Letzte Versuche", "Last attempts")))
        log = text("", 11.5f, C.fg2).apply { typeface = Typeface.MONOSPACE; setTextIsSelectable(true) }
        body.addView(card { addView(log) })

        body.addView(card {
            addView(iconRow(Ic.LINK, S.t("Neu koppeln", "Pair again"), S.t("Wenn nichts hilft: Kopplung vergessen und den QR-Code am PC neu scannen.", "If nothing helps: forget the pairing and scan the QR code on the PC again."), C.warning) {
                confirm(S.t("Neu koppeln?", "Pair again?"), S.t("Die Kopplung wird auf dem Handy vergessen. Der PC erkennt das Handy beim Koppeln wieder.", "The pairing is forgotten on the phone. The PC recognises the phone when it pairs."), S.t("Neu koppeln", "Pair again")) {
                    App.instance.unpair()
                    act.showPairing()
                }
            })
        }, lp(top = dp(16)))
        Unit
    }

    override fun onShown() { tick.run() }
    override fun onHidden() { act.contentRoot.removeCallbacks(tick) }
    override fun onState(state: RemoteClient.State) = refresh()

    private fun refresh() {
        if (!::state.isInitialized) return
        val app = App.instance
        val pc = app.pcName()
        state.text = when (client.state) {
            RemoteClient.State.ONLINE -> S.t("Verbunden mit $pc", "Connected to $pc")
            RemoteClient.State.CONNECTING -> S.t("Verbinde mit $pc …", "Connecting to $pc …")
            RemoteClient.State.OFFLINE -> if (app.pausedByPc) S.t("Vom PC getrennt", "Disconnected by the PC") else S.t("$pc nicht erreichbar", "$pc not reachable")
            RemoteClient.State.DENIED -> S.t("Nicht mehr gekoppelt", "No longer paired")
            RemoteClient.State.CERT_CHANGED -> S.t("Neues Zertifikat – neu koppeln", "New certificate – pair again")
        }
        state.setTextColor(if (client.state == RemoteClient.State.ONLINE) C.success else C.fg)
        val host = client.connectedHost
        via.text = when {
            client.state != RemoteClient.State.ONLINE -> client.lastProblem?.let { S.t("Letzter Fehler: ", "Last error: ") + S.problem(it) } ?: ""
            host == RemoteClient.USB_HOST -> S.t("Über das USB-Kabel", "Over the USB cable")
            host != null && isTailscale(host) -> S.t("Über Tailscale ($host) – auch mit mobilen Daten", "Over Tailscale ($host) – also on mobile data")
            host != null -> S.t("Über WLAN ($host)", "Over Wi-Fi ($host)")
            else -> ""
        }
        hosts.removeAllViews()
        val known = (app.store.credentials?.hosts ?: emptyList()) + client.extraHosts
        for (h in known.distinct()) {
            val kind = when {
                isTailscale(h) -> "Tailscale"
                h.startsWith("192.168.") || h.startsWith("10.") || h.startsWith("172.") -> S.t("Heimnetz/USB", "Home/USB")
                else -> ""
            }
            hosts.addView(act.hbox {
                setPadding(0, act.dp(4), 0, act.dp(4))
                addView(act.dot(if (h == host) C.success else C.muted, 8))
                addView(act.text(h, 14f, C.fg).apply { setPadding(act.dp(10), 0, 0, 0); typeface = Typeface.MONOSPACE }, lp(0, WRAP, weight = 1f))
                if (kind.isNotEmpty()) addView(act.badge(kind, C.accent2))
            })
        }
        if (known.isEmpty()) hosts.addView(act.hint(S.t("Noch keine Adressen – bitte koppeln.", "No addresses yet – please pair.")))
        if (known.none { isTailscale(it) }) hosts.addView(act.hint(S.t(
            "Unterwegs über mobile Daten: Tailscale auf PC und Handy mit demselben Konto einrichten (Anleitung am PC unter Remote → „Unterwegs“) und einmal zu Hause verbinden.",
            "On the go over mobile data: set up Tailscale on PC and phone with the same account (guide on the PC under Remote → \"On the go\") and connect once at home.",
        )).apply { setTextColor(if (onMobileData()) C.warning else C.muted) }, lp(top = act.dp(8)))
        val lines = client.diagnostics()
        log.text = if (lines.isEmpty()) S.t("Noch keine Versuche.", "No attempts yet.") else lines.takeLast(30).reversed().joinToString("\n")
    }

    private fun copy() {
        val version = try { act.packageManager.getPackageInfo(act.packageName, 0).versionName } catch (_: Exception) { "?" }
        val text = buildString {
            appendLine("GAMEVAULT Remote $version · Android ${android.os.Build.VERSION.RELEASE} · ${android.os.Build.MODEL}")
            appendLine("state=${client.state} host=${client.connectedHost} problem=${client.lastProblem}")
            client.diagnostics().forEach { appendLine(it) }
        }
        (act.getSystemService(Context.CLIPBOARD_SERVICE) as ClipboardManager).setPrimaryClip(ClipData.newPlainText("GAMEVAULT", text))
        toast(S.t("Kopiert", "Copied"))
    }

    private fun onMobileData(): Boolean {
        val cm = act.getSystemService(Context.CONNECTIVITY_SERVICE) as android.net.ConnectivityManager
        val caps = cm.getNetworkCapabilities(cm.activeNetwork) ?: return false
        return caps.hasTransport(android.net.NetworkCapabilities.TRANSPORT_CELLULAR) && !caps.hasTransport(android.net.NetworkCapabilities.TRANSPORT_WIFI)
    }

    private fun isTailscale(h: String): Boolean {
        val p = h.split('.')
        val a = p.getOrNull(0)?.toIntOrNull() ?: return false
        val b = p.getOrNull(1)?.toIntOrNull() ?: return false
        return a == 100 && b in 64..127
    }
}
