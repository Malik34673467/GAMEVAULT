package com.gamevault.remote.ui

import android.app.AlertDialog
import android.graphics.Color
import android.text.Editable
import android.text.TextWatcher
import android.view.Gravity
import android.widget.FrameLayout
import android.widget.HorizontalScrollView
import android.widget.LinearLayout
import com.gamevault.remote.MainActivity
import com.gamevault.remote.S
import com.gamevault.remote.net.asList
import com.gamevault.remote.net.asMap
import com.gamevault.remote.net.bool
import com.gamevault.remote.net.long
import com.gamevault.remote.net.str

/** Games: cover grid of the installed library, programs from the PC, play with one tap. */
class ControlScreen(act: MainActivity) : Screen(act) {
    private lateinit var grid: LinearLayout
    private lateinit var programBox: LinearLayout
    private lateinit var filterRow: LinearLayout
    private var games: List<Map<String, Any?>> = emptyList()
    private var query = ""
    private var filter = "all"

    override fun topics() = listOf("status")

    override fun build() = with(act) {
        body.addView(header(S.t("Spiele", "Games"), "GAMEVAULT"))
        // Search with icon.
        val search = input(S.t("Bibliothek durchsuchen", "Search library")).apply {
            setPadding(dp(44), dp(12), dp(14), dp(12))
            addTextChangedListener(object : TextWatcher {
                override fun afterTextChanged(s: Editable?) { query = s?.toString()?.trim().orEmpty(); showGames() }
                override fun beforeTextChanged(s: CharSequence?, a: Int, b: Int, c: Int) {}
                override fun onTextChanged(s: CharSequence?, a: Int, b: Int, c: Int) {}
            })
        }
        body.addView(frame {
            addView(search)
            addView(icon(Ic.SEARCH, C.muted, 20), FrameLayout.LayoutParams(dp(20), dp(20), Gravity.CENTER_VERTICAL or Gravity.START).apply { leftMargin = dp(14) })
        }, lp(top = dp(14)))
        filterRow = hbox()
        body.addView(HorizontalScrollView(this).apply { isHorizontalScrollBarEnabled = false; addView(filterRow) }, lp(top = dp(12)))
        programBox = vbox()
        body.addView(programBox)
        grid = vbox()
        body.addView(grid, lp(top = dp(8)))
        showFilters()
        Unit
    }

    private fun showFilters() {
        filterRow.removeAllViews()
        val opts = listOf("all" to S.t("Installiert", "Installed"), "fav" to S.t("Favoriten", "Favourites"), "recent" to S.t("Zuletzt gespielt", "Recently played"), "library" to S.t("Ganze Bibliothek", "Whole library"))
        for ((id, label) in opts) {
            val on = id == filter
            filterRow.addView(act.chip(label, if (on) C.onAccent else C.fg2, if (on) C.accent else C.elevated).apply {
                setOnClickListener {
                    val reloadNeeded = (id == "library") != (filter == "library")
                    filter = id
                    showFilters()
                    if (reloadNeeded) reload() else showGames()
                }
            }, LinearLayout.LayoutParams(WRAP, WRAP).apply { rightMargin = act.dp(8) })
        }
    }

    override fun reload() {
        programBox.removeAllViews()
        if (client.can("launch")) {
            client.request("programs") { r ->
                programBox.removeAllViews()
                val list = if (r.ok) r.data.asList().map { it.asMap() } else emptyList()
                if (list.isEmpty()) return@request
                programBox.addView(act.section(S.t("Programme", "Programs")))
                val row = act.hbox()
                for (p in list) {
                    row.addView(act.hbox {
                        setPadding(dp(12), dp(10), dp(16), dp(10))
                        background = rounded(C.card, rad(16), C.line, dp(1))
                        addView(act.icon(Ic.PLAY, C.accent2, 16))
                        addView(act.text(p.str("name") ?: "?", 14f, C.fg, true).apply { setPadding(dp(8), 0, 0, 0) })
                        setOnClickListener {
                            call("launchProgram", mapOf("id" to p.long("id"))) { toast(S.t("${p.str("name")} gestartet", "${p.str("name")} started")) }
                        }
                    }, LinearLayout.LayoutParams(WRAP, WRAP).apply { rightMargin = act.dp(8) })
                }
                programBox.addView(HorizontalScrollView(act).apply { isHorizontalScrollBarEnabled = false; addView(row) })
            }
        }
        call("games", mapOf("all" to (filter == "library"))) { d ->
            games = d.asList().map { it.asMap() }
            showGames()
        }
    }

