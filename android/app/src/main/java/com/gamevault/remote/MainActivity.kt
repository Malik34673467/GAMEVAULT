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
import android.widget.ImageView
import android.widget.LinearLayout
import android.widget.TextView
import com.gamevault.remote.net.RemoteClient
import com.gamevault.remote.ui.C
import com.gamevault.remote.ui.ControlScreen
import com.gamevault.remote.ui.DashboardScreen
import com.gamevault.remote.ui.DownloadsScreen
import com.gamevault.remote.ui.Ic
import com.gamevault.remote.ui.IconDrawable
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
import com.gamevault.remote.ui.rounded
import com.gamevault.remote.ui.lp
import com.gamevault.remote.ui.text
import com.gamevault.remote.ui.vbox
import com.gamevault.remote.scan.ScanActivity

class MainActivity : Activity() {
    lateinit var contentRoot: View
        private set
    private lateinit var content: FrameLayout
    private lateinit var banner: LinearLayout
    private lateinit var bannerText: TextView
    private lateinit var nav: LinearLayout
    private var pairScreen: PairScreen? = null
    private var screens: List<Triple<String, Ic, Screen>> = emptyList()
    private var current: Screen? = null
    /** A page opened from a tab (Files, PC modules) – Back returns to the tab. */
    private var page: Screen? = null
    private var tab = 0

    private val stateListener = object : RemoteClient.Listener {
        override fun onState(state: RemoteClient.State) = showBanner(state)
    }

    override fun onCreate(savedInstanceState: Bundle?) {
        super.onCreate(savedInstanceState)
        com.gamevault.remote.ui.Theme.apply(this)
        window.statusBarColor = android.graphics.Color.TRANSPARENT
        tab = savedInstanceState?.getInt("tab") ?: 0
        val app = App.instance
        val link = intent?.data?.toString()
        if (app.store.credentials == null || (link != null && link.startsWith("gamevault://pair"))) {
            showPairing()
            if (app.store.unreadable && link == null) {
                // Never silently "unpaired": say what happened.
                pairScreen?.setStatus(
                    S.t(
                        "Die gespeicherte Kopplung konnte nicht gelesen werden (Android-Schlüsselspeicher). Bitte einmal neu koppeln – der PC erkennt dieses Handy wieder und übernimmt Name und Rechte.",
                        "The stored pairing could not be read (Android key store). Please pair once more – the PC recognises this phone and keeps its name and rights.",
                    ),
                    C.warning,
                )
            }
            link?.let { pairScreen?.pairWith(it) }
        } else {
            showMain()
            openFromIntent(intent)
        }
        // Only at a real start, not after turning the phone or from a notification.
        if (savedInstanceState == null && link == null && intent?.getStringExtra("open") == null) com.gamevault.remote.ui.VaultIntro.atStart(this)
    }

    /** Full-screen update animation; a failed update shows its reason on the update page. */
    private val updateWatch: () -> Unit = {
        com.gamevault.remote.ui.UpdateOverlay.sync(this)
        if (Updater.phase == Updater.Phase.FAILED && updating && pairScreen == null && page !is com.gamevault.remote.ui.UpdateScreen) openPage(com.gamevault.remote.ui.UpdateScreen(this))
        updating = Updater.phase == Updater.Phase.DOWNLOADING || Updater.phase == Updater.Phase.INSTALLING
    }
    private var updating = false

    private fun openFromIntent(i: Intent?) {
        when (i?.getStringExtra("open")) {
            "files" -> openPage(com.gamevault.remote.ui.FilesScreen(this))
            "control" -> RemoteControl.askFromActivity(this)
            "update" -> {
                getSystemService(android.app.NotificationManager::class.java)?.cancel(Notifier.ID_UPDATE)
                if (pairScreen == null) openPage(com.gamevault.remote.ui.UpdateScreen(this))
                else Updater.check(this) { if (Updater.updateAvailable(this)) Updater.downloadAndInstall(this) }
            }
        }
    }

