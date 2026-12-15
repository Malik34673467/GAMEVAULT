package com.gamevault.remote.ui

import android.app.AlertDialog
import android.content.ClipData
import android.content.ClipboardManager
import android.content.Context
import android.graphics.Bitmap
import android.graphics.BitmapFactory
import android.util.Base64
import android.view.View
import android.view.ViewGroup
import android.widget.LinearLayout
import android.widget.Toast
import com.gamevault.remote.App
import com.gamevault.remote.MainActivity
import com.gamevault.remote.S
import com.gamevault.remote.net.asList
import com.gamevault.remote.net.asMap
import com.gamevault.remote.net.str

/** Game covers from the PC, kept for the whole app run. */
object Covers {
    private val cache = HashMap<Long, Bitmap>()
    private val loading = HashMap<Long, MutableList<(Bitmap) -> Unit>>()
    private val missing = HashSet<Long>()

    fun get(id: Long, cb: (Bitmap) -> Unit) {
        cache[id]?.let { cb(it); return }
        if (id in missing) return
        loading[id]?.let { it.add(cb); return }
        loading[id] = mutableListOf(cb)
        App.instance.client.request("cover", mapOf("id" to id)) { r ->
            val waiting = loading.remove(id).orEmpty()
            val bmp = if (r.ok) {
                val b64 = r.data.asMap().str("jpeg")
                val bytes = try { Base64.decode(b64, Base64.DEFAULT) } catch (_: Exception) { null }
                bytes?.let { BitmapFactory.decodeByteArray(it, 0, it.size) }
            } else null
            // "offline"/"timeout" may work later; a missing cover will not.
            if (bmp == null) { if (r.error == "no_cover") missing.add(id); return@request }
            cache[id] = bmp
            waiting.forEach { it(bmp) }
        }
    }
}

/** Wrapping row of small views (chips). */
class FlowLayout(ctx: Context) : ViewGroup(ctx) {
    private val gap = ctx.dp(8)

    override fun onMeasure(widthSpec: Int, heightSpec: Int) {
        val maxW = MeasureSpec.getSize(widthSpec)
        var x = 0
        var y = 0
        var rowH = 0
        for (i in 0 until childCount) {
            val c = getChildAt(i)
            measureChild(c, MeasureSpec.makeMeasureSpec(maxW, MeasureSpec.AT_MOST), MeasureSpec.UNSPECIFIED)
            if (x > 0 && x + c.measuredWidth > maxW) { x = 0; y += rowH + gap; rowH = 0 }
            x += c.measuredWidth + gap
            rowH = maxOf(rowH, c.measuredHeight)
        }
        setMeasuredDimension(maxW, y + rowH)
    }

    override fun onLayout(changed: Boolean, l: Int, t: Int, r: Int, b: Int) {
        val maxW = r - l
        var x = 0
        var y = 0
        var rowH = 0
        for (i in 0 until childCount) {
            val c = getChildAt(i)
            if (x > 0 && x + c.measuredWidth > maxW) { x = 0; y += rowH + gap; rowH = 0 }
            c.layout(x, y, x + c.measuredWidth, y + c.measuredHeight)
            x += c.measuredWidth + gap
            rowH = maxOf(rowH, c.measuredHeight)
        }
    }
}

fun Context.chip(label: String, color: Int = C.fg2, bg: Int = C.elevated) = text(label, 12.5f, color, true).apply {
    setPadding(dp(12), dp(7), dp(12), dp(7))
    background = rounded(bg, rad(14))
}

/** Dialogs used from several screens. */
object Sheets {
    private fun dialog(act: MainActivity, title: String, content: View, block: AlertDialog.Builder.() -> Unit = {}): AlertDialog =
        AlertDialog.Builder(act, android.R.style.Theme_DeviceDefault_Dialog_Alert)
            .setTitle(title)
            .setView(act.vbox(20) { addView(content) })
            .apply(block)
            .show()

    private fun toast(act: MainActivity, s: String) = Toast.makeText(act, s, Toast.LENGTH_SHORT).show()

    /** Shut down / restart / cancel – each confirmed, with 30 s to cancel on the PC. */
    fun power(act: MainActivity) {
        val client = App.instance.client
        if (!client.can("power")) {
            toast(act, S.t("Dieses Handy darf den PC nicht ausschalten – am PC unter Remote freigeben.", "This phone may not switch the PC off – allow it on the PC under Remote."))
            return
        }
        val items = arrayOf(S.t("Herunterfahren", "Shut down"), S.t("Neu starten", "Restart"), S.t("PC sperren", "Lock PC"), S.t("Geplantes Ausschalten abbrechen", "Cancel scheduled shutdown"))
        AlertDialog.Builder(act, android.R.style.Theme_DeviceDefault_Dialog_Alert)
            .setTitle(App.instance.pcName())
            .setItems(items) { _, which ->
                val action = listOf("shutdown", "restart", "lock", "cancel")[which]
                if (action == "lock") {
                    client.request("lockPc") { r -> toast(act, if (r.ok) S.t("PC gesperrt", "PC locked") else S.error(r.error)) }
                    return@setItems
                }
                if (action == "cancel") {
                    client.request("power", mapOf("action" to "cancel")) { r -> toast(act, if (r.ok) S.t("Abgebrochen – der PC bleibt an.", "Cancelled – the PC stays on.") else S.error(r.error)) }
                    return@setItems
                }
                AlertDialog.Builder(act, android.R.style.Theme_DeviceDefault_Dialog_Alert)
                    .setTitle(items[which] + "?")
                    .setMessage(S.t("Der PC wartet 30 Sekunden – so lange kannst du hier oder am PC abbrechen. 5 Sekunden vorher werden alle Programme normal geschlossen (Spiele und Launcher können noch speichern), danach beendet Windows den Rest. Nicht gespeicherte Arbeit kann verloren gehen.", "The PC waits 30 seconds – you can cancel here or on the PC until then. 5 seconds before, all programs are closed normally (games and launchers can still save), then Windows ends the rest. Unsaved work may be lost."))
                    .setPositiveButton(items[which]) { _, _ ->
                        client.request("power", mapOf("action" to action)) { r ->
                            toast(act, if (r.ok) S.t("In 30 Sekunden …", "In 30 seconds …") else S.error(r.error))
                        }
                    }
                    .setNegativeButton(S.t("Abbrechen", "Cancel"), null)
                    .show()
            }
            .show()
    }