    override fun onEvent(event: String, data: Any?) {
        if (event == "status") {
            val running = data.asMap()["runningGames"].asList().mapNotNull { it.asMap().long("gameId") }.toSet()
            val changed = games.any { it.bool("running") != running.contains(it.long("id")) }
            if (changed) {
                games = games.map { it + ("running" to running.contains(it.long("id"))) }
                showGames()
            }
        }
        if (event == "perms") reload()
    }

    private fun showGames() {
        if (!::grid.isInitialized) return
        grid.removeAllViews()
        var list = games.filter { query.isEmpty() || (it.str("title") ?: "").contains(query, ignoreCase = true) }
        list = when (filter) {
            "fav" -> list.filter { it.bool("favorite") }
            "recent" -> list.filter { it.str("lastPlayedAt") != null }.sortedByDescending { it.str("lastPlayedAt") }
            else -> list.sortedWith(compareByDescending<Map<String, Any?>> { it.bool("running") }.thenBy { (it.str("title") ?: "").lowercase() })
        }
        if (!client.can("launch")) grid.addView(missingRight(S.t("Dieses Handy darf keine Spiele starten.", "This phone may not launch games.")), lp(top = act.dp(8)))
        if (list.isEmpty()) {
            grid.addView(act.card {
                addView(act.text(if (games.isEmpty()) S.t("Keine installierten Spiele in der Bibliothek.", "No installed games in the library.") else S.t("Nichts gefunden.", "Nothing found."), 14f, C.fg2))
            }, lp(top = act.dp(8)))
            return
        }
        if (Theme.gameLayout == "list") {
            val box = act.card { }
            for ((i, g) in list.take(200).withIndex()) {
                if (i > 0) box.addView(android.view.View(act).apply { setBackgroundColor(C.line) }, LinearLayout.LayoutParams(MATCH, act.dp(1)))
                box.addView(gameRow(g))
            }
            grid.addView(box, lp(top = act.dp(14)))
            return
        }
        // Three covers per row.
        for (rowItems in list.take(150).chunked(3)) {
            val row = act.hbox { gravity = Gravity.TOP }
            for ((i, g) in rowItems.withIndex()) {
                row.addView(gameCell(g), LinearLayout.LayoutParams(0, WRAP, 1f).apply { if (i > 0) leftMargin = act.dp(10) })
            }
            repeat(3 - rowItems.size) { row.addView(act.spacer(1), LinearLayout.LayoutParams(0, 1, 1f).apply { leftMargin = act.dp(10) }) }
            grid.addView(row, lp(top = act.dp(14)))
        }
    }

    /** One game as a list row: small cover, title, platform/playtime, state. */
    private fun gameRow(g: Map<String, Any?>) = act.hbox {
        val id = g.long("id") ?: 0
        val title = g.str("title") ?: "?"
        setPadding(0, act.dp(8 * Theme.space), 0, act.dp(8 * Theme.space))
        val cover = CoverView(act).apply { setImageDrawable(placeholderCover(title, act.rad(10))) }
        if (g.bool("hasCover")) Covers.get(id) { cover.setImageBitmap(it) }
        addView(cover, LinearLayout.LayoutParams(act.dp(44), WRAP))
        addView(act.vbox {
            setPadding(act.dp(12), 0, act.dp(8), 0)
            addView(act.text(title, 14.5f, C.fg, true).apply { maxLines = 1; ellipsize = android.text.TextUtils.TruncateAt.END })
            val pt = g.long("playtimeSeconds") ?: 0
            addView(act.hint(listOfNotNull(
                g.str("platformId")?.replaceFirstChar { it.uppercase() },
                if (pt > 0) formatDuration(pt) else null,
                if (g["installed"] == false) S.t("nicht installiert", "not installed") else null,
            ).joinToString(" · ")))
        }, lp(0, WRAP, weight = 1f))
        if (g.bool("favorite")) addView(act.icon(Ic.STAR, C.warning, 16))
        if (g.bool("running")) addView(act.statusPill(S.t("Läuft", "Running"), C.success), LinearLayout.LayoutParams(WRAP, WRAP).apply { leftMargin = act.dp(8) })
        isClickable = true
        setOnClickListener { details(g) }
    }

