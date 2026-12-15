package com.gamevault.remote

import android.app.Activity
import android.graphics.Bitmap
import android.graphics.BitmapFactory
import android.graphics.Color
import android.os.Build
import android.os.Bundle
import android.view.Gravity
import android.view.View
import android.view.WindowInsets
import android.view.WindowInsetsController
import android.view.WindowManager
import android.widget.FrameLayout
import android.widget.LinearLayout
import android.widget.TextView
import android.widget.Toast
import com.gamevault.remote.net.RemoteClient
import com.gamevault.remote.net.ScreenStream
import com.gamevault.remote.net.asList
import com.gamevault.remote.net.asMap
import com.gamevault.remote.net.long
import com.gamevault.remote.net.str
import com.gamevault.remote.ui.C
import com.gamevault.remote.ui.Style
import com.gamevault.remote.ui.button
import com.gamevault.remote.ui.dp
import com.gamevault.remote.ui.hbox
import com.gamevault.remote.ui.rounded
import com.gamevault.remote.ui.segmented
import com.gamevault.remote.ui.text

/** The PC screen, full screen. Tap shows the controls, double tap switches fit/fill. */
class ScreenViewActivity : Activity(), RemoteClient.Listener {
    private val client get() = App.instance.client
    private lateinit var image: FrameView
    private lateinit var bar: LinearLayout
    private lateinit var info: TextView
    private lateinit var waiting: TextView
    private lateinit var stream: ScreenStream
    private lateinit var pauseBtn: TextView
    private lateinit var decoder: Decoder
    private var paused = false
    /** Mobile data or on the go (tunnel): own quality setting that saves data. */
    private var mobile = false
    private var preset = "mid"
    @Volatile private var lostConnection = false
    @Volatile private var waitingShown = true
    private var monitors: List<Map<String, Any?>> = emptyList()
    private var monitor = 0L
    private var fill = false
    private var lastFrames = 0L
    private var lastBytes = 0L
    private val hideBar = Runnable { bar.animate().alpha(0f).setDuration(250).withEndAction { bar.visibility = View.GONE }.start() }
    private val tickStats = object : Runnable {
        override fun run() {
            val f = stream.frames - lastFrames
            val kb = (stream.bytes - lastBytes) / 1024
            lastFrames = stream.frames
            lastBytes = stream.bytes
            info.text = if (paused) S.t("Pausiert", "Paused") else String.format(java.util.Locale.ROOT, "%d fps · %.1f Mbit/s", f, kb * 8 / 1000.0)
            image.postDelayed(this, 1000)
        }
    }

    private data class Preset(val id: String, val maxHeight: Int, val fps: Int, val quality: Int)
    // From quality 85 on the PC keeps full colour resolution (sharp coloured text).
    private val presets = listOf(
        Preset("low", 540, 15, 62),
        Preset("mid", 720, 30, 76),
        Preset("high", 1080, 30, 88),
        Preset("smooth", 720, 60, 74),
        Preset("ultra", 900, 120, 68),
    )

