package com.gamevault.remote

import android.Manifest
import android.app.Activity
import android.content.Intent
import android.content.pm.PackageManager
import android.media.projection.MediaProjectionManager
import android.os.Build
import android.os.Bundle
import android.view.Gravity
import android.view.View
import android.widget.FrameLayout
import android.widget.LinearLayout
import android.widget.TextView
import com.gamevault.remote.net.RemoteClient
import com.gamevault.remote.ui.C
import com.gamevault.remote.ui.ControlScreen
import com.gamevault.remote.ui.DashboardScreen
import com.gamevault.remote.ui.DownloadsScreen
import com.gamevault.remote.ui.MATCH
import com.gamevault.remote.ui.MirrorScreen
import com.gamevault.remote.ui.MoreScreen
import com.gamevault.remote.ui.PairScreen
import com.gamevault.remote.ui.Screen
import com.gamevault.remote.ui.Style
import com.gamevault.remote.ui.WRAP
import com.gamevault.remote.ui.button
import com.gamevault.remote.ui.dp
import com.gamevault.remote.ui.hbox
import com.gamevault.remote.ui.lp
import com.gamevault.remote.ui.text
import com.gamevault.remote.ui.vbox
import com.google.zxing.integration.android.IntentIntegrator

class MainActivity : Activity() {
    lateinit var contentRoot: View
        private set
    private lateinit var content: FrameLayout
    private lateinit var banner: LinearLayout
    private lateinit var bannerText: TextView
    private lateinit var nav: LinearLayout
    private var pairScreen: PairScreen? = null
    private var screens: List<Pair<String, Screen>> = emptyList()
    private var current: Screen? = null
    private var tab = 0

    private val stateListener = object : RemoteClient.Listener {
        override fun onState(state: RemoteClient.State) = showBanner(state)
    }

    override fun onCreate(savedInstanceState: Bundle?) {
        super.onCreate(savedInstanceState)
        tab = savedInstanceState?.getInt("tab") ?: 0
        val app = App.instance
        val link = intent?.data?.toString()
        if (app.store.credentials == null || (link != null && link.startsWith("gamevault://pair"))) {
            showPairing()
            link?.let { pairScreen?.pairWith(it) }
        } else {
            showMain()
        }
    }

    override fun onNewIntent(intent: Intent) {
        super.onNewIntent(intent)
        val link = intent.data?.toString() ?: return
        if (link.startsWith("gamevault://pair")) {
            showPairing()
            pairScreen?.pairWith(link)
        }
    }

    override fun onSaveInstanceState(outState: Bundle) {
        super.onSaveInstanceState(outState)
        outState.putInt("tab", tab)
    }

    override fun onResume() {
        super.onResume()
        App.instance.client.kick()
        current?.show()
    }

    override fun onPause() {
        super.onPause()
        current?.hide()
    }

    override fun onDestroy() {
        App.instance.client.removeListener(stateListener)
        super.onDestroy()
    }

    fun showPairing() {
        current?.hide()
        current = null
        App.instance.client.removeListener(stateListener)
        val p = PairScreen(this)
        pairScreen = p
        contentRoot = p.root
        setContentView(p.root)
    }

    fun showMain() {
        pairScreen = null
        val root = vbox {
            setBackgroundColor(C.bg)
            fitsSystemWindows = true
        }
        banner = hbox {
            setBackgroundColor(C.elevated)
            setPadding(dp(16), dp(8), dp(10), dp(8))
            visibility = View.GONE
        }
        bannerText = text("", 13f, C.fg2)
        banner.addView(bannerText, lp(0, WRAP, weight = 1f))
        banner.addView(button(S.t("Erneut versuchen", "Retry"), Style.GHOST) {
            if (App.instance.client.state == RemoteClient.State.DENIED) {
                App.instance.unpair()
                showPairing()
            } else {
                App.instance.connectIfPaired()
                App.instance.client.kick()
            }
        }.apply { minHeight = dp(34) })
        root.addView(banner)
        content = FrameLayout(this)
        root.addView(content, lp(MATCH, 0, weight = 1f))
        nav = hbox {
            setBackgroundColor(C.bg2)
            setPadding(dp(4), dp(4), dp(4), dp(4))
        }
        root.addView(nav)
        screens = listOf(
            S.t("Übersicht", "Overview") to DashboardScreen(this),
            S.t("Steuerung", "Control") to ControlScreen(this),
            "Downloads" to DownloadsScreen(this),
            S.t("Bildschirm", "Screen") to MirrorScreen(this),
            S.t("Mehr", "More") to MoreScreen(this),
        )
        for ((i, s) in screens.withIndex()) {
            nav.addView(text(s.first, 12.5f, C.muted, true).apply {
                gravity = Gravity.CENTER
                setPadding(0, dp(12), 0, dp(12))
                setOnClickListener { select(i) }
            }, lp(0, WRAP, weight = 1f))
        }
        contentRoot = root
        setContentView(root)
        App.instance.client.addListener(stateListener)
        App.instance.connectIfPaired()
        showBanner(App.instance.client.state)
        select(tab.coerceIn(0, screens.size - 1))
    }