    private fun gameCell(g: Map<String, Any?>) = act.vbox {
        val id = g.long("id") ?: 0
        val title = g.str("title") ?: "?"
        val cover = CoverView(act).apply { setImageDrawable(placeholderCover(title, act.rad(14))) }
        if (g.bool("hasCover")) Covers.get(id) { cover.setImageBitmap(it) }
        pressScale()
        addView(act.frame {
            addView(cover)
            if (g.bool("running")) {
                addView(act.statusPill(S.t("Läuft", "Running"), C.success).apply {
                    background = rounded(Color.argb(210, 16, 17, 20), act.rad(20))
                }, FrameLayout.LayoutParams(WRAP, WRAP, Gravity.TOP or Gravity.START).apply { setMargins(act.dp(6), act.dp(6), 0, 0) })
            }
            if (g.bool("favorite")) {
                addView(act.icon(Ic.STAR, C.warning, 16), FrameLayout.LayoutParams(act.dp(16), act.dp(16), Gravity.TOP or Gravity.END).apply { setMargins(0, act.dp(8), act.dp(8), 0) })
            }
        })
        addView(act.text(title, 13f, C.fg, true).apply { maxLines = 2 }, lp(top = act.dp(6)))
        val pt = g.long("playtimeSeconds") ?: 0
        addView(act.hint(listOfNotNull(
            g.str("platformId")?.replaceFirstChar { it.uppercase() },
            if (pt > 0) formatDuration(pt) else null,
            if (g["installed"] == false) S.t("nicht installiert", "not installed") else null,
        ).joinToString(" · ")))
        setOnClickListener { details(g) }
    }

    private fun details(g: Map<String, Any?>) {
        val id = g.long("id") ?: return
        val title = g.str("title") ?: "?"
        val cover = CoverView(act).apply { setImageDrawable(placeholderCover(title, act.dp(14).toFloat())) }
        if (g.bool("hasCover")) Covers.get(id) { cover.setImageBitmap(it) }
        val pt = g.long("playtimeSeconds") ?: 0
        val box = act.hbox {
            gravity = Gravity.TOP
            addView(cover, LinearLayout.LayoutParams(act.dp(96), WRAP))
            addView(act.vbox {
                setPadding(act.dp(14), 0, 0, 0)
                addView(act.text(title, 18f, C.fg, true))
                addView(act.hint(g.str("platformId")?.replaceFirstChar { it.uppercase() } ?: ""), lp(top = act.dp(4)))
                addView(act.text(S.t("Spielzeit: ", "Playtime: ") + (if (pt > 0) formatDuration(pt) else "–"), 13.5f, C.fg2), lp(top = act.dp(10)))
                if (g.bool("running")) addView(act.statusPill(S.t("Läuft gerade", "Running now"), C.success), lp(WRAP, WRAP, top = act.dp(10)))
                if (g["installed"] == false) addView(act.statusPill(S.t("Nicht installiert", "Not installed"), C.muted), lp(WRAP, WRAP, top = act.dp(10)))
            }, lp(0, WRAP, weight = 1f))
        }
        val b = AlertDialog.Builder(act, android.R.style.Theme_DeviceDefault_Dialog_Alert).setView(act.vbox(20) { addView(box) })
        if (client.can("launch") && !g.bool("running") && g["installed"] != false) {
            b.setPositiveButton(S.t("Auf dem PC spielen", "Play on PC")) { _, _ ->
                call("launchGame", mapOf("id" to id)) { toast(S.t("$title wird gestartet", "Starting $title")) }
            }
        }
        if (g.bool("running") && client.can("close")) {
            b.setPositiveButton(S.t("Spiel schließen", "Close game")) { _, _ -> Sheets.closeGame(act, id, title) }
        }
        b.setNegativeButton(S.t("Schließen", "Close"), null).show()
    }
}