    override fun onCreate(savedInstanceState: Bundle?) {
        super.onCreate(savedInstanceState)
        if (!client.can("screen") || client.state != RemoteClient.State.ONLINE) {
            Toast.makeText(this, S.t("Dieses Handy darf den PC-Bildschirm nicht ansehen – am PC unter Remote freigeben.", "This phone may not view the PC screen – allow it on the PC under Remote."), Toast.LENGTH_LONG).show()
            finish()
            return
        }
        window.addFlags(WindowManager.LayoutParams.FLAG_KEEP_SCREEN_ON)
        val root = FrameLayout(this).apply { setBackgroundColor(Color.BLACK) }
        image = FrameView(this)
        root.addView(image, FrameLayout.LayoutParams(-1, -1))
        decoder = Decoder(image) {
            if (waitingShown && !lostConnection) runOnUiThread { if (!lostConnection) { waiting.visibility = View.GONE; waitingShown = false } }
        }
        waiting = text(S.t("Warte auf das erste Bild …", "Waiting for the first picture …"), 14f, C.fg2).apply { gravity = Gravity.CENTER }
        root.addView(waiting, FrameLayout.LayoutParams(-2, -2, Gravity.CENTER))

        // Control bar (hidden after a few seconds, tap to show).
        info = text("", 12f, C.fg2)
        pauseBtn = button(S.t("Pause", "Pause"), Style.SECONDARY) { setPaused(!paused) }
        val store = App.instance.store
        mobile = onMobileData()
        val start = (if (mobile) store.screenPresetMobile ?: "low" else store.screenPreset ?: "mid").takeIf { id -> presets.any { it.id == id } } ?: "mid"
        preset = start
        bar = LinearLayout(this).apply {
            orientation = LinearLayout.VERTICAL
            setPadding(dp(14), dp(10), dp(14), dp(12))
            background = rounded(Color.argb(215, 16, 17, 20), dp(18).toFloat())
            addView(hbox {
                gravity = Gravity.CENTER_VERTICAL
                addView(text(S.t("PC-Bildschirm", "PC screen") + " · " + App.instance.pcName(), 15f, C.fg, true), LinearLayout.LayoutParams(0, -2, 1f))
                addView(button(S.t("Schließen", "Close"), Style.GHOST) { finish() })
            })
            addView(info)
            addView(segmented(
                listOf("low" to S.t("Mobil", "Mobile"), "mid" to S.t("Mittel", "Medium"), "high" to S.t("Scharf", "Sharp"), "smooth" to "60 fps", "ultra" to "120 fps"),
                start,
            ) { id ->
                if (mobile) store.screenPresetMobile = id else store.screenPreset = id
                preset = id
                presets.firstOrNull { it.id == id }?.let { p ->
                    client.request("screenSet", mapOf("maxHeight" to p.maxHeight, "fps" to p.fps, "quality" to p.quality)) {}
                }
                showBar()
            }, LinearLayout.LayoutParams(-1, -2).apply { topMargin = dp(10) })
            addView(hbox {
                addView(pauseBtn)
                addView(button(S.t("Bildschirm wechseln", "Switch monitor"), Style.SECONDARY) { nextMonitor() }.apply { tag = "monitor"; visibility = View.GONE }, LinearLayout.LayoutParams(-2, -2).apply { leftMargin = dp(8) })
            }, LinearLayout.LayoutParams(-1, -2).apply { topMargin = dp(10) })
        }
        root.addView(bar, FrameLayout.LayoutParams(-1, -2, Gravity.TOP).apply { setMargins(dp(10), dp(10), dp(10), 0) })
        setContentView(root)
        fullscreen()

        val detector = android.view.GestureDetector(this, object : android.view.GestureDetector.SimpleOnGestureListener() {
            override fun onSingleTapConfirmed(e: android.view.MotionEvent): Boolean { if (bar.visibility == View.VISIBLE) hideBar.run() else showBar(); return true }
            override fun onDoubleTap(e: android.view.MotionEvent): Boolean {
                fill = !fill
                image.fill = fill
                return true
            }
        })
        root.setOnTouchListener { _, ev -> detector.onTouchEvent(ev); true }

        // Network thread: hand the picture to the decoder (newest wins) – never wait here.
        stream = ScreenStream(client) { _, _, _, data, off, len -> decoder.offer(data, off, len) }
        stream.attach()
        client.addListener(this)
        startStream(first = true)
        showBar()
        image.postDelayed(tickStats, 1000)
    }

    /** Asks the PC for the picture – at the start and again after a lost connection
     *  (the PC then simply continues, without a new notice). */
    private fun startStream(first: Boolean) {
        val p = presets.first { it.id == preset }
        val ask = mutableMapOf<String, Any?>("maxHeight" to p.maxHeight, "fps" to p.fps, "quality" to p.quality)
        if (!first) ask["monitor"] = monitor
        client.request("screenStart", ask) { r ->
            if (isFinishing) return@request
            if (!r.ok) {
                if (!first && r.error == "timeout") return@request
                Toast.makeText(this, if (r.error == "windows_only") S.t("Bildschirm ansehen geht nur mit einem Windows-PC.", "Viewing the screen only works with a Windows PC.") else S.error(r.error), Toast.LENGTH_LONG).show()
                finish()
                return@request
            }
            monitors = r.data.asMap()["monitors"].asList().map { it.asMap() }
            if (first) monitor = monitors.firstOrNull { it["primary"] == true }?.long("id") ?: 0
            bar.findViewWithTag<View>("monitor")?.visibility = if (monitors.size > 1) View.VISIBLE else View.GONE
            if (paused || !hasWindowFocus() && !first) client.request("screenSet", mapOf("paused" to true)) {}
        }
    }

