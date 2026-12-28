package com.gamevault.remote

import android.content.ClipData
import android.content.ClipDescription
import android.content.ClipboardManager
import android.content.Context
import com.gamevault.remote.net.RemoteClient

/**
 * One clipboard for phone and PC – only while it is switched on at the PC and here.
 *
 * PC → phone works any time the phone is connected. Phone → PC only while the app is open:
 * Android does not let apps read the clipboard in the background. Passwords (marked by the
 * password manager) never leave the phone.
 */
object ClipSync {
    private val app get() = App.instance
    private val cm get() = app.getSystemService(Context.CLIPBOARD_SERVICE) as ClipboardManager
    private const val MAX = 100_000

    /** The PC has the sync switched on. */
    var pcOn = false
        private set
    /** What both sides already have, so nothing goes back and forth. */
    private var known: String? = null

    val active: Boolean get() = pcOn && app.store.clipSync && app.client.state == RemoteClient.State.ONLINE && app.client.can("clipboard")

    /** From the login (`fresh = false`) or because it was just switched on at the PC. */
    fun setPc(on: Boolean, fresh: Boolean) {
        pcOn = on
        // Whatever was copied before switching on stays here.
        if (on && (fresh || app.store.clipStamp == 0L)) forgetCurrent()
    }

    fun setHere(on: Boolean) {
        app.store.clipSync = on
        if (on) forgetCurrent()
    }

    private fun forgetCurrent() {
        app.store.clipStamp = stamp() ?: 1L
    }

    /** When the clipboard changed last – can be asked without reading its content. */
    private fun stamp(): Long? = try { cm.primaryClipDescription?.timestamp } catch (_: Exception) { null }

    /** Text from the PC. */
    fun fromPc(text: String) {
        if (!app.store.clipSync) return
        put(text)
    }

    fun put(text: String) {
        known = text
        try {
            cm.setPrimaryClip(ClipData.newPlainText("GAMEVAULT", text))
            stamp()?.let { app.store.clipStamp = it }
        } catch (_: Exception) {
        }
    }

    /** The app is in front: send what was copied since the last look. */
    fun look() {
        if (!active) return
        try {
            val d = cm.primaryClipDescription ?: return
            if (d.timestamp == app.store.clipStamp) return
            app.store.clipStamp = d.timestamp
            if (!d.hasMimeType("text/*") || d.extras?.getBoolean("android.content.extra.IS_SENSITIVE") == true) return
            val text = cm.primaryClip?.takeIf { it.itemCount > 0 }?.getItemAt(0)?.text?.toString() ?: return
            if (text.isBlank() || text.length > MAX || text == known) return
            known = text
            app.client.request("clipboardSet", mapOf("text" to text, "auto" to true)) { r ->
                // Not arrived: try again at the next look.
                if (!r.ok) { known = null; app.store.clipStamp = 1L }
            }
        } catch (_: Exception) {
        }
    }
}