    private fun select(i: Int) {
        tab = i
        current?.hide()
        val s = screens[i].second
        current = s
        content.removeAllViews()
        content.addView(s.root, FrameLayout.LayoutParams(MATCH, MATCH))
        s.show()
        for (k in 0 until nav.childCount) {
            val v = nav.getChildAt(k) as TextView
            v.setTextColor(if (k == i) C.fg else C.muted)
            v.background = if (k == i) com.gamevault.remote.ui.rounded(C.elevated, dp(12).toFloat()) else null
        }
    }

    private fun showBanner(state: RemoteClient.State) {
        if (!::banner.isInitialized) return
        val pc = App.instance.pcName()
        banner.visibility = if (state == RemoteClient.State.ONLINE) View.GONE else View.VISIBLE
        bannerText.text = when (state) {
            RemoteClient.State.CONNECTING -> S.t("Verbinde mit $pc …", "Connecting to $pc …")
            RemoteClient.State.OFFLINE -> S.t("$pc nicht erreichbar – PC an und im gleichen WLAN?", "$pc not reachable – PC on and on the same Wi-Fi?")
            RemoteClient.State.DENIED -> S.t("Der PC kennt dieses Handy nicht mehr. Bitte neu koppeln.", "The PC no longer knows this phone. Please pair again.")
            RemoteClient.State.ONLINE -> ""
        }
        bannerText.setTextColor(if (state == RemoteClient.State.DENIED) C.danger else C.fg2)
    }

    // ----- QR, screen capture, permissions ------------------------------------------

    fun scanQr() {
        IntentIntegrator(this)
            .setDesiredBarcodeFormats(IntentIntegrator.QR_CODE)
            .setPrompt(S.t("QR-Code von der Remote-Seite am PC scannen", "Scan the QR code from the Remote page on the PC"))
            .setBeepEnabled(false)
            .setOrientationLocked(false)
            .initiateScan()
    }

    fun requestScreenCapture() {
        val mpm = getSystemService(MEDIA_PROJECTION_SERVICE) as MediaProjectionManager
        askNotificationPermission()
        @Suppress("DEPRECATION")
        startActivityForResult(mpm.createScreenCaptureIntent(), REQ_CAPTURE)
    }

    fun askNotificationPermission() {
        if (Build.VERSION.SDK_INT >= 33 && checkSelfPermission(Manifest.permission.POST_NOTIFICATIONS) != PackageManager.PERMISSION_GRANTED) {
            requestPermissions(arrayOf(Manifest.permission.POST_NOTIFICATIONS), REQ_NOTIFY)
        }
    }

    @Deprecated("Activity result API of the platform")
    override fun onActivityResult(requestCode: Int, resultCode: Int, data: Intent?) {
        if (requestCode == REQ_CAPTURE) {
            if (resultCode == RESULT_OK && data != null) {
                MirrorService.start(this, resultCode, data)
                contentRoot.postDelayed({ (current as? MirrorScreen)?.refresh() }, 800)
            }
            return
        }
        val r = IntentIntegrator.parseActivityResult(requestCode, resultCode, data)
        if (r != null) {
            r.contents?.let { pairScreen?.pairWith(it) }
            return
        }
        @Suppress("DEPRECATION")
        super.onActivityResult(requestCode, resultCode, data)
    }

    companion object {
        private const val REQ_CAPTURE = 41
        private const val REQ_NOTIFY = 42
    }
}
