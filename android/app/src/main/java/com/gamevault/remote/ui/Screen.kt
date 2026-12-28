package com.gamevault.remote.ui

import android.app.AlertDialog
import android.view.View
import android.widget.LinearLayout
import android.widget.ScrollView
import android.widget.Toast
import com.gamevault.remote.App
import com.gamevault.remote.MainActivity
import com.gamevault.remote.S
import com.gamevault.remote.net.RemoteClient

/** One tab of the app. Listens to the connection while it is visible. */
abstract class Screen(val act: MainActivity) : RemoteClient.Listener {
    val client: RemoteClient get() = App.instance.client
    val body: LinearLayout = act.vbox(18).apply {
        // Room for the floating navigation bar at the bottom.
        setPadding(act.dp(18), act.dp(10), act.dp(18), act.dp(110))
    }
    /** Pages that only work with the PC show a "not connected" card while offline. */
    open val needsPc = true
    private val scroll by lazy {
        ScrollView(act).apply {
            isFillViewport = true
            isVerticalScrollBarEnabled = false
            addView(body)
        }
    }
    private val offline by lazy { android.widget.FrameLayout(act).apply { visibility = View.GONE } }
    val root: View by lazy {
        android.widget.FrameLayout(act).apply {
            addView(scroll, android.widget.FrameLayout.LayoutParams(MATCH, MATCH))
            addView(offline, android.widget.FrameLayout.LayoutParams(MATCH, MATCH))
        }
    }
    private val stateWatcher = object : RemoteClient.Listener {
        override fun onState(state: RemoteClient.State) = updateOffline(state)
    }

    private fun updateOffline(state: RemoteClient.State) {
        val off = needsPc && state != RemoteClient.State.ONLINE
        if (!off) { offline.visibility = View.GONE; scroll.visibility = View.VISIBLE; return }
        offline.removeAllViews()
        val connecting = state == RemoteClient.State.CONNECTING
        val problem = client.lastProblem
        val card = act.emptyState(
            if (connecting) Ic.WIFI else Ic.LINK,
            if (connecting) S.t("Verbinde mit ${App.instance.pcName()} …", "Connecting to ${App.instance.pcName()} …")
            else S.t("Nicht mit dem PC verbunden", "Not connected to the PC"),
            when {
                App.instance.pausedByPc -> S.t("Der PC hat die Verbindung beendet.", "The PC ended the connection.")
                problem != null && !connecting -> S.problem(problem).replaceFirstChar { it.uppercase() }
                else -> S.t("Diese Seite braucht die Verbindung zum PC.", "This page needs the connection to the PC.")
            },
            act.button(S.t("Jetzt verbinden", "Connect now"), Style.PRIMARY) {
                if (App.instance.pausedByPc) App.instance.resume() else { App.instance.connectIfPaired(); client.kick() }
            },
            act.button(S.t("Verbindung prüfen", "Check connection"), Style.GHOST) { act.openPage(DiagnosticsScreen(act)) },
        )
        offline.addView(card, android.widget.FrameLayout.LayoutParams(MATCH, WRAP, android.view.Gravity.CENTER).apply {
            setMargins(act.dp(18), 0, act.dp(18), act.dp(90))
        })
        offline.visibility = View.VISIBLE
        scroll.visibility = View.GONE
    }
    private var built = false
    private var shown = false

    abstract fun build()
    open fun reload() {}
    open fun onShown() {}
    open fun onHidden() {}
    open fun topics(): List<String> = emptyList()

    fun show() {
        if (!built) { build(); built = true }
        if (shown) return
        shown = true
        root.fadeIn()
        client.addListener(this)
        client.addListener(stateWatcher)
        updateOffline(client.state)
        topics().takeIf { it.isNotEmpty() }?.let { client.subscribe(*it.toTypedArray()) }
        if (client.state == RemoteClient.State.ONLINE) reload()
        onShown()
    }

    fun hide() {
        if (!shown) return
        shown = false
        onHidden()
        client.removeListener(this)
        client.removeListener(stateWatcher)
        // "notify" and "status" stay subscribed for the whole app.
        topics().filter { it != "notify" && it != "status" }.takeIf { it.isNotEmpty() }?.let { client.unsubscribe(*it.toTypedArray()) }
    }

    override fun onWelcome(welcome: Map<String, Any?>) = reload()

    fun toast(s: String) = Toast.makeText(act, s, if (s.length > 60) Toast.LENGTH_LONG else Toast.LENGTH_SHORT).show()

    /** Sends a request; shows the error as a toast. */
    fun call(method: String, params: Map<String, Any?> = emptyMap(), onOk: (Any?) -> Unit = {}) {
        client.request(method, params) { r ->
            if (r.ok) onOk(r.data) else {
                client.noteFailure(method, r.error)
                toast(S.error(r.error))
            }
        }
    }

    /** Big page title with an optional small line above it. */
    fun header(title: String, over: String? = null) = act.vbox {
        if (over != null) addView(act.text(over.uppercase(), 11f, C.muted, true).apply { letterSpacing = 0.12f })
        addView(act.text(title, 26f, C.fg, true), lp(top = if (over != null) act.dp(2) else 0))
    }

    /** Title with a back button – for pages opened from a tab (Files, PC modules). */
    fun backHeader(title: String) = act.vbox {
        addView(act.hbox {
            gravity = android.view.Gravity.CENTER_VERTICAL
            addView(act.button(S.t("‹ Zurück", "‹ Back"), Style.GHOST) { act.closePage() }.apply { setPadding(act.dp(4), act.dp(8), act.dp(12), act.dp(8)) })
        })
        addView(act.text(title, 26f, C.fg, true), lp(top = act.dp(4)))
    }

    fun confirm(title: String, message: String, yes: String, action: () -> Unit) {
        AlertDialog.Builder(act, android.R.style.Theme_DeviceDefault_Dialog_Alert)
            .setTitle(title)
            .setMessage(message)
            .setPositiveButton(yes) { _, _ -> action() }
            .setNegativeButton(S.t("Abbrechen", "Cancel"), null)
            .show()
    }

    /** "This phone may not do that" note, with the place to change it. */
    fun missingRight(text: String) = act.card {
        addView(act.text(text, 13.5f, C.fg2))
        addView(act.hint(S.t("Freigeben am PC: GAMEVAULT → Remote → Gerät → Rechte.", "Allow it on the PC: GAMEVAULT → Remote → device → rights.")), lp(top = act.dp(6)))
    }
}