    fun openPage(s: Screen) {
        if (screens.isEmpty()) return
        current?.hide()
        page?.let { content.removeView(it.root) }
        page = s
        current = s
        // Tabs stay in place (hidden); the page lies on top.
        for (k in 0 until content.childCount) content.getChildAt(k).visibility = View.GONE
        content.addView(s.root, FrameLayout.LayoutParams(MATCH, MATCH))
        s.root.visibility = View.VISIBLE
        s.show()
    }

    fun closePage() {
        val p = page ?: return
        p.hide()
        content.removeView(p.root)
        page = null
        current = null
        selectTab(tab, animate = false)
    }

    @Deprecated("Back handling of the platform")
    override fun onBackPressed() {
        if (page != null) closePage() else @Suppress("DEPRECATION") super.onBackPressed()
    }

    /** Picks an image for the app background (Design page). */
    fun pickBackground() {
        val i = Intent(Intent.ACTION_OPEN_DOCUMENT).addCategory(Intent.CATEGORY_OPENABLE).setType("image/*")
        @Suppress("DEPRECATION")
        startActivityForResult(i, REQ_BG)
    }

    /** System file picker; the chosen file is sent to the PC. */
    fun pickFileForUpload() {
        val i = Intent(Intent.ACTION_OPEN_DOCUMENT).addCategory(Intent.CATEGORY_OPENABLE).setType("*/*")
            .putExtra(Intent.EXTRA_ALLOW_MULTIPLE, true)
        @Suppress("DEPRECATION")
        startActivityForResult(i, REQ_UPLOAD)
    }