    private fun onMobileData(): Boolean {
        if (client.connectedHost?.startsWith("100.") == true) return true
        val cm = getSystemService(CONNECTIVITY_SERVICE) as android.net.ConnectivityManager
        val caps = cm.getNetworkCapabilities(cm.activeNetwork) ?: return false
        return caps.hasTransport(android.net.NetworkCapabilities.TRANSPORT_CELLULAR)
    }

    private fun setPaused(p: Boolean) {
        paused = p
        pauseBtn.text = if (p) S.t("Weiter", "Resume") else S.t("Pause", "Pause")
        client.request("screenSet", mapOf("paused" to p)) {}
    }

    private fun nextMonitor() {
        if (monitors.size < 2) return
        val idx = monitors.indexOfFirst { it.long("id") == monitor }
        val m = monitors[(idx + 1) % monitors.size]
        monitor = m.long("id") ?: 0
        client.request("screenSet", mapOf("monitor" to monitor)) {}
        Toast.makeText(this, m.str("name") ?: "", Toast.LENGTH_SHORT).show()
    }

    private fun showBar() {
        bar.removeCallbacks(hideBar)
        bar.visibility = View.VISIBLE
        bar.animate().alpha(1f).setDuration(150).start()
        bar.postDelayed(hideBar, 4000)
    }

    private fun fullscreen() {
        if (Build.VERSION.SDK_INT >= 30) {
            window.insetsController?.let {
                it.hide(WindowInsets.Type.systemBars())
                it.systemBarsBehavior = WindowInsetsController.BEHAVIOR_SHOW_TRANSIENT_BARS_BY_SWIPE
            }
        } else {
            @Suppress("DEPRECATION")
            window.decorView.systemUiVisibility = View.SYSTEM_UI_FLAG_FULLSCREEN or View.SYSTEM_UI_FLAG_HIDE_NAVIGATION or View.SYSTEM_UI_FLAG_IMMERSIVE_STICKY
        }
    }

    override fun onEvent(event: String, data: Any?) {
        if (event == "screenStop") {
            val reason = data.asMap().str("reason")
            if (reason != "phone") {
                Toast.makeText(this, when (reason) {
                    "pc" -> S.t("Am PC beendet", "Ended on the PC")
                    "permission" -> S.t("Recht am PC entzogen", "Right removed on the PC")
                    "other_viewer" -> S.t("Ein anderes Handy sieht jetzt den Bildschirm", "Another phone views the screen now")
                    "capture_failed" -> S.t("Der PC-Bildschirm kann gerade nicht aufgenommen werden", "The PC screen cannot be captured right now")
                    else -> S.t("Übertragung beendet", "Viewing ended")
                }, Toast.LENGTH_LONG).show()
            }
            finish()
        }
    }

    /** A lost connection does not end the view: it waits and continues by itself. */
    override fun onState(state: RemoteClient.State) {
        when (state) {
            RemoteClient.State.ONLINE -> if (lostConnection) {
                lostConnection = false
                waiting.text = S.t("Verbunden – Bild kommt …", "Connected – picture coming …")
                startStream(first = false)
            }
            RemoteClient.State.DENIED, RemoteClient.State.CERT_CHANGED -> {
                Toast.makeText(this, S.t("Dieses Handy ist nicht mehr mit dem PC gekoppelt.", "This phone is no longer paired with the PC."), Toast.LENGTH_LONG).show()
                finish()
            }
            else -> if (!lostConnection) {
                lostConnection = true
                waitingShown = true
                waiting.text = S.t("Verbindung unterbrochen – verbinde neu …\nDie Übertragung geht von selbst weiter.", "Connection lost – reconnecting …\nViewing continues by itself.")
                waiting.visibility = View.VISIBLE
                client.kick()
            }
        }
    }

    override fun onPause() {
        super.onPause()
        // In the background: no pictures (saves data), continue when back.
        if (::stream.isInitialized && !paused) client.request("screenSet", mapOf("paused" to true)) {}
    }

