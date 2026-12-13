package com.gamevault.remote.ui

import android.view.View
import android.widget.LinearLayout
import android.widget.TextView
import com.gamevault.remote.MainActivity
import com.gamevault.remote.S
import com.gamevault.remote.Transfers
import com.gamevault.remote.net.RemoteClient
import com.gamevault.remote.net.asList
import com.gamevault.remote.net.asMap
import com.gamevault.remote.net.bool
import com.gamevault.remote.net.long
import com.gamevault.remote.net.str

/** Files between phone and PC: send to the PC, download from the PC's shared folder. */
class FilesScreen(act: MainActivity) : Screen(act) {
    private lateinit var browser: LinearLayout
    private lateinit var crumbs: TextView
    private lateinit var list: LinearLayout
    private lateinit var noRight: View
    private var path = ""
    private val onChange: () -> Unit = { renderTransfers() }

    override fun build() = with(act) {
        body.addView(backHeader(S.t("Dateien", "Files")))
        noRight = missingRight(S.t("Dieses Handy darf keine Dateien austauschen.", "This phone may not exchange files."))
        body.addView(noRight, lp(top = dp(12)))

        body.addView(section(S.t("An den PC senden", "Send to the PC")))
        body.addView(card {
            addView(hint(S.t("Landet am PC in Dokumente\\GAMEVAULT\\Vom Handy. Bricht die Verbindung ab, geht es später an derselben Stelle weiter.", "Arrives on the PC in Documents\\GAMEVAULT\\Vom Handy. If the connection drops, it continues at the same point later.")))
            addView(button(S.t("Datei auswählen", "Choose file"), Style.PRIMARY) { act.pickFileForUpload() }, lp(top = dp(10)))
        })

        body.addView(section(S.t("Vom PC laden", "Get from the PC")))
        browser = card {
            crumbs = text("", 13f, C.accent2, true)
            addView(crumbs)
            addView(hint(S.t("Freigegeben ist nur der Ordner Dokumente\\GAMEVAULT\\Freigaben am PC.", "Only the folder Documents\\GAMEVAULT\\Freigaben on the PC is shared.")), lp(top = dp(2)))
            list = vbox()
            addView(list, lp(top = dp(8)))
        }
        body.addView(browser)

        body.addView(section(S.t("Übertragungen", "Transfers")))
        transfers = vbox(0)
        body.addView(transfers)
        Unit
    }

    private lateinit var transfers: LinearLayout

    override fun reload() {
        val ok = client.can("files")
        noRight.visibility = if (ok) View.GONE else View.VISIBLE
        browser.visibility = if (ok) View.VISIBLE else View.GONE
        if (ok) browse(path)
        renderTransfers()
    }

    override fun onState(state: RemoteClient.State) { if (state == RemoteClient.State.ONLINE) reload() }
    override fun onEvent(event: String, data: Any?) { if (event == "perms") reload() }

    override fun onShown() { Transfers.addListener(onChange); renderTransfers() }
    override fun onHidden() = Transfers.removeListener(onChange)

    private fun browse(p: String) {
        client.request("filesList", mapOf("path" to p)) { r ->
            if (!r.ok) { toast(S.error(r.error)); return@request }
            path = p
            crumbs.text = "Freigaben" + if (p.isEmpty()) "" else " / " + p.replace("/", " / ")
            list.removeAllViews()
            if (p.isNotEmpty()) list.addView(act.iconRow(Ic.MORE, "..", S.t("Zurück", "Up"), C.fg2) { browse(p.substringBeforeLast('/', "")) })
            val entries = r.data.asList().map { it.asMap() }
            if (entries.isEmpty()) list.addView(act.hint(S.t("Der Ordner ist leer. Lege am PC Dateien in „Freigaben“, dann kannst du sie hier laden.", "The folder is empty. Put files into 'Freigaben' on the PC to get them here.")))
            for (e in entries) {
                val name = e.str("name") ?: continue
                val rel = e.str("path") ?: continue
                if (e.bool("isDir")) {
                    list.addView(act.iconRow(Ic.MORE, name, S.t("Ordner", "Folder"), C.accent2) { browse(rel) })
                } else {
                    val size = e.long("size") ?: 0
                    list.addView(act.iconRow(Ic.DOWNLOAD, name, formatBytes(size), C.success) {
                        confirm(name, S.t("Auf das Handy laden (${formatBytes(size)})? Die Datei kommt nach Downloads/GAMEVAULT.", "Download to the phone (${formatBytes(size)})? It goes to Downloads/GAMEVAULT."), S.t("Laden", "Download")) {
                            Transfers.download(rel, name, size)
                        }
                    })
                }
            }
        }
    }

