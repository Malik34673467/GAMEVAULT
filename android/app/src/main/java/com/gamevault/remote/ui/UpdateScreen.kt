package com.gamevault.remote.ui

import android.content.Intent
import android.net.Uri
import android.widget.LinearLayout
import android.widget.TextView
import com.gamevault.remote.MainActivity
import com.gamevault.remote.S
import com.gamevault.remote.Updater

/** "Updates": newest version from GitHub, download and install right in the app. */
class UpdateScreen(act: MainActivity) : Screen(act) {
    override val needsPc = false
    private lateinit var status: TextView
    private lateinit var detail: TextView
    private lateinit var notes: TextView
    private lateinit var bar: Bar
    private lateinit var action: TextView
    private val listener: () -> Unit = { refresh() }

    override fun build() = with(act) {
        body.addView(backHeader(S.t("Updates", "Updates")))
        status = text("", 17f, C.fg, true)
        detail = text("", 13f, C.fg2)
        bar = bar(C.accent)
        action = button(S.t("Aktualisieren", "Update"), Style.PRIMARY) { onAction() }
        body.addView(card {
            addView(status)
            addView(detail, lp(top = dp(4)))
            addView(bar, LinearLayout.LayoutParams(MATCH, dp(6)).apply { topMargin = dp(12) })
            addView(hbox {
                addView(action, lp(0, WRAP, weight = 1f))
                addView(spacer(1), LinearLayout.LayoutParams(dp(8), 1))
                addView(button(S.t("Erneut prüfen", "Check again")) { Updater.check(act, force = true) }, lp(0, WRAP, weight = 1f))
            }, lp(top = dp(14)))
        }, lp(top = dp(14)))

        body.addView(section(S.t("Neu in dieser Version", "New in this version")))
        notes = text("", 13f, C.fg2).apply { setTextIsSelectable(true) }
        body.addView(card { addView(notes) })

        body.addView(section(S.t("Gut zu wissen", "Good to know")))
        body.addView(card {
            addView(hint(S.t(
                "• Die Kopplung mit dem PC bleibt beim Update erhalten.\n" +
                    "• Android fragt beim ersten Mal, ob GAMEVAULT Remote Apps installieren darf.\n" +
                    "• Meldet Play Protect sich, „Weitere Details → Trotzdem installieren“ wählen.\n" +
                    "• Schlüssel dieser App: ${Updater.installedKey(act) ?: "?"}",
                "• The pairing with the PC is kept during the update.\n" +
                    "• The first time Android asks whether GAMEVAULT Remote may install apps.\n" +
                    "• If Play Protect appears, choose \"More details → Install anyway\".\n" +
                    "• Key of this app: ${Updater.installedKey(act) ?: "?"}",
            )))
        })
        Unit
    }

    override fun onShown() {
        Updater.listen(listener)
        Updater.check(act, force = Updater.latest == null)
        refresh()
    }

    override fun onHidden() { Updater.unlisten(listener) }

    private fun onAction() {
        val rel = Updater.latest
        when {
            rel == null -> Updater.check(act, force = true)
            Updater.updateAvailable(act) && rel.apkUrl != null -> Updater.downloadAndInstall(act)
            else -> act.startActivity(Intent(Intent.ACTION_VIEW, Uri.parse(rel.page.ifBlank { "https://github.com/${Updater.REPO}/releases" })))
        }
    }

    private fun refresh() {
        if (!::status.isInitialized) return
        val cur = Updater.currentVersion(act)
        val rel = Updater.latest
        val avail = Updater.updateAvailable(act)
        status.text = when (Updater.phase) {
            Updater.Phase.CHECKING -> S.t("Suche nach Updates …", "Looking for updates …")
            Updater.Phase.DOWNLOADING -> S.t("Lade ${rel?.version} herunter … ${(Updater.progress * 100).toInt()} %", "Downloading ${rel?.version} … ${(Updater.progress * 100).toInt()} %")
            Updater.Phase.INSTALLING -> S.t("Installiere …", "Installing …")
            Updater.Phase.FAILED -> S.t("Das hat nicht geklappt", "That did not work")
            Updater.Phase.IDLE -> when {
                rel == null -> S.t("Noch nicht geprüft", "Not checked yet")
                avail && rel.apkUrl == null -> S.t("Version ${rel.version} – Handy-App wird noch gebaut", "Version ${rel.version} – phone app is still being built")
                avail -> S.t("Version ${rel.version} ist da", "Version ${rel.version} is available")
                else -> S.t("Du hast die neueste Version", "You have the newest version")
            }
        }
        detail.text = listOfNotNull(
            S.t("Installiert: $cur", "Installed: $cur") + (rel?.let { S.t(" · Neueste: ${it.version}", " · Newest: ${it.version}") } ?: ""),
            Updater.message,
        ).joinToString("\n")
        detail.setTextColor(if (Updater.phase == Updater.Phase.FAILED) C.danger else C.fg2)
        bar.visibility = if (Updater.phase == Updater.Phase.DOWNLOADING) android.view.View.VISIBLE else android.view.View.GONE
        bar.value = Updater.progress.toFloat()
        val busy = Updater.phase == Updater.Phase.CHECKING || Updater.phase == Updater.Phase.DOWNLOADING || Updater.phase == Updater.Phase.INSTALLING
        action.text = when {
            rel == null -> S.t("Jetzt prüfen", "Check now")
            avail && rel.apkUrl != null -> S.t("Herunterladen & installieren", "Download & install")
            else -> S.t("Release-Seite öffnen", "Open release page")
        }
        action.enabled(!busy)
        notes.text = rel?.notes?.takeIf { it.isNotBlank() }?.replace("\r", "") ?: S.t("–", "–")
    }
}
