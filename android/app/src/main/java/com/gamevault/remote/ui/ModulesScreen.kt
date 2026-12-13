package com.gamevault.remote.ui

import android.widget.LinearLayout
import com.gamevault.remote.MainActivity
import com.gamevault.remote.S
import com.gamevault.remote.net.RemoteClient
import com.gamevault.remote.net.asList
import com.gamevault.remote.net.asMap
import com.gamevault.remote.net.bool
import com.gamevault.remote.net.list
import com.gamevault.remote.net.long
import com.gamevault.remote.net.map
import com.gamevault.remote.net.str

/** More of GAMEVAULT from the phone: statistics, achievements, save games, rules, Guardian, settings. */
class ModulesScreen(act: MainActivity) : Screen(act) {
    private lateinit var stats: LinearLayout
    private lateinit var achievements: LinearLayout
    private lateinit var saves: LinearLayout
    private lateinit var rules: LinearLayout
    private lateinit var guardian: LinearLayout
    private lateinit var settings: LinearLayout

    override fun build() = with(act) {
        body.addView(backHeader(S.t("PC-Module", "PC modules")))
        body.addView(section(S.t("Statistik", "Statistics")))
        stats = card {}
        body.addView(stats)
        body.addView(section(S.t("Erfolge", "Achievements")))
        achievements = card {}
        body.addView(achievements)
        body.addView(section(S.t("Spielstände sichern", "Back up save games")))
        saves = card {}
        body.addView(saves)
        body.addView(section(S.t("Automatisierungen", "Automations")))
        rules = card {}
        body.addView(rules)
        body.addView(section("Guardian"))
        guardian = card {}
        body.addView(guardian)
        body.addView(section(S.t("GAMEVAULT-Einstellungen", "GAMEVAULT settings")))
        settings = card {}
        body.addView(settings)
        Unit
    }

    override fun onState(state: RemoteClient.State) { if (state == RemoteClient.State.ONLINE) reload() }
    override fun onEvent(event: String, data: Any?) { if (event == "perms") reload() }

    private val mayChange get() = client.can("settings")

    override fun reload() {
        loadStats()
        loadAchievements()
        loadSaves()
        loadRules()
        showGuardian()
        loadSettings()
    }

    private fun kv(box: LinearLayout, label: String, value: String) = box.addView(act.hbox {
        addView(act.text(label, 13.5f, C.fg2), lp(0, WRAP, weight = 1f))
        addView(act.text(value, 13.5f, C.fg, true))
    }, lp(top = act.dp(4)))

    private fun loadStats(): Unit = client.request("stats") { r ->
        stats.removeAllViews()
        if (!r.ok) { stats.addView(act.hint(S.error(r.error))); return@request }
        val d = r.data.asMap()
        val today = d.map("today")
        val week = d.map("week")
        val total = d.map("total")
        kv(stats, S.t("Heute", "Today"), formatDuration(today.long("seconds") ?: 0))
        kv(stats, S.t("Letzte 7 Tage", "Last 7 days"), formatDuration(week.long("seconds") ?: 0) + " · " + S.t("${week.long("games") ?: 0} Spiele", "${week.long("games") ?: 0} games"))
        week.map("mostPlayed").str("title")?.let { kv(stats, S.t("Meistgespielt (7 Tage)", "Most played (7 days)"), it) }
        kv(stats, S.t("Insgesamt", "In total"), formatDuration(total.long("seconds") ?: 0) + " · " + S.t("${total.long("sessions") ?: 0} Sitzungen", "${total.long("sessions") ?: 0} sessions"))
        val lib = total.map("library")
        kv(stats, S.t("Bibliothek", "Library"), S.t("${lib.long("totalGames") ?: 0} Spiele, ${lib.long("installedGames") ?: 0} installiert", "${lib.long("totalGames") ?: 0} games, ${lib.long("installedGames") ?: 0} installed"))
        // Last 7 days as small bars.
        val daily = week.list("daily").map { it.asMap() }
        if (daily.isNotEmpty()) {
            val max = daily.maxOf { it.long("seconds") ?: 0 }.coerceAtLeast(1)
            stats.addView(act.hbox {
                for (b in daily.takeLast(7)) {
                    addView(act.vbox {
                        addView(act.bar().apply { value = (b.long("seconds") ?: 0).toFloat() / max }, lp(top = act.dp(2)))
                        addView(act.text(b.str("key")?.takeLast(2) ?: "", 10.5f, C.muted).apply { gravity = android.view.Gravity.CENTER })
                    }, lp(0, WRAP, weight = 1f).apply { setMargins(act.dp(2), 0, act.dp(2), 0) })
                }
            }, lp(top = act.dp(10)))
        }
    }

