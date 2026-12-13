package com.gamevault.remote.ui

import android.graphics.Bitmap
import android.graphics.BitmapFactory
import android.text.Editable
import android.text.TextWatcher
import android.util.Base64
import android.view.Gravity
import android.widget.ImageView
import android.widget.LinearLayout
import android.widget.TextView
import com.gamevault.remote.MainActivity
import com.gamevault.remote.S
import com.gamevault.remote.net.asList
import com.gamevault.remote.net.asMap
import com.gamevault.remote.net.bool
import com.gamevault.remote.net.long
import com.gamevault.remote.net.str

/** PC Control: start games and programs, shut down / restart. */
class ControlScreen(act: MainActivity) : Screen(act) {
    private lateinit var powerBox: LinearLayout
    private lateinit var powerState: TextView
    private lateinit var programBox: LinearLayout
    private lateinit var gameBox: LinearLayout
    private var games: List<Map<String, Any?>> = emptyList()
    private var filter = ""
    private val covers = HashMap<Long, Bitmap?>()

    override fun topics() = listOf("status")

    override fun build() = with(act) {
        body.addView(title(S.t("Steuerung", "Control")))
        body.addView(section(S.t("PC ein/aus", "PC power")))
        powerBox = vbox()
        powerState = text("", 13.5f, C.warning)
        body.addView(card {
            addView(powerBox)
            addView(powerState)
        })
        body.addView(section(S.t("Programme", "Programs")))
        programBox = vbox()
        body.addView(programBox)
        body.addView(section(S.t("Spiele", "Games")))
        val search = input(S.t("Spiele durchsuchen", "Search games"))
        search.addTextChangedListener(object : TextWatcher {
            override fun afterTextChanged(s: Editable?) { filter = s?.toString()?.trim().orEmpty(); showGames() }
            override fun beforeTextChanged(s: CharSequence?, a: Int, b: Int, c: Int) {}
            override fun onTextChanged(s: CharSequence?, a: Int, b: Int, c: Int) {}
        })
        body.addView(search)
        gameBox = vbox()
        body.addView(gameBox, lp(top = dp(10)))
        Unit
    }

    override fun reload() {
        buildPower()
        programBox.removeAllViews()
        if (client.can("launch")) {
            call("programs") { d ->
                programBox.removeAllViews()
                val list = d.asList().map { it.asMap() }
                if (list.isEmpty()) programBox.addView(act.card { addView(act.text(S.t("Am PC sind noch keine Programme freigegeben (Remote → Programme fürs Handy).", "No programs approved on the PC yet (Remote → Programs for the phone)."), 13.5f, C.fg2)) })
                val grid = act.vbox()
                for (p in list) {
                    grid.addView(act.button("▶  " + (p.str("name") ?: "?")) {
                        call("launchProgram", mapOf("id" to p.long("id"))) { toast(S.t("${p.str("name")} gestartet", "${p.str("name")} started")) }
                    }, lp(top = act.dp(6)))
                }
                programBox.addView(grid)
            }
        } else {
            programBox.addView(missingRight(S.t("Dieses Handy darf keine Programme starten.", "This phone may not launch programs.")))
        }
        call("games") { d ->
            games = d.asList().map { it.asMap() }.sortedWith(compareByDescending<Map<String, Any?>> { it.bool("running") }.thenByDescending { it.str("lastPlayedAt") ?: "" })
            showGames()
        }
    }

    override fun onEvent(event: String, data: Any?) {
        if (event == "status") {
            val running = data.asMap()["runningGames"].asList().mapNotNull { it.asMap().long("gameId") }.toSet()
            games = games.map { it + ("running" to running.contains(it.long("id"))) }
            showGames()
        }
        if (event == "perms") reload()
    }

    private fun buildPower() {
        powerBox.removeAllViews()
        if (!client.can("power")) {
            powerBox.addView(act.text(S.t("Dieses Handy darf den PC nicht herunterfahren.", "This phone may not shut down the PC."), 13.5f, C.fg2))
            powerBox.addView(act.hint(S.t("Freigeben am PC: Remote → Gerät → „Herunterfahren/Neustart“.", "Allow it on the PC: Remote → device → \"Shut down/restart\".")))
            return
        }
        powerBox.addView(act.hbox {
            addView(act.button(S.t("Herunterfahren", "Shut down"), Style.DANGER) { power("shutdown") }, lp(0, WRAP, weight = 1f))
            addView(act.spacer(1), LinearLayout.LayoutParams(act.dp(10), 1))
            addView(act.button(S.t("Neu starten", "Restart")) { power("restart") }, lp(0, WRAP, weight = 1f))
        })
        powerBox.addView(act.button(S.t("Herunterfahren abbrechen", "Cancel shutdown"), Style.GHOST) {
            call("power", mapOf("action" to "cancel")) { powerState.text = ""; toast(S.t("Abgebrochen – der PC bleibt an.", "Cancelled – the PC stays on.")) }
        }, lp(top = act.dp(6)))
    }

