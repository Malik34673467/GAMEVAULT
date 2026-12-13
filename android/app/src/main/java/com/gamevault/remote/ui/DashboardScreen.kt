package com.gamevault.remote.ui

import android.graphics.Color
import android.graphics.drawable.GradientDrawable
import android.widget.FrameLayout
import android.widget.ImageView
import android.widget.LinearLayout
import android.widget.TextView
import com.gamevault.remote.App
import com.gamevault.remote.MainActivity
import com.gamevault.remote.S
import com.gamevault.remote.net.RemoteClient
import com.gamevault.remote.net.asList
import com.gamevault.remote.net.asMap
import com.gamevault.remote.net.dbl
import com.gamevault.remote.net.list
import com.gamevault.remote.net.long
import com.gamevault.remote.net.map
import com.gamevault.remote.net.str

/** Home: the PC at a glance – live values, quick actions, what is running. */
class DashboardScreen(act: MainActivity) : Screen(act) {
    private lateinit var titleView: TextView
    private lateinit var pill: FrameLayout
    private lateinit var pcSub: TextView
    private lateinit var cpu: RingView
    private lateinit var gpu: RingView
    private lateinit var ram: RingView
    private lateinit var chips: FlowLayout
    private lateinit var nowBox: LinearLayout
    private lateinit var drives: LinearLayout
    private lateinit var programs: FlowLayout
    private var hwName = ""

    override fun topics() = listOf("hw", "status")

    override fun build() = with(act) {
        val top = hbox {
            addView(header(App.instance.pcName(), "GAMEVAULT").also { titleView = it.getChildAt(1) as TextView }, lp(0, WRAP, weight = 1f))
            pill = FrameLayout(context)
            addView(pill)
        }
        body.addView(top)

        // Hero card with the three gauges.
        pcSub = text("", 13f, Color.argb(200, 255, 255, 255))
        cpu = RingView(this, "CPU")
        gpu = RingView(this, "GPU")
        ram = RingView(this, "RAM")
        chips = FlowLayout(this)
        body.addView(vbox(18) {
            background = gradient(Color.parseColor("#6A47F0"), Color.parseColor("#2E2170"), Color.parseColor("#1C1F25"), radius = dp(26).toFloat())
            elevation = dp(6).toFloat()
            addView(hbox {
                addView(iconBubble(Ic.SCREEN, Color.WHITE, 40))
                addView(vbox {
                    setPadding(dp(12), 0, 0, 0)
                    addView(text(S.t("Dein PC", "Your PC"), 12f, Color.argb(190, 255, 255, 255), true))
                    addView(pcSub)
                }, lp(0, WRAP, weight = 1f))
            })
            addView(hbox {
                for (r in listOf(cpu, gpu, ram)) addView(r, LinearLayout.LayoutParams(0, WRAP, 1f).apply { setMargins(dp(4), 0, dp(4), 0) })
            }, lp(top = dp(16)))
            addView(chips, lp(top = dp(14)))
        }, lp(top = dp(16)))

        // Quick actions.
        body.addView(hbox {
            val tiles = listOf(
                tile(Ic.SCREEN, S.t("Bildschirm", "Screen"), C.accent2) { act.selectTab(3) },
                tile(Ic.CLIPBOARD, S.t("Ablage", "Clipboard"), Color.parseColor("#4FC3F7")) { Sheets.clipboard(act) },
                tile(Ic.DOWNLOAD, "Downloads", C.success) { act.selectTab(2) },
                tile(Ic.POWER, S.t("Ein/Aus", "Power"), C.danger) { Sheets.power(act) },
            )
            for ((i, t) in tiles.withIndex()) addView(t, LinearLayout.LayoutParams(0, WRAP, 1f).apply { if (i > 0) leftMargin = dp(10) })
        }, lp(top = dp(14)))

        body.addView(section(S.t("Läuft gerade", "Playing now")))
        nowBox = vbox()
        body.addView(nowBox)

        body.addView(section(S.t("Laufwerke", "Drives")))
        drives = vbox()
        body.addView(card { addView(drives) })

        body.addView(hbox {
            addView(section(S.t("Offene Programme", "Open programs")), lp(0, WRAP, weight = 1f))
            addView(icon(Ic.RESTART, C.muted, 20).apply {
                setPadding(dp(2), dp(2), dp(2), dp(2))
                setOnClickListener { loadPrograms() }
                contentDescription = S.t("Aktualisieren", "Refresh")
            })
        })
        programs = FlowLayout(this)
        body.addView(programs)
        showPill()
        Unit
    }