    private fun loadAchievements(): Unit = client.request("achievements") { r ->
        achievements.removeAllViews()
        if (!r.ok) { achievements.addView(act.hint(S.error(r.error))); return@request }
        val d = r.data.asMap()
        val unlocked = d.long("unlocked") ?: d.long("unlockedCount")
        val total = d.long("total") ?: d.long("totalCount")
        if (unlocked != null && total != null) kv(achievements, S.t("Freigeschaltet", "Unlocked"), "$unlocked / $total")
        d.long("perfectGames")?.let { kv(achievements, S.t("100-%-Spiele", "100 % games"), "$it") }
        val recent = (d["recent"] ?: d["recentlyUnlocked"]).asList().map { it.asMap() }
        if (recent.isNotEmpty()) {
            achievements.addView(act.text(S.t("Zuletzt", "Latest"), 12f, C.muted, true), lp(top = act.dp(10)))
            for (a in recent.take(6)) {
                achievements.addView(act.text("• " + (a.str("title") ?: a.str("name") ?: "?") + (a.str("gameTitle")?.let { " – $it" } ?: ""), 13f, C.fg2), lp(top = act.dp(3)))
            }
        }
        if (achievements.childCount == 0) achievements.addView(act.hint(S.t("Noch keine Erfolge synchronisiert (am PC unter Erfolge).", "No achievements synced yet (on the PC under Achievements).")))
    }

    private fun loadSaves(): Unit = client.request("saveGames") { r ->
        saves.removeAllViews()
        if (!r.ok) { saves.addView(act.hint(S.error(r.error))); return@request }
        val list = r.data.asList().map { it.asMap() }
        if (list.isEmpty()) { saves.addView(act.hint(S.t("Am PC sind noch keine Spielstand-Ordner eingerichtet (Backups → Spielstände).", "No save folders set up on the PC yet (Backups → Save games)."))); return@request }
        for (g in list.take(30)) {
            val id = g.long("gameId") ?: continue
            val title = g.str("title") ?: "?"
            val sub = S.t("${g.long("backups") ?: 0} Sicherungen", "${g.long("backups") ?: 0} backups")
            saves.addView(act.iconRow(Ic.CHECK, title, sub, C.success, trailing = if (mayChange) act.button(S.t("Sichern", "Back up"), Style.SECONDARY) {
                call("saveBackup", mapOf("gameId" to id)) { toast(S.t("Gesichert: $title", "Backed up: $title")); loadSaves() }
            } else null))
        }
        if (!mayChange) saves.addView(act.hint(S.t("Sichern vom Handy braucht das Recht „Module & Einstellungen“.", "Backing up from the phone needs the 'Modules & settings' right.")), lp(top = act.dp(6)))
    }