    private fun power(action: String) {
        val shut = action == "shutdown"
        confirm(
            if (shut) S.t("PC herunterfahren?", "Shut down the PC?") else S.t("PC neu starten?", "Restart the PC?"),
            S.t(
                "Nicht gespeicherte Arbeit am PC geht verloren. Der PC wartet 30 Sekunden – so lange kannst du am PC oder hier abbrechen.",
                "Unsaved work on the PC will be lost. The PC waits 30 seconds – you can cancel on the PC or here until then.",
            ),
            if (shut) S.t("Herunterfahren", "Shut down") else S.t("Neu starten", "Restart"),
        ) {
            call("power", mapOf("action" to action)) {
                powerState.text = if (shut) S.t("Der PC fährt in 30 Sekunden herunter.", "The PC shuts down in 30 seconds.")
                else S.t("Der PC startet in 30 Sekunden neu.", "The PC restarts in 30 seconds.")
            }
        }
    }

    private fun showGames() {
        gameBox.removeAllViews()
        val list = games.filter { filter.isEmpty() || (it.str("title") ?: "").contains(filter, ignoreCase = true) }
        if (games.isEmpty()) {
            gameBox.addView(act.hint(S.t("Keine installierten Spiele in der Bibliothek.", "No installed games in the library.")))
            return
        }
        val canLaunch = client.can("launch")
        for (g in list.take(150)) {
            val id = g.long("id") ?: continue
            val img = ImageView(act).apply {
                scaleType = ImageView.ScaleType.CENTER_CROP
                background = rounded(C.elevated, dp(10).toFloat())
                clipToOutline = true
            }
            val running = g.bool("running")
            gameBox.addView(act.hbox {
                background = rounded(C.card, dp(14).toFloat(), if (running) C.success else C.line, dp(1))
                setPadding(dp(10), dp(10), dp(10), dp(10))
                addView(img, LinearLayout.LayoutParams(dp(46), dp(62)))
                addView(act.vbox {
                    setPadding(dp(12), 0, dp(8), 0)
                    addView(act.text(g.str("title") ?: "?", 15f, C.fg, true))
                    val pt = g.long("playtimeSeconds") ?: 0
                    addView(act.hint(listOfNotNull(g.str("platformId")?.replaceFirstChar { it.uppercase() }, if (pt > 0) formatDuration(pt) else null).joinToString(" · ")))
                }, lp(0, WRAP, weight = 1f))
                when {
                    running -> addView(act.badge(S.t("Läuft", "Running"), C.success))
                    canLaunch -> addView(act.button(S.t("Starten", "Play"), Style.PRIMARY) {
                        call("launchGame", mapOf("id" to id)) { toast(S.t("${g.str("title")} wird gestartet", "Starting ${g.str("title")}")) }
                    }.apply { minHeight = dp(38); gravity = Gravity.CENTER })
                }
            }, lp(top = act.dp(8)))
            if (g.bool("hasCover")) loadCover(id, img)
        }
        if (!canLaunch) gameBox.addView(missingRight(S.t("Dieses Handy darf keine Spiele starten.", "This phone may not launch games.")), 0)
    }

    private fun loadCover(id: Long, into: ImageView) {
        if (covers.containsKey(id)) { covers[id]?.let { into.setImageBitmap(it) }; return }
        covers[id] = null
        client.request("cover", mapOf("id" to id)) { r ->
            if (!r.ok) return@request
            val b64 = r.data.asMap().str("jpeg") ?: return@request
            val bytes = try { Base64.decode(b64, Base64.DEFAULT) } catch (_: Exception) { return@request }
            val bmp = BitmapFactory.decodeByteArray(bytes, 0, bytes.size) ?: return@request
            covers[id] = bmp
            into.setImageBitmap(bmp)
        }
    }
}