    /** Closes a running game: first politely (like clicking X), force only after asking. */
    fun closeGame(act: MainActivity, id: Long, title: String) {
        val client = App.instance.client
        if (!client.can("close")) {
            toast(act, S.t("Dieses Handy darf keine Spiele schließen – am PC unter Remote freigeben.", "This phone may not close games – allow it on the PC under Remote."))
            return
        }
        AlertDialog.Builder(act, android.R.style.Theme_DeviceDefault_Dialog_Alert)
            .setTitle(S.t("$title schließen?", "Close $title?"))
            .setMessage(S.t("Das Spiel wird gebeten, sich zu beenden – wie beim Klick auf X. Speichere vorher, wenn das Spiel nicht automatisch speichert.", "The game is asked to quit – like clicking X. Save first if the game does not save automatically."))
            .setPositiveButton(S.t("Schließen", "Close")) { _, _ ->
                client.request("closeGame", mapOf("id" to id, "force" to false)) { r ->
                    if (!r.ok) { toast(act, S.error(r.error)); return@request }
                    toast(act, S.t("$title wird geschlossen …", "Closing $title …"))
                    // Still running after 10 s → offer to force it.
                    act.contentRoot.postDelayed({
                        client.request("status") { s ->
                            val still = s.data.asMap()["runningGames"].asList().any { (it.asMap()["gameId"] as? Number)?.toLong() == id }
                            if (!still) return@request
                            AlertDialog.Builder(act, android.R.style.Theme_DeviceDefault_Dialog_Alert)
                                .setTitle(S.t("$title reagiert nicht", "$title does not respond"))
                                .setMessage(S.t("Erzwingen beendet das Spiel sofort. Nicht gespeicherter Fortschritt geht verloren.", "Forcing ends the game right away. Unsaved progress is lost."))
                                .setPositiveButton(S.t("Erzwingen", "Force")) { _, _ ->
                                    client.request("closeGame", mapOf("id" to id, "force" to true)) { f -> toast(act, if (f.ok) S.t("Beendet", "Ended") else S.error(f.error)) }
                                }
                                .setNegativeButton(S.t("Warten", "Wait"), null)
                                .show()
                        }
                    }, 10_000)
                }
            }
            .setNegativeButton(S.t("Abbrechen", "Cancel"), null)
            .show()
    }

    /** Exchange text with the PC's clipboard. */
    fun clipboard(act: MainActivity) {
        val client = App.instance.client
        if (!client.can("clipboard")) {
            toast(act, S.t("Dieses Handy darf die Zwischenablage nicht nutzen – am PC unter Remote freigeben.", "This phone may not use the clipboard – allow it on the PC under Remote."))
            return
        }
        val cm = act.getSystemService(Context.CLIPBOARD_SERVICE) as ClipboardManager
        val field = act.input(S.t("Text für den PC", "Text for the PC"), singleLine = false).apply {
            minLines = 3
            setText(cm.primaryClip?.takeIf { it.itemCount > 0 }?.getItemAt(0)?.coerceToText(act)?.toString().orEmpty())
        }
        val box = act.vbox {
            addView(field)
            addView(act.hint(S.t("Vorausgefüllt mit der Zwischenablage des Handys.", "Pre-filled with the phone's clipboard.")), lp(top = act.dp(6)))
        }
        dialog(act, S.t("Zwischenablage", "Clipboard"), box) {
            setPositiveButton(S.t("An PC senden", "Send to PC")) { _, _ ->
                val t = field.text.toString()
                if (t.isNotEmpty()) client.request("clipboardSet", mapOf("text" to t)) { r ->
                    toast(act, if (r.ok) S.t("Liegt jetzt in der Zwischenablage des PCs", "Now on the PC's clipboard") else S.error(r.error))
                }
            }
            setNeutralButton(S.t("Vom PC holen", "Get from PC")) { _, _ ->
                client.request("clipboardGet") { r ->
                    if (!r.ok) { toast(act, S.error(r.error)); return@request }
                    val t = r.data.asMap().str("text").orEmpty()
                    if (t.isEmpty()) toast(act, S.t("Die Zwischenablage des PCs ist leer", "The PC's clipboard is empty"))
                    else {
                        cm.setPrimaryClip(ClipData.newPlainText("GAMEVAULT", t))
                        toast(act, S.t("Auf dem Handy kopiert", "Copied on the phone"))
                    }
                }
            }
            setNegativeButton(S.t("Schließen", "Close"), null)
        }
    }

    fun row(vararg views: View) = views.first().context.hbox {
        for ((i, v) in views.withIndex()) {
            addView(v, LinearLayout.LayoutParams(0, WRAP, 1f).apply { if (i > 0) leftMargin = context.dp(10) })
        }
    }
}