    private fun renderTransfers() {
        if (!::transfers.isInitialized) return
        transfers.removeAllViews()
        val all = Transfers.all().reversed()
        if (all.isEmpty()) {
            transfers.addView(act.card { addView(act.hint(S.t("Noch keine Übertragungen.", "No transfers yet."))) })
            return
        }
        for (t in all) transfers.addView(row(t), lp(top = act.dp(8)))
    }

    private fun row(t: Transfers.Item) = act.card {
        val up = t.dir == "up"
        addView(act.hbox {
            addView(act.iconBubble(if (up) Ic.SEND else Ic.DOWNLOAD, if (up) C.accent2 else C.success, 36))
            addView(act.vbox {
                setPadding(act.dp(12), 0, 0, 0)
                addView(act.text(t.name, 14f, C.fg, true).apply { maxLines = 1; ellipsize = android.text.TextUtils.TruncateAt.MIDDLE })
                addView(act.hint(status(t)))
            }, lp(0, WRAP, weight = 1f))
        })
        if (t.state != "done" && t.state != "offered") {
            addView(act.bar(if (t.state == "failed") C.danger else C.accent).apply {
                value = if (t.size > 0) t.done.toFloat() / t.size else null
            }, lp(top = act.dp(10)))
        }
        val buttons = mutableListOf<View>()
        when (t.state) {
            "offered" -> {
                buttons += act.button(S.t("Annehmen", "Accept"), Style.PRIMARY) { Transfers.accept(t.key) }
                buttons += act.button(S.t("Ablehnen", "Decline"), Style.GHOST) { Transfers.remove(t.key) }
            }
            "waiting", "running" -> buttons += act.button(S.t("Pause", "Pause"), Style.SECONDARY) { Transfers.pause(t.key) }
            "paused", "failed" -> {
                buttons += act.button(S.t("Fortsetzen", "Resume"), Style.PRIMARY) { Transfers.resume(t.key) }
                buttons += act.button(S.t("Abbrechen", "Cancel"), Style.GHOST) { Transfers.remove(t.key) }
            }
            "done" -> {
                Transfers.openIntent(t)?.let { i -> buttons += act.button(S.t("Öffnen", "Open"), Style.SECONDARY) { try { act.startActivity(i) } catch (_: Exception) { toast(S.t("Keine App zum Öffnen gefunden", "No app to open it")) } } }
                buttons += act.button(S.t("Aus Liste entfernen", "Remove from list"), Style.GHOST) { Transfers.remove(t.key) }
            }
        }
        if (buttons.isNotEmpty()) addView(Sheets.row(*buttons.toTypedArray()), lp(top = act.dp(10)))
    }

    private fun status(t: Transfers.Item): String {
        val size = formatBytes(t.size)
        return when (t.state) {
            "offered" -> S.t("Vom PC angeboten · $size", "Offered by the PC · $size")
            "hashing" -> S.t("Wird geprüft …", "Checking …")
            "waiting" -> S.t("Wartet · $size", "Waiting · $size")
            "running" -> "${formatBytes(t.done)} / $size"
            "paused" -> if (t.error == "offline") S.t("Pausiert – geht weiter, sobald verbunden", "Paused – continues when connected") else S.t("Pausiert · ${formatBytes(t.done)} / $size", "Paused · ${formatBytes(t.done)} / $size")
            "done" -> if (t.dir == "up") S.t("Am PC gespeichert", "Saved on the PC") + (t.result?.let { " · $it" } ?: "") else S.t("Gespeichert in Downloads/GAMEVAULT", "Saved to Downloads/GAMEVAULT")
            else -> S.t("Fehlgeschlagen", "Failed") + " · " + when (t.error) {
                "checksum" -> S.t("Prüfsumme falsch – beim Fortsetzen neu", "Checksum wrong – starts over on resume")
                "unreadable" -> S.t("Datei nicht lesbar", "File not readable")
                else -> S.error(t.error)
            }
        }
    }
}
