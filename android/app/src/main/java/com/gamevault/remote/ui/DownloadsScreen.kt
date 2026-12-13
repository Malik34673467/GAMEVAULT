package com.gamevault.remote.ui

import android.text.InputType
import android.widget.LinearLayout
import android.widget.TextView
import com.gamevault.remote.MainActivity
import com.gamevault.remote.S
import com.gamevault.remote.net.asList
import com.gamevault.remote.net.asMap
import com.gamevault.remote.net.long
import com.gamevault.remote.net.map
import com.gamevault.remote.net.str

/** The PC's GAMEVAULT download manager: watch, add, pause, resume, cancel. */
class DownloadsScreen(act: MainActivity) : Screen(act) {
    private lateinit var list: LinearLayout
    private lateinit var addBox: LinearLayout
    private lateinit var allRow: LinearLayout
    private val rows = HashMap<Long, Pair<Bar, TextView>>()
    private var items: List<Map<String, Any?>> = emptyList()

    override fun topics() = listOf("downloads")

    override fun build() = with(act) {
        body.addView(header("Downloads", S.t("Auf dem PC", "On the PC")))
        body.addView(hint(S.t("Der Download-Manager von GAMEVAULT. Steam- und Epic-Downloads steuern diese Launcher selbst.", "GAMEVAULT's download manager. Steam and Epic downloads are controlled by those launchers.")), lp(top = dp(4)))
        addBox = vbox()
        body.addView(addBox, lp(top = dp(14)))
        allRow = hbox()
        body.addView(allRow, lp(top = dp(10)))
        list = vbox()
        body.addView(list, lp(top = dp(6)))
        Unit
    }

    override fun reload() {
        addBox.removeAllViews()
        if (client.can("downloads")) {
            val url = act.input(S.t("Link einfügen (https://…)", "Paste link (https://…)"), type = InputType.TYPE_CLASS_TEXT or InputType.TYPE_TEXT_VARIATION_URI)
            val cm = act.getSystemService(android.content.Context.CLIPBOARD_SERVICE) as android.content.ClipboardManager
            addBox.addView(act.vbox(16) {
                background = gradient(android.graphics.Color.parseColor("#233B33"), C.card, radius = act.dp(20).toFloat())
                addView(act.hbox {
                    addView(act.iconBubble(Ic.DOWNLOAD, C.success, 38))
                    addView(act.text(S.t("Link auf dem PC laden", "Download a link on the PC"), 15f, C.fg, true).apply { setPadding(act.dp(12), 0, 0, 0) })
                })
                addView(url, lp(top = act.dp(12)))
                addView(act.button(S.t("Aus Zwischenablage einfügen", "Paste from clipboard"), Style.GHOST) {
                    url.setText(cm.primaryClip?.takeIf { it.itemCount > 0 }?.getItemAt(0)?.coerceToText(act)?.toString()?.trim().orEmpty())
                }.apply { minHeight = act.dp(36) }, lp(WRAP, WRAP, top = act.dp(4)))
                addView(act.button(S.t("Auf dem PC herunterladen", "Download on the PC"), Style.PRIMARY) {
                    val u = url.text.toString().trim()
                    if (!u.startsWith("http://") && !u.startsWith("https://")) { toast(S.t("Bitte einen http- oder https-Link eingeben", "Please enter an http or https link")); return@button }
                    call("downloadAdd", mapOf("url" to u)) { url.setText(""); toast(S.t("Zum PC geschickt", "Sent to the PC")); load() }
                }, lp(top = act.dp(10)))
            })
        } else {
            addBox.addView(missingRight(S.t("Dieses Handy darf Downloads nur ansehen.", "This phone may only view downloads.")))
        }
        load()
    }

    private fun load() = call("downloads") { d ->
        items = d.asList().map { it.asMap() }
        render()
    }

    override fun onEvent(event: String, data: Any?) {
        when (event) {
            "downloads" -> {
                val m = data.asMap()
                val p = m.map("progress")
                if (p.isNotEmpty()) {
                    val id = p.long("id") ?: return
                    val (bar, info) = rows[id] ?: return
                    val total = p.long("total")
                    val done = p.long("done") ?: 0
                    bar.value = total?.let { if (it > 0) done.toFloat() / it else null }
                    info.text = progressText(done, total, p.long("speed") ?: 0)
                } else {
                    load()
                }
            }
            "perms" -> reload()
        }
    }