    override fun onNewIntent(intent: Intent) {
        super.onNewIntent(intent)
        if (intent.getStringExtra("open") == "update" || intent.getStringExtra("open") != null && screens.isNotEmpty()) { openFromIntent(intent); return }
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

    private fun pauseText() = S.t("Remote macht am PC Pause bis ${App.instance.pausedUntil}", "Remote is paused on the PC until ${App.instance.pausedUntil}")

    /** Only the focused window may look at the clipboard. */
    override fun onWindowFocusChanged(hasFocus: Boolean) {
        super.onWindowFocusChanged(hasFocus)
        if (hasFocus) ClipSync.look()
    }

    private var afterPhotos: ((Boolean) -> Unit)? = null

    /** Asks Android for the photos; [done] gets whether the PC may show them now. */
    fun askPhotos(done: (Boolean) -> Unit) {
        if (Photos.allowed()) { done(true); return }
        afterPhotos = done
        requestPermissions(Photos.permissions(), REQ_PHOTOS)
    }

    override fun onResume() {
        super.onResume()
        Updater.listen(updateWatch)
        updateWatch()
        // Unpaired while the app was in the background: go straight to "pair".
        if (App.instance.store.credentials == null && pairScreen == null) { showPairing(); return }
        App.instance.client.kick()
        current?.show()
        offerUpdate()
    }

    /** Looks for a new app version (at most every 6 hours) and offers it once per version. */
    private fun offerUpdate() {
        Updater.check(this) { rel ->
            // Also before pairing / without a PC: updates come straight from GitHub.
            if (rel?.apkUrl == null || isFinishing || !Updater.updateAvailable(this)) return@check
            val prefs = getSharedPreferences("gamevault", MODE_PRIVATE)
            if (prefs.getString("update.offered", null) == rel.version) return@check
            prefs.edit().putString("update.offered", rel.version).apply()
            android.app.AlertDialog.Builder(this, android.R.style.Theme_DeviceDefault_Dialog_Alert)
                .setTitle(S.t("Update ${rel.version} verfügbar", "Update ${rel.version} available"))
                .setMessage(S.t("Jetzt direkt in der App installieren? Die Kopplung mit dem PC bleibt erhalten.", "Install it right in the app now? The pairing with the PC is kept."))
                .setPositiveButton(S.t("Aktualisieren", "Update")) { _, _ ->
                    if (pairScreen == null) openPage(com.gamevault.remote.ui.UpdateScreen(this))
                    Updater.downloadAndInstall(this)
                }
                .setNegativeButton(S.t("Später", "Later"), null)
                .show()
        }
    }

    override fun onPause() {
        super.onPause()
        Updater.unlisten(updateWatch)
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
        val pc = App.instance.lastPcName ?: "PC"
        when (App.instance.unpairNotice) {
            "removed" -> p.setStatus(S.t(
                "$pc hat dieses Handy entfernt. Zum Neu-Koppeln am PC unter Remote „Handy koppeln“ öffnen und den QR-Code scannen.",
                "$pc removed this phone. To pair again, open \"Pair phone\" under Remote on the PC and scan the QR code.",
            ), C.warning)
            "denied" -> p.setStatus(S.t(
                "$pc kennt dieses Handy nicht mehr (am PC entfernt oder neu eingerichtet). Bitte neu koppeln – Name und Rechte werden übernommen, wenn das Handy wiedererkannt wird.",
                "$pc no longer knows this phone (removed or set up again). Please pair again – name and rights are kept when the phone is recognised.",
            ), C.warning)
            "cert" -> p.setStatus(S.t(
                "$pc hat ein neues Sicherheitszertifikat (neu eingerichtet?). Bitte neu koppeln.",
                "$pc has a new security certificate (set up again?). Please pair again.",
            ), C.warning)
        }
        App.instance.unpairNotice = null
    }

    /** Background of the whole app: own image (dimmed, blurred) or a soft glow of the accent colour. */
    private fun backdrop(): View {
        val uri = com.gamevault.remote.ui.Theme.backgroundUri
        val frame = FrameLayout(this).apply { setBackgroundColor(C.bg) }
        val bmp = uri?.let { loadBackground(it) }
        if (bmp != null) {
            frame.addView(ImageView(this).apply {
                scaleType = ImageView.ScaleType.CENTER_CROP
                setImageBitmap(bmp)
                if (com.gamevault.remote.ui.Theme.backgroundBlur && Build.VERSION.SDK_INT >= 31) {
                    setRenderEffect(android.graphics.RenderEffect.createBlurEffect(dp(18).toFloat(), dp(18).toFloat(), android.graphics.Shader.TileMode.CLAMP))
                }
            }, FrameLayout.LayoutParams(MATCH, MATCH))
            val dim = (com.gamevault.remote.ui.Theme.backgroundDim * 255).toInt().coerceIn(0, 235)
            frame.addView(View(this).apply { setBackgroundColor(com.gamevault.remote.ui.Theme.withAlpha(C.bg, dim)) }, FrameLayout.LayoutParams(MATCH, MATCH))
        } else {
            frame.setBackgroundColor(C.bg)
        }
        return frame
    }

    /** Reads the chosen background image, scaled down to about the screen size. */
    private fun loadBackground(uri: String): android.graphics.Bitmap? = try {
        val u = android.net.Uri.parse(uri)
        val bounds = android.graphics.BitmapFactory.Options().apply { inJustDecodeBounds = true }
        contentResolver.openInputStream(u)?.use { android.graphics.BitmapFactory.decodeStream(it, null, bounds) }
        val target = resources.displayMetrics.heightPixels.coerceAtLeast(800)
        var sample = 1
        while (bounds.outHeight / (sample * 2) >= target && bounds.outWidth / (sample * 2) >= target / 3) sample *= 2
        contentResolver.openInputStream(u)?.use {
            android.graphics.BitmapFactory.decodeStream(it, null, android.graphics.BitmapFactory.Options().apply { inSampleSize = sample })
        }
    } catch (_: Exception) {
        null
    }

    fun showMain() {
        pairScreen = null
        App.instance.client.removeListener(stateListener)
        val stackRoot = FrameLayout(this)
        stackRoot.addView(backdrop(), FrameLayout.LayoutParams(MATCH, MATCH))
        val root = vbox { fitsSystemWindows = true }
        stackRoot.addView(root, FrameLayout.LayoutParams(MATCH, MATCH))
        banner = hbox {
            background = rounded(C.elevated, com.gamevault.remote.ui.Theme.radius(16) * resources.displayMetrics.density, C.line, dp(1))
            setPadding(dp(16), dp(6), dp(6), dp(6))
            visibility = View.GONE
            layoutParams = LinearLayout.LayoutParams(MATCH, WRAP).apply { setMargins(dp(14), dp(8), dp(14), 0) }
        }
        bannerText = text("", 13f, C.fg2)
        banner.addView(bannerText, lp(0, WRAP, weight = 1f))
        banner.addView(button(S.t("Details", "Details"), Style.GHOST) {
            openPage(com.gamevault.remote.ui.DiagnosticsScreen(this))
        }.apply { minHeight = dp(34) })
        banner.addView(button(S.t("Erneut", "Retry"), Style.GHOST) {
            if (App.instance.client.state == RemoteClient.State.CERT_CHANGED) {
                App.instance.unpairNotice = "cert"
                App.instance.lastPcName = App.instance.pcName()
                App.instance.unpair()
                showPairing()
            } else if (App.instance.pausedByPc) App.instance.resume() else {
                App.instance.connectIfPaired()
                App.instance.client.kick()
            }
        }.apply { minHeight = dp(34) })
        root.addView(banner, banner.layoutParams)
        content = FrameLayout(this)
        screens = listOf(
            Triple(S.t("Start", "Home"), Ic.HOME, DashboardScreen(this) as Screen),
            Triple(S.t("Spiele", "Games"), Ic.GAMEPAD, ControlScreen(this)),
            Triple("Downloads", Ic.DOWNLOAD, DownloadsScreen(this)),
            Triple(S.t("Bildschirm", "Screen"), Ic.SCREEN, MirrorScreen(this)),
            Triple(S.t("Mehr", "More"), Ic.MORE, MoreScreen(this)),
        )
        // Floating navigation: icons with a coloured pill that slides to the chosen tab.
        val navFrame = FrameLayout(this).apply {
            setPadding(dp(6), dp(6), dp(6), dp(6))
            background = rounded(com.gamevault.remote.ui.Theme.withAlpha(C.card, if (com.gamevault.remote.ui.Theme.glass) 0xD8 else 0xFF), com.gamevault.remote.ui.Theme.radius(26) * resources.displayMetrics.density, C.line, dp(1))
            elevation = dp(12).toFloat()
        }
        navPill = View(this).apply {
            background = rounded(com.gamevault.remote.ui.Theme.soft(C.accent, 52), com.gamevault.remote.ui.Theme.radius(20) * resources.displayMetrics.density)
        }
        // Fixed size (set in selectTab): MATCH_PARENT here would stretch the bar over the whole screen.
        navFrame.addView(navPill, FrameLayout.LayoutParams(0, 0))
        nav = hbox()
        navFrame.addView(nav, FrameLayout.LayoutParams(MATCH, WRAP))
        for ((i, s) in screens.withIndex()) {
            nav.addView(vbox {
                gravity = Gravity.CENTER
                setPadding(0, dp(8), 0, dp(6))
                addView(ImageView(context).apply { setImageDrawable(IconDrawable(s.second, C.muted, dp(22))) }, LinearLayout.LayoutParams(dp(22), dp(22)))
                addView(text(s.first, 10.5f, C.muted, true).apply { gravity = Gravity.CENTER; maxLines = 1 }, lp(top = dp(3)))
                setOnClickListener { selectTab(i) }
                contentDescription = s.first
            }, lp(0, WRAP, weight = 1f))
        }
        val stack = FrameLayout(this)
        stack.addView(content, FrameLayout.LayoutParams(MATCH, MATCH))
        stack.addView(navFrame, FrameLayout.LayoutParams(MATCH, WRAP, Gravity.BOTTOM).apply { setMargins(dp(14), 0, dp(14), dp(14)) })
        root.addView(stack, lp(MATCH, 0, weight = 1f))
        contentRoot = stackRoot
        setContentView(stackRoot)
        App.instance.client.addListener(stateListener)
        App.instance.connectIfPaired()
        showBanner(App.instance.client.state)
        nav.post { selectTab(tab.coerceIn(0, screens.size - 1), animate = false) }
        selectTab(tab.coerceIn(0, screens.size - 1), animate = false)
    }

    private var navPill: View? = null

    /** New look chosen (Design page): build everything again and stay on that page. */
    fun restyle() {
        com.gamevault.remote.ui.Theme.apply(this)
        current?.hide()
        current = null
        page = null
        showMain()
        com.gamevault.remote.widget.WidgetHub.draw(this)
        openPage(com.gamevault.remote.ui.DesignScreen(this))
    }

    fun selectTab(i: Int, animate: Boolean = true) {
        if (screens.isEmpty()) return
        tab = i
        if (current !== screens[i].third) current?.hide()
        page?.let { content.removeView(it.root); page = null }
        val s = screens[i].third
        current = s
        // Every tab is added once and then only shown or hidden – nothing is rebuilt.
        if (s.root.parent == null) content.addView(s.root, FrameLayout.LayoutParams(MATCH, MATCH))
        for (k in 0 until content.childCount) {
            val v = content.getChildAt(k)
            v.visibility = if (v === s.root) View.VISIBLE else View.GONE
        }
        s.show()
        for (k in 0 until nav.childCount) {
            val item = nav.getChildAt(k) as LinearLayout
            val on = k == i
            ((item.getChildAt(0) as ImageView).drawable as IconDrawable).setColor(if (on) C.accent2 else C.muted)
            (item.getChildAt(1) as TextView).setTextColor(if (on) C.fg else C.muted)
        }
        val pill = navPill ?: return
        val item = nav.getChildAt(i) ?: return
        if (item.width == 0) return
        val lpPill = pill.layoutParams as FrameLayout.LayoutParams
        if (lpPill.width != item.width || lpPill.height != item.height) {
            lpPill.width = item.width
            lpPill.height = item.height
            pill.layoutParams = lpPill
        }
        if (animate && com.gamevault.remote.ui.Theme.animations) {
            pill.animate().translationX(item.left.toFloat()).setDuration(220).setInterpolator(android.view.animation.OvershootInterpolator(0.8f)).start()
        } else {
            pill.translationX = item.left.toFloat()
        }
    }

    private fun showBanner(state: RemoteClient.State) {
        if (!::banner.isInitialized) return
        val pc = App.instance.pcName()
        banner.visibility = if (state == RemoteClient.State.ONLINE) View.GONE else View.VISIBLE
        bannerText.text = when (state) {
            RemoteClient.State.CONNECTING -> if (App.instance.pausedUntil != null) pauseText() else S.t("Verbinde mit $pc …", "Connecting to $pc …")
            RemoteClient.State.OFFLINE -> if (App.instance.pausedUntil != null) pauseText() else if (App.instance.pausedByPc) S.t("Vom PC getrennt.", "Disconnected by the PC.") else S.t("$pc nicht erreichbar", "$pc not reachable") + (App.instance.client.lastProblem?.let { " · " + S.problem(it) } ?: "")
            RemoteClient.State.DENIED -> S.t("Der PC kennt dieses Handy nicht mehr. Bitte neu koppeln.", "The PC no longer knows this phone. Please pair again.")
            RemoteClient.State.CERT_CHANGED -> S.t(
                "$pc hat ein neues Sicherheitszertifikat (neu eingerichtet?). Bitte neu koppeln – der PC erkennt dieses Handy wieder, Name und Rechte bleiben.",
                "$pc has a new security certificate (set up again?). Please pair again – the PC recognises this phone, name and rights stay.",
            )
            RemoteClient.State.ONLINE -> ""
        }
        bannerText.setTextColor(if (state == RemoteClient.State.DENIED || state == RemoteClient.State.CERT_CHANGED) C.danger else C.fg2)
    }

    // ----- QR, screen capture, permissions ------------------------------------------

    fun scanQr() {
        @Suppress("DEPRECATION")
        startActivityForResult(Intent(this, ScanActivity::class.java), REQ_SCAN)
    }

    fun requestScreenCapture() {
        // Sound needs the "record audio" permission first (only other apps' playback is captured).
        if (App.instance.store.mirrorAudio && Build.VERSION.SDK_INT >= 29 &&
            checkSelfPermission(Manifest.permission.RECORD_AUDIO) != PackageManager.PERMISSION_GRANTED
        ) {
            captureAfterPermission = true
            requestPermissions(arrayOf(Manifest.permission.RECORD_AUDIO), REQ_AUDIO)
            return
        }
        val mpm = getSystemService(MEDIA_PROJECTION_SERVICE) as MediaProjectionManager
        askNotificationPermission()
        @Suppress("DEPRECATION")
        startActivityForResult(mpm.createScreenCaptureIntent(), REQ_CAPTURE)
    }

    private var captureAfterPermission = false

    fun askAudioPermission() {
        if (Build.VERSION.SDK_INT >= 29 && checkSelfPermission(Manifest.permission.RECORD_AUDIO) != PackageManager.PERMISSION_GRANTED) {
            requestPermissions(arrayOf(Manifest.permission.RECORD_AUDIO), REQ_AUDIO)
        }
    }

    override fun onRequestPermissionsResult(requestCode: Int, permissions: Array<out String>, grantResults: IntArray) {
        super.onRequestPermissionsResult(requestCode, permissions, grantResults)
        if (requestCode == REQ_PHOTOS) {
            afterPhotos?.invoke(Photos.allowed())
            afterPhotos = null
        }
        if (requestCode == REQ_AUDIO && captureAfterPermission) {
            captureAfterPermission = false
            // Without the permission sharing still works – just without sound.
            val mpm = getSystemService(MEDIA_PROJECTION_SERVICE) as MediaProjectionManager
            @Suppress("DEPRECATION")
            startActivityForResult(mpm.createScreenCaptureIntent(), REQ_CAPTURE)
        }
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
        if (requestCode == REQ_UPLOAD) {
            if (resultCode == RESULT_OK && data != null) {
                val uris = buildList {
                    data.clipData?.let { c -> for (k in 0 until c.itemCount) add(c.getItemAt(k).uri) }
                    if (isEmpty()) data.data?.let { add(it) }
                }
                uris.forEach { Transfers.upload(it) }
            }
            return
        }
        if (requestCode == REQ_BG) {
            val uri = data?.data
            if (resultCode == RESULT_OK && uri != null) {
                try { contentResolver.takePersistableUriPermission(uri, Intent.FLAG_GRANT_READ_URI_PERMISSION) } catch (_: Exception) {}
                com.gamevault.remote.ui.Theme.backgroundUri = uri.toString()
                com.gamevault.remote.ui.Theme.save(this)
                restyle()
            }
            return
        }
        if (requestCode == REQ_SCAN) {
            val text = data?.getStringExtra(ScanActivity.EXTRA_TEXT)
            when {
                resultCode == RESULT_OK && text != null -> pairScreen?.pairWith(text)
                data?.getBooleanExtra(ScanActivity.EXTRA_MANUAL, false) == true -> pairScreen?.showManual()
            }
            return
        }
        @Suppress("DEPRECATION")
        super.onActivityResult(requestCode, resultCode, data)
    }

    companion object {
        private const val REQ_CAPTURE = 41
        private const val REQ_NOTIFY = 42
        private const val REQ_AUDIO = 43
        private const val REQ_SCAN = 44
        private const val REQ_UPLOAD = 45
        private const val REQ_BG = 46
        private const val REQ_PHOTOS = 47
    }
}