    override fun reload() {
        titleView.text = App.instance.pcName()
        showPill()
        call("status") { showStatus(it.asMap()) }
        call("hw") { d ->
            val m = d.asMap()
            val info = m.map("info")
            hwName = listOfNotNull(info.map("cpu").str("brand"), info.list("gpus").firstOrNull().asMap().str("name")).joinToString(" · ")
            showHw(m.map("sample"))
        }
        call("drives") { showDrives(it.asList()) }
        loadPrograms()
    }

    override fun onState(state: RemoteClient.State) = showPill()

    override fun onEvent(event: String, data: Any?) {
        when (event) {
            "hw" -> showHw(data.asMap())
            "status" -> showStatus(data.asMap())
        }
    }

    private fun showPill() {
        if (!::pill.isInitialized) return
        pill.removeAllViews()
        val (label, color) = when (client.state) {
            RemoteClient.State.ONLINE -> S.t("Online", "Online") to C.success
            RemoteClient.State.CONNECTING -> S.t("Verbinde", "Connecting") to C.warning
            else -> S.t("Offline", "Offline") to C.muted
        }
        pill.addView(act.statusPill(label, color))
    }

    private fun showStatus(s: Map<String, Any?>) {
        val up = s.long("uptime")
        pcSub.text = listOfNotNull(s.str("os"), up?.let { S.t("an seit ${formatDuration(it)}", "up ${formatDuration(it)}") }).joinToString(" · ")
        nowBox.removeAllViews()
        val running = s.list("runningGames").map { it.asMap() }
        if (running.isEmpty()) {
            nowBox.addView(act.card {
                addView(act.hbox {
                    addView(act.iconBubble(Ic.GAMEPAD, C.muted, 44))
                    addView(act.vbox {
                        setPadding(act.dp(12), 0, act.dp(8), 0)
                        addView(act.text(S.t("Kein Spiel läuft", "No game running"), 15f, C.fg, true))
                        addView(act.hint(S.t("Starte eins direkt vom Handy.", "Start one right from your phone.")))
                    }, lp(0, WRAP, weight = 1f))
                    addView(act.button(S.t("Spiele", "Games"), Style.PRIMARY) { act.selectTab(1) }.apply { minHeight = act.dp(38) })
                })
            })
        }
        for (g in running) {
            val id = g.long("gameId") ?: continue
            val since = g.long("startedAt")?.let { (System.currentTimeMillis() / 1000 - it).coerceAtLeast(0) }
            val cover = ImageView(act).apply {
                scaleType = ImageView.ScaleType.CENTER_CROP
                clipToOutline = true
                background = placeholderCover(g.str("title") ?: "?", act.dp(12).toFloat())
            }
            Covers.get(id) { cover.setImageBitmap(it) }
            nowBox.addView(act.hbox {
                setPadding(act.dp(12), act.dp(12), act.dp(14), act.dp(12))
                background = gradient(Color.parseColor("#1F3B2E"), C.card, radius = act.dp(18).toFloat(), orientation = GradientDrawable.Orientation.LEFT_RIGHT)
                addView(cover, LinearLayout.LayoutParams(act.dp(52), act.dp(70)))
                addView(act.vbox {
                    setPadding(act.dp(14), 0, act.dp(8), 0)
                    addView(act.statusPill(S.t("Läuft", "Running"), C.success))
                    addView(act.text(g.str("title") ?: "?", 17f, C.fg, true), lp(top = act.dp(6)))
                    if (since != null) addView(act.hint(S.t("seit ${formatDuration(since)}", "for ${formatDuration(since)}")))
                }, lp(0, WRAP, weight = 1f))
                if (client.can("close")) addView(act.button(S.t("Schließen", "Close"), Style.GHOST) { Sheets.closeGame(act, id, g.str("title") ?: "?") }.apply { minHeight = act.dp(36) })
            }, lp(top = act.dp(8)))
        }
        val dl = s.long("downloadsActive") ?: 0
        if (dl > 0) nowBox.addView(act.chip(S.t("$dl Download(s) aktiv", "$dl download(s) active"), C.accent2).apply { setOnClickListener { act.selectTab(2) } }, lp(WRAP, WRAP, top = act.dp(10)))
    }