    private fun progressText(done: Long, total: Long?, speed: Long): String {
        val pct = if (total != null && total > 0) " · ${(done * 100 / total)} %" else ""
        val sp = if (speed > 0) " · ${formatBytes(speed)}/s" else ""
        return formatBytes(done) + (total?.let { " / ${formatBytes(it)}" } ?: "") + pct + sp
    }

    private fun render() {
        list.removeAllViews()
        rows.clear()
        allRow.removeAllViews()
        val can = client.can("downloads")
        val active = items.filter { it.str("status") in listOf("queued", "downloading", "paused") }
        if (can && active.isNotEmpty()) {
            if (active.any { it.str("status") != "paused" }) allRow.addView(act.button(S.t("Alle pausieren", "Pause all")) { call("downloadsPauseAll") { load() } }, lp(0, WRAP, weight = 1f))
            if (active.any { it.str("status") == "paused" }) {
                if (allRow.childCount > 0) allRow.addView(act.spacer(1), LinearLayout.LayoutParams(act.dp(10), 1))
                allRow.addView(act.button(S.t("Alle fortsetzen", "Resume all")) { call("downloadsResumeAll") { load() } }, lp(0, WRAP, weight = 1f))
            }
        }
        if (items.isEmpty()) {
            list.addView(act.card { addView(act.text(S.t("Keine Downloads", "No downloads"), 14f, C.fg2)) }, lp(top = act.dp(8)))
            return
        }
        for (d in items.take(60)) {
            val id = d.long("id") ?: continue
            val status = d.str("status") ?: ""
            val (label, color) = when (status) {
                "queued" -> S.t("Wartet", "Waiting") to C.fg2
                "downloading" -> S.t("Lädt", "Downloading") to C.accent2
                "paused" -> S.t("Pausiert", "Paused") to C.warning
                "done" -> S.t("Fertig", "Done") to C.success
                "failed" -> S.t("Fehlgeschlagen", "Failed") to C.danger
                else -> S.t("Abgebrochen", "Cancelled") to C.muted
            }
            val bar = act.bar(if (status == "paused") C.warning else C.success)
            val total = d.long("totalBytes")
            val done = d.long("liveDone") ?: d.long("doneBytes") ?: 0
            bar.value = total?.let { if (it > 0) done.toFloat() / it else null }
            val info = act.hint(progressText(done, total, d.long("speed") ?: 0))
            list.addView(act.card {
                addView(act.hbox {
                    addView(act.iconBubble(if (status == "done") Ic.CHECK else if (status == "failed") Ic.CLOSE else Ic.DOWNLOAD, color, 36))
                    addView(act.text(d.str("fileName") ?: "?", 14.5f, C.fg, true).apply { setPadding(act.dp(10), 0, act.dp(8), 0); maxLines = 2 }, lp(0, WRAP, weight = 1f))
                    addView(act.badge(label, color))
                })
                if (status in listOf("queued", "downloading", "paused")) {
                    addView(bar, lp(MATCH, act.dp(10), top = act.dp(12)))
                    addView(info, lp(top = act.dp(4)))
                    rows[id] = bar to info
                    if (can) addView(act.hbox {
                        if (status == "paused") addView(act.button(S.t("Fortsetzen", "Resume")) { call("downloadResume", mapOf("id" to id)) { load() } }, lp(0, WRAP, weight = 1f))
                        else addView(act.button(S.t("Pausieren", "Pause")) { call("downloadPause", mapOf("id" to id)) { load() } }, lp(0, WRAP, weight = 1f))
                        addView(act.spacer(1), LinearLayout.LayoutParams(act.dp(10), 1))
                        addView(act.button(S.t("Abbrechen", "Cancel"), Style.DANGER) { call("downloadCancel", mapOf("id" to id)) { load() } }, lp(0, WRAP, weight = 1f))
                    }, lp(top = act.dp(10)))
                } else if (status == "failed") {
                    d.str("error")?.let { addView(act.text(it, 12.5f, C.danger), lp(top = act.dp(6))) }
                    if (can) addView(act.button(S.t("Erneut versuchen", "Try again")) { call("downloadResume", mapOf("id" to id)) { load() } }, lp(top = act.dp(8)))
                } else {
                    addView(act.hint(formatBytes(d.long("totalBytes") ?: d.long("doneBytes"))), lp(top = act.dp(4)))
                }
            }, lp(top = act.dp(8)))
        }
    }
}
