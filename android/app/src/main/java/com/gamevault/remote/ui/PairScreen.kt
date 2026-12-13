package com.gamevault.remote.ui

import android.app.AlertDialog
import android.os.Build
import android.provider.Settings
import android.text.InputType
import android.view.Gravity
import android.widget.ImageView
import android.widget.LinearLayout
import android.widget.ScrollView
import android.widget.TextView
import com.gamevault.remote.App
import com.gamevault.remote.MainActivity
import com.gamevault.remote.R
import com.gamevault.remote.S
import com.gamevault.remote.net.Discovery
import com.gamevault.remote.net.FoundPc
import com.gamevault.remote.net.PairingFailed
import com.gamevault.remote.net.PairingInfo
import com.gamevault.remote.net.PinnedTrustManager
import com.gamevault.remote.net.RemoteClient
import com.gamevault.remote.net.WebSocket

/** First start: pair with the PC by QR code (or by hand without a camera). */
class PairScreen(private val act: MainActivity) {
    private val body = act.vbox(22)
    val root = ScrollView(act).apply { isFillViewport = true; fitsSystemWindows = true; setBackgroundColor(C.bg); addView(body) }
    private val status: TextView = act.text("", 14f, C.fg2)
    private val manualBox: LinearLayout = act.vbox()
    @Volatile private var busy = false

    init {
        with(act) {
            body.gravity = Gravity.CENTER_HORIZONTAL
            body.addView(ImageView(act).apply { setImageResource(R.mipmap.ic_launcher) }, LinearLayout.LayoutParams(dp(84), dp(84)).apply { topMargin = dp(30) })
            body.addView(title("GAMEVAULT Remote").apply { gravity = Gravity.CENTER }, lp(top = dp(16)))
            body.addView(text(S.t("Steuere deinen Gaming-PC vom Handy aus.", "Control your gaming PC from your phone."), 15f, C.fg2).apply { gravity = Gravity.CENTER }, lp(top = dp(6)))
            body.addView(card {
                addView(text(S.t("So koppelst du:", "How to pair:"), 14.5f, C.fg, true))
                addView(text(S.t(
                    "1. Am PC in GAMEVAULT: Remote → „Remote aktivieren“ → „Handy koppeln“.\n2. Handy und PC im gleichen WLAN.\n3. QR-Code scannen und am PC bestätigen.",
                    "1. On the PC in GAMEVAULT: Remote → \"Enable Remote\" → \"Pair phone\".\n2. Phone and PC on the same Wi-Fi.\n3. Scan the QR code and confirm on the PC.",
                ), 13.5f, C.fg2), lp(top = dp(6)))
            }, lp(top = dp(24)))
            body.addView(button(S.t("QR-Code scannen", "Scan QR code"), Style.PRIMARY) { if (!busy) act.scanQr() }, lp(top = dp(18)))
            body.addView(button(S.t("Ohne Kamera verbinden", "Connect without camera")) { if (!busy) showManual() }, lp(top = dp(10)))
            body.addView(status, lp(top = dp(16)))
            body.addView(manualBox, lp(top = dp(8)))
        }
    }

    private fun deviceName(): String =
        Settings.Global.getString(act.contentResolver, "device_name")?.takeIf { it.isNotBlank() }
            ?: "${Build.MANUFACTURER.replaceFirstChar { it.uppercase() }} ${Build.MODEL}"

    fun setStatus(s: String, color: Int = C.fg2) {
        status.text = s
        status.setTextColor(color)
    }

    /** From the QR code or a gamevault:// link. */
    fun pairWith(uri: String) {
        val info = PairingInfo.parse(uri)
        if (info == null) {
            setStatus(S.t("Das ist kein GAMEVAULT-Kopplungscode.", "This is not a GAMEVAULT pairing code."), C.danger)
            return
        }
        run(info, PinnedTrustManager(info.fp))
    }

    private fun run(info: PairingInfo, trust: PinnedTrustManager) {
        if (busy) return
        busy = true
        setStatus(S.t("Verbinde mit ${info.pc} …", "Connecting to ${info.pc} …"))
        Thread {
            try {
                val creds = RemoteClient.pair(info, deviceName(), "${Build.MANUFACTURER} ${Build.MODEL}", trust) {
                    act.runOnUiThread { setStatus(S.t("Bitte jetzt am PC auf „Erlauben“ klicken …", "Now click \"Allow\" on the PC …"), C.accent2) }
                }
                act.runOnUiThread {
                    busy = false
                    App.instance.store.credentials = creds
                    App.instance.paired()
                    act.askNotificationPermission()
                    act.showMain()
                }
            } catch (e: PairingFailed) {
                act.runOnUiThread { busy = false; setStatus(S.error(e.reason), C.danger) }
            } catch (e: Exception) {
                act.runOnUiThread {
                    busy = false
                    setStatus(S.t(
                        "PC nicht erreichbar. Ist Remote am PC eingeschaltet, sind beide im gleichen WLAN und hat die Windows-Firewall GAMEVAULT erlaubt?",
                        "PC not reachable. Is Remote turned on, are both on the same Wi-Fi and did the Windows firewall allow GAMEVAULT?",
                    ), C.danger)
                }
            }
        }.start()
    }