    override fun onResume() {
        super.onResume()
        if (::stream.isInitialized && !paused) client.request("screenSet", mapOf("paused" to false)) {}
    }

    override fun onDestroy() {
        if (::stream.isInitialized) {
            stream.detach()
            client.removeListener(this)
            client.request("screenStop") {}
            image.removeCallbacks(tickStats)
            decoder.quit()
        }
        super.onDestroy()
    }
}

/** Draws the newest PC picture: fit (whole screen) or fill (cropped), smooth scaling. */
class FrameView(ctx: android.content.Context) : View(ctx) {
    private val paint = android.graphics.Paint(android.graphics.Paint.FILTER_BITMAP_FLAG or android.graphics.Paint.ANTI_ALIAS_FLAG)
    private val dst = android.graphics.RectF()
    private val lock = Any()
    /** Shown now / waiting to be shown – the decoder never writes into these two. */
    private var shown: Bitmap? = null
    private var pending: Bitmap? = null
    private var scheduled = false
    var fill = false
        set(v) { field = v; invalidate() }

    fun isBusy(b: Bitmap) = synchronized(lock) { b === shown || b === pending }

    /** From the decoder thread. */
    fun post(b: Bitmap) {
        val ask = synchronized(lock) { pending = b; !scheduled.also { scheduled = true } }
        if (ask) postInvalidateOnAnimation()
    }

    override fun onDraw(canvas: android.graphics.Canvas) {
        val b = synchronized(lock) {
            scheduled = false
            pending?.let { shown = it; pending = null }
            shown
        } ?: return
        val vw = width.toFloat(); val vh = height.toFloat()
        val s = if (fill) maxOf(vw / b.width, vh / b.height) else minOf(vw / b.width, vh / b.height)
        val w = b.width * s; val h = b.height * s
        dst.set((vw - w) / 2, (vh - h) / 2, (vw + w) / 2, (vh + h) / 2)
        canvas.drawBitmap(b, null, dst, paint)
    }
}

/**
 * Decodes JPEG pictures on its own thread. Only the newest waiting picture is decoded
 * (a slow moment skips pictures instead of building up delay); full colour (no banding).
 */
class Decoder(private val view: FrameView, private val onFrame: () -> Unit) {
    private val lock = Object()
    private var data: ByteArray? = null
    private var off = 0
    private var len = 0
    @Volatile private var running = true
    private val buffers = arrayOfNulls<Bitmap>(3)
    private val thread = Thread({ loop() }, "gv-screen-decode").apply { priority = Thread.MAX_PRIORITY - 1; start() }

    fun offer(d: ByteArray, o: Int, l: Int) = synchronized(lock) { data = d; off = o; len = l; lock.notify() }

    fun quit() { running = false; synchronized(lock) { lock.notify() } }

    private fun loop() {
        while (running) {
            val (d, o, l) = synchronized(lock) {
                while (running && data == null) lock.wait()
                val t = Triple(data, off, len); data = null; t
            }
            if (d == null || !running) continue
            val bmp = decode(d, o, l) ?: continue
            view.post(bmp)
            onFrame()
        }
    }

    private fun decode(d: ByteArray, o: Int, l: Int): Bitmap? {
        // Size of the picture (from the JPEG header) to reuse a matching free buffer.
        val bounds = BitmapFactory.Options().apply { inJustDecodeBounds = true }
        BitmapFactory.decodeByteArray(d, o, l, bounds)
        if (bounds.outWidth <= 0) return null
        val slot = buffers.indices.firstOrNull { val b = buffers[it]; b == null || !view.isBusy(b) } ?: return null
        val reuse = buffers[slot]?.takeIf { it.width == bounds.outWidth && it.height == bounds.outHeight && it.isMutable }
        val opts = BitmapFactory.Options().apply {
            inMutable = true
            inPreferredConfig = Bitmap.Config.ARGB_8888
            inBitmap = reuse
        }
        val bmp = try {
            BitmapFactory.decodeByteArray(d, o, l, opts)
        } catch (_: IllegalArgumentException) {
            BitmapFactory.decodeByteArray(d, o, l, BitmapFactory.Options().apply { inMutable = true; inPreferredConfig = Bitmap.Config.ARGB_8888 })
        } ?: return null
        buffers[slot] = bmp
        return bmp
    }
}
