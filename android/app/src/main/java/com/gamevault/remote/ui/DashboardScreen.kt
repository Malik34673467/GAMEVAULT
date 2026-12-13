package com.gamevault.remote.ui

import android.widget.LinearLayout
import android.widget.TextView
import com.gamevault.remote.App
import com.gamevault.remote.MainActivity
import com.gamevault.remote.S
import com.gamevault.remote.net.asList
import com.gamevault.remote.net.asMap
import com.gamevault.remote.net.dbl
import com.gamevault.remote.net.list
import com.gamevault.remote.net.long
import com.gamevault.remote.net.map
import com.gamevault.remote.net.str

/** PC System Center: live values, running games, drives and programs. */
class DashboardScreen(act: MainActivity) : Screen(act) {
    private lateinit var pcName: TextView
    private lateinit var pcSub: TextView
    private lateinit var games: LinearLayout
    private lateinit var cpu: Meter
    private lateinit var gpu: Meter
    private lateinit var ram: Meter
    private lateinit var vram: Meter
    private lateinit var temps: TextView
    private lateinit var hwName: TextView
    private lateinit var drives: LinearLayout
    private lateinit var programs: LinearLayout

    override fun topics() = listOf("hw", "status")

    private inner class Meter(label: String) {
        val value: TextView = act.text("–", 15f, C.fg, true)
        val bar = act.bar()
        val view = act.vbox {
            addView(act.hbox {
                addView(act.text(label, 13f, C.fg2), lp(0, WRAP, weight = 1f))
                addView(value)
            })
            addView(bar, lp(MATCH, act.dp(6), top = act.dp(6)))
        }

        fun set(pct: Double?, text: String? = null) {
            value.text = text ?: pct?.let { "${it.toInt()} %" } ?: S.t("nicht verfügbar", "not available")
            bar.value = pct?.let { (it / 100).toFloat() }
            bar.color = when {
                pct == null -> C.muted
                pct >= 90 -> C.danger
                pct >= 75 -> C.warning
                else -> C.accent
            }
        }
    }

    override fun build() = with(act) {
        pcName = title(App.instance.pcName())
        pcSub = hint("")
        body.addView(pcName)
        body.addView(pcSub)

        body.addView(section(S.t("Läuft gerade", "Running now")))
        games = vbox()
        body.addView(card { addView(games) })

        body.addView(section(S.t("Leistung", "Performance")))
        cpu = Meter("CPU")
        gpu = Meter("GPU")
        ram = Meter(S.t("Arbeitsspeicher", "Memory"))
        vram = Meter("VRAM")
        temps = text("", 13f, C.fg2)
        hwName = hint("")
        body.addView(card {
            addView(cpu.view)
            addView(gpu.view, lp(top = dp(14)))
            addView(ram.view, lp(top = dp(14)))
            addView(vram.view, lp(top = dp(14)))
            addView(temps, lp(top = dp(14)))
            addView(hwName, lp(top = dp(4)))
        })

        body.addView(section(S.t("Laufwerke", "Drives")))
        drives = vbox()
        body.addView(card { addView(drives) })

        body.addView(section(S.t("Laufende Programme", "Running programs")))
        programs = vbox()
        body.addView(card {
            addView(programs)
            addView(button(S.t("Aktualisieren", "Refresh")) { loadPrograms() }, lp(top = dp(10)))
        })
        Unit
    }

    override fun reload() {
        pcName.text = App.instance.pcName()
        call("status") { showStatus(it.asMap()) }
        call("hw") { d ->
            val m = d.asMap()
            val info = m.map("info")
            val cpuName = info.map("cpu").str("brand")
            val gpuName = info.list("gpus").firstOrNull().asMap().str("name")
            hwName.text = listOfNotNull(cpuName, gpuName).joinToString(" · ")
            showHw(m.map("sample"))
        }
        call("drives") { showDrives(it.asList()) }
        loadPrograms()
    }

    override fun onEvent(event: String, data: Any?) {
        when (event) {
            "hw" -> showHw(data.asMap())
            "status" -> showStatus(data.asMap())
        }
    }

    private fun showStatus(s: Map<String, Any?>) {
        val up = s.long("uptime")
        pcSub.text = listOfNotNull(
            s.str("os"),
            up?.let { S.t("an seit ${formatDuration(it)}", "up for ${formatDuration(it)}") },
            s.str("version")?.let { "GAMEVAULT $it" },
        ).joinToString(" · ")
        games.removeAllViews()
        val running = s.list("runningGames")
        val dl = s.long("downloadsActive") ?: 0
        if (running.isEmpty()) games.addView(act.text(S.t("Kein Spiel läuft", "No game running"), 14f, C.fg2))
        for (g in running) {
            val m = g.asMap()
            val since = m.long("startedAt")?.let { (System.currentTimeMillis() / 1000 - it).coerceAtLeast(0) }
            games.addView(act.hbox {
                addView(act.dot(C.success))
                addView(act.text(m.str("title") ?: "?", 15f, C.fg, true).apply { setPadding(dp(10), 0, 0, 0) }, lp(0, WRAP, weight = 1f))
                if (since != null) addView(act.hint(formatDuration(since)))
            }, lp(top = act.dp(4)))
        }
        if (dl > 0) games.addView(act.text(S.t("$dl Download(s) aktiv", "$dl download(s) active"), 13f, C.accent2), lp(top = act.dp(8)))
    }

    private fun showHw(s: Map<String, Any?>) {
        if (s.isEmpty()) return
        cpu.set(s.dbl("cpuPct"))
        val total = s.long("ramTotal") ?: 0
        val used = s.long("ramUsed") ?: 0
        ram.set(if (total > 0) used * 100.0 / total else null, "${formatBytes(used)} / ${formatBytes(total)}")
        val g = s.list("gpus").firstOrNull().asMap()
        gpu.set(g.dbl("usagePct"))
        val vt = g.long("vramTotal")
        val vu = g.long("vramUsed")
        vram.set(if (vt != null && vu != null && vt > 0) vu * 100.0 / vt else null, if (vt != null && vu != null) "${formatBytes(vu)} / ${formatBytes(vt)}" else null)
        val gt = g.dbl("tempC")
        val ct = s.dbl("cpuTempC")
        temps.text = S.t("Temperatur", "Temperature") + " – GPU: " + (gt?.let { "${it.toInt()} °C" } ?: S.t("nicht verfügbar", "not available")) +
            " · CPU: " + (ct?.let { "${it.toInt()} °C" } ?: S.t("nicht verfügbar", "not available"))
        temps.setTextColor(if ((gt ?: 0.0) >= 85) C.danger else C.fg2)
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
                    addView(act.text("${m.str("mount") ?: ""}  ${m.str("name") ?: ""}".trim(), 14f, C.fg, true), lp(0, WRAP, weight = 1f))
                    addView(act.hint(S.t("${formatBytes(m.long("free"))} frei von ${formatBytes(m.long("total"))}", "${formatBytes(m.long("free"))} free of ${formatBytes(m.long("total"))}")))
                })
                addView(b, lp(MATCH, act.dp(6), top = act.dp(6)))
            }, lp(top = if (i == 0) 0 else act.dp(12)))
        }
    }

    private fun loadPrograms() {
        call("processes") { d ->
            val m = d.asMap()
            programs.removeAllViews()
            val names = m.list("programs").mapNotNull { it as? String }
            if (names.isEmpty()) programs.addView(act.hint(S.t("Keine Programme mit Fenster gefunden", "No programs with a window found")))
            programs.addView(act.text(names.joinToString("  ·  "), 13.5f, C.fg2))
        }
    }
}