    private fun showHw(s: Map<String, Any?>) {
        if (s.isEmpty()) return
        cpu.set(s.dbl("cpuPct"))
        val total = s.long("ramTotal") ?: 0
        val used = s.long("ramUsed") ?: 0
        ram.set(if (total > 0) used * 100.0 / total else null)
        val g = s.list("gpus").firstOrNull().asMap()
        gpu.set(g.dbl("usagePct"))
        chips.removeAllViews()
        val white = Color.argb(30, 255, 255, 255)
        val gt = g.dbl("tempC")
        chips.addView(act.chip("GPU " + (gt?.let { "${it.toInt()} °C" } ?: "– °C"), if ((gt ?: 0.0) >= 85) C.danger else Color.WHITE, white))
        val vt = g.long("vramTotal")
        val vu = g.long("vramUsed")
        if (vt != null && vu != null) chips.addView(act.chip("VRAM ${formatBytes(vu)} / ${formatBytes(vt)}", Color.WHITE, white))
        chips.addView(act.chip("RAM ${formatBytes(used)} / ${formatBytes(total)}", Color.WHITE, white))
        s.dbl("cpuTempC")?.let { chips.addView(act.chip("CPU ${it.toInt()} °C", Color.WHITE, white)) }
        if (hwName.isNotEmpty()) chips.addView(act.text(hwName, 11.5f, Color.argb(170, 255, 255, 255)))
    }

    private fun showDrives(list: List<Any?>) {
        drives.removeAllViews()
        if (list.isEmpty()) drives.addView(act.hint(S.t("Keine Laufwerke gefunden", "No drives found")))
        for ((i, d) in list.withIndex()) {
            val m = d.asMap()
            val pct = m.dbl("usedPct") ?: 0.0
            val b = act.bar(if (pct >= 90) C.danger else if (pct >= 80) C.warning else C.accent)
            b.value = (pct / 100).toFloat()
            drives.addView(act.vbox {
                addView(act.hbox {
                    addView(act.text(m.str("mount") ?: m.str("name") ?: "", 14.5f, C.fg, true), lp(0, WRAP, weight = 1f))
                    addView(act.hint(S.t("${formatBytes(m.long("free"))} frei", "${formatBytes(m.long("free"))} free")))
                })
                addView(b, lp(MATCH, act.dp(8), top = act.dp(8)))
                addView(act.hint(S.t("von ${formatBytes(m.long("total"))}", "of ${formatBytes(m.long("total"))}")), lp(top = act.dp(4)))
            }, lp(top = if (i == 0) 0 else act.dp(14)))
        }
    }

    private fun loadPrograms() {
        call("processes") { d ->
            programs.removeAllViews()
            val names = d.asMap().list("programs").mapNotNull { it as? String }
            if (names.isEmpty()) programs.addView(act.hint(S.t("Keine Programme mit Fenster", "No programs with a window")))
            for (n in names.take(40)) programs.addView(act.chip(n.removeSuffix(".exe")))
        }
    }
}