    // ----- Without camera ------------------------------------------------------------

    private fun showManual() {
        manualBox.removeAllViews()
        val found = act.vbox()
        manualBox.addView(act.card {
            addView(act.text(S.t("PCs im Netzwerk", "PCs on the network"), 14.5f, C.fg, true))
            addView(found, lp(top = act.dp(6)))
            addView(act.button(S.t("Erneut suchen", "Search again")) { search(found) }, lp(top = act.dp(10)))
        })
        val addr = act.input(S.t("Oder Adresse, z. B. 192.168.178.24:47820", "Or address, e.g. 192.168.178.24:47820"), type = InputType.TYPE_CLASS_TEXT or InputType.TYPE_TEXT_VARIATION_URI)
        manualBox.addView(act.card {
            addView(addr)
            addView(act.button(S.t("Mit Adresse verbinden", "Connect by address")) {
                val t = addr.text.toString().trim()
                val host = t.substringBefore(':')
                val port = t.substringAfter(':', "47820").toIntOrNull() ?: 47820
                if (host.isNotEmpty()) byAddress(host, port)
            }, lp(top = act.dp(10)))
        }, lp(top = act.dp(10)))
        search(found)
    }

    private fun search(into: LinearLayout) {
        into.removeAllViews()
        into.addView(act.hint(S.t("Suche …", "Searching …")))
        Thread {
            val list = try { Discovery.find() } catch (_: Exception) { emptyList() }
            act.runOnUiThread {
                into.removeAllViews()
                if (list.isEmpty()) into.addView(act.hint(S.t("Kein PC gefunden. Ist Remote am PC eingeschaltet?", "No PC found. Is Remote turned on on the PC?")))
                for (pc in list) into.addView(act.button("${pc.pc}  ·  ${pc.host}") { askCode(pc) }, lp(top = act.dp(6)))
            }
        }.start()
    }

    /** Address typed in: read the certificate first so the user can compare it. */
    private fun byAddress(host: String, port: Int) {
        setStatus(S.t("Verbinde …", "Connecting …"))
        Thread {
            val rec = PinnedTrustManager(null)
            val fp = try { WebSocket.connect(host, port, rec, 5000).close(); rec.seen } catch (_: Exception) { rec.seen }
            act.runOnUiThread {
                if (fp == null) setStatus(S.t("Unter dieser Adresse antwortet kein GAMEVAULT.", "No GAMEVAULT answers at this address."), C.danger)
                else { setStatus(""); askCode(FoundPc(host, port, fp, host)) }
            }
        }.start()
    }

    /** Code entry + fingerprint check (protects against a fake "PC" in the network). */
    private fun askCode(pc: FoundPc) {
        val box = act.vbox(20)
        val code = act.input(S.t("Code vom PC (12 Zeichen)", "Code from the PC (12 characters)"))
        box.addView(code)
        box.addView(act.text(S.t(
            "Vergleiche das Zertifikat mit der Remote-Seite am PC:\n",
            "Compare the certificate with the Remote page on the PC:\n",
        ) + pc.fp.take(24).chunked(4).joinToString(" ") + " …", 13f, C.fg2), lp(top = act.dp(10)))
        AlertDialog.Builder(act, android.R.style.Theme_DeviceDefault_Dialog_Alert)
            .setTitle(pc.pc)
            .setView(box)
            .setPositiveButton(S.t("Koppeln", "Pair")) { _, _ ->
                val c = code.text.toString().replace(" ", "").lowercase()
                if (c.length != 12) { setStatus(S.t("Der Code hat 12 Zeichen.", "The code has 12 characters."), C.danger); return@setPositiveButton }
                run(PairingInfo(pc.pc, listOf(pc.host), pc.port, pc.fp, c), PinnedTrustManager(pc.fp))
            }
            .setNegativeButton(S.t("Abbrechen", "Cancel"), null)
            .show()
    }
}