    private fun loadRules(): Unit = client.request("rules") { r ->
        rules.removeAllViews()
        if (!r.ok) { rules.addView(act.hint(S.error(r.error))); return@request }
        val list = r.data.asList().map { it.asMap() }
        if (list.isEmpty()) { rules.addView(act.hint(S.t("Am PC gibt es noch keine Regeln (Automatisierung).", "There are no rules on the PC yet (Automation)."))); return@request }
        for (x in list) {
            val id = x.long("id") ?: continue
            val name = x.str("name") ?: "?"
            val allowed = x.bool("phoneAllowed")
            val sub = when {
                !x.bool("enabled") -> S.t("Ausgeschaltet", "Off")
                !allowed -> S.t("Nur am PC (startet Befehle)", "PC only (runs commands)")
                else -> x.str("lastRunAt")?.let { S.t("Zuletzt: ", "Last: ") + it.take(16).replace('T', ' ') } ?: S.t("Bereit", "Ready")
            }
            rules.addView(act.iconRow(Ic.BOLT, name, sub, C.warning, trailing = if (allowed && mayChange) act.button(S.t("Ausführen", "Run"), Style.SECONDARY) {
                confirm(name, S.t("Regel jetzt am PC ausführen?", "Run this rule on the PC now?"), S.t("Ausführen", "Run")) {
                    client.request("ruleRun", mapOf("id" to id), timeoutSec = 60) { res ->
                        if (!res.ok) toast(S.error(res.error))
                        else toast(if (res.data.asMap().bool("ok")) S.t("Ausgeführt", "Done") else S.t("Mit Fehlern: ", "With errors: ") + (res.data.asMap().str("message") ?: ""))
                        loadRules()
                    }
                }
            } else null))
        }
    }

    private fun showGuardian() {
        guardian.removeAllViews()
        guardian.addView(act.hint(S.t("Prüft die Dateien deiner Spiele und Programme auf fehlende oder veränderte Dateien. Ergebnisse siehst du am PC unter Guardian.", "Checks the files of your games and programs for missing or changed files. Results are on the PC under Guardian.")))
        if (mayChange) guardian.addView(act.button(S.t("Schnellprüfung starten", "Start quick check"), Style.SECONDARY) {
            call("guardianScan") { d ->
                toast(if (d.asMap().bool("started")) S.t("Prüfung läuft am PC", "Check running on the PC") else S.t("Am PC läuft schon eine Prüfung", "A check is already running on the PC"))
            }
        }, lp(top = act.dp(10)))
    }

    private fun loadSettings(): Unit = client.request("settingsGet") { r ->
        settings.removeAllViews()
        if (!r.ok) { settings.addView(act.hint(S.error(r.error))); return@request }
        val labels = mapOf(
            "trackingEnabled" to S.t("Spielzeit erfassen", "Track playtime"),
            "notifyAchievements" to S.t("Meldung bei Erfolgen", "Notify on achievements"),
            "notifySessionEnd" to S.t("Meldung nach dem Spielen", "Notify after playing"),
            "notifyUpdates" to S.t("Meldung bei Updates", "Notify on updates"),
            "notifyBackups" to S.t("Meldung bei Sicherungen", "Notify on backups"),
            "notifyDownloads" to S.t("Meldung bei Downloads", "Notify on downloads"),
            "saveBackupAuto" to S.t("Spielstände nach dem Spielen sichern", "Back up saves after playing"),
            "backupAuto" to S.t("GAMEVAULT-Datensicherung automatisch", "Automatic GAMEVAULT backup"),
            "achievementsAutoSync" to S.t("Erfolge automatisch abgleichen", "Sync achievements automatically"),
            "mediaAutoScan" to S.t("Screenshots automatisch suchen", "Find screenshots automatically"),
            "quietWhileGaming" to S.t("Ruhe während des Spielens", "Quiet while gaming"),
        )
        for (x in r.data.asList().map { it.asMap() }) {
            val key = x.str("key") ?: continue
            val value = x["value"] as? Boolean ?: continue
            val row = act.switchRow(labels[key] ?: key, null, value) { on ->
                client.request("settingsSet", mapOf("key" to key, "value" to on)) { res -> if (!res.ok) { toast(S.error(res.error)); loadSettings() } }
            }
            row.enabled(mayChange)
            settings.addView(row)
        }
        if (!mayChange) settings.addView(act.hint(S.t("Ändern vom Handy braucht das Recht „Module & Einstellungen“.", "Changing from the phone needs the 'Modules & settings' right.")), lp(top = act.dp(6)))
    }
}
