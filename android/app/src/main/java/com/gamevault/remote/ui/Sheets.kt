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
    background = rounded(bg, dp(14).toFloat())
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
        val items = arrayOf(S.t("Herunterfahren", "Shut down"), S.t("Neu starten", "Restart"), S.t("Geplantes Ausschalten abbrechen", "Cancel scheduled shutdown"))
        AlertDialog.Builder(act, android.R.style.Theme_DeviceDefault_Dialog_Alert)
            .setTitle(App.instance.pcName())
            .setItems(items) { _, which ->
                val action = listOf("shutdown", "restart", "cancel")[which]
                if (action == "cancel") {
                    client.request("power", mapOf("action" to "cancel")) { r -> toast(act, if (r.ok) S.t("Abgebrochen – der PC bleibt an.", "Cancelled – the PC stays on.") else S.error(r.error)) }
                    return@setItems
                }
                AlertDialog.Builder(act, android.R.style.Theme_DeviceDefault_Dialog_Alert)
                    .setTitle(items[which] + "?")
                    .setMessage(S.t("Nicht gespeicherte Arbeit am PC geht verloren. Der PC wartet 30 Sekunden – so lange kannst du hier oder am PC abbrechen.", "Unsaved work on the PC will be lost. The PC waits 30 seconds – you can cancel here or on the PC until then."))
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
