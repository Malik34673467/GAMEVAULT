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
import android.widget.ImageView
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
    private lateinit var image: ImageView
    private lateinit var bar: LinearLayout
    private lateinit var info: TextView
    private lateinit var waiting: TextView
    private lateinit var stream: ScreenStream
    private lateinit var pauseBtn: TextView
    /** Three buffers in turn: one shown, one waiting to be shown, one being decoded into. */
    private val buffers = arrayOfNulls<Bitmap>(3)
    private var next = 0
    private var paused = false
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
    private val presets = listOf(
        Preset("low", 480, 12, 55),
        Preset("mid", 720, 24, 70),
        Preset("high", 1080, 30, 80),
        Preset("smooth", 720, 60, 65),
        Preset("ultra", 1080, 120, 62),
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
        image = ImageView(this).apply { scaleType = ImageView.ScaleType.FIT_CENTER }
        root.addView(image, FrameLayout.LayoutParams(-1, -1))
        waiting = text(S.t("Warte auf das erste Bild …", "Waiting for the first picture …"), 14f, C.fg2).apply { gravity = Gravity.CENTER }
        root.addView(waiting, FrameLayout.LayoutParams(-2, -2, Gravity.CENTER))

        // Control bar (hidden after a few seconds, tap to show).
        info = text("", 12f, C.fg2)
        pauseBtn = button(S.t("Pause", "Pause"), Style.SECONDARY) { setPaused(!paused) }
        val store = App.instance.store
        val onTheGo = client.connectedHost?.startsWith("100.") == true
        val start = store.screenPreset ?: if (onTheGo) "low" else "mid"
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
                store.screenPreset = id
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
                image.scaleType = if (fill) ImageView.ScaleType.CENTER_CROP else ImageView.ScaleType.FIT_CENTER
                return true
            }
        })
        root.setOnTouchListener { _, ev -> detector.onTouchEvent(ev); true }

        stream = ScreenStream(client) { _, w, h, data, off, len -> show(w, h, data, off, len) }
        stream.attach()
        client.addListener(this)
        val p = presets.first { it.id == start }
        client.request("screenStart", mapOf("maxHeight" to p.maxHeight, "fps" to p.fps, "quality" to p.quality)) { r ->
            if (!r.ok) {
                Toast.makeText(this, if (r.error == "windows_only") S.t("Bildschirm ansehen geht nur mit einem Windows-PC.", "Viewing the screen only works with a Windows PC.") else S.error(r.error), Toast.LENGTH_LONG).show()
                finish()
                return@request
            }
            monitors = r.data.asMap()["monitors"].asList().map { it.asMap() }
            monitor = monitors.firstOrNull { it["primary"] == true }?.long("id") ?: 0
            bar.findViewWithTag<View>("monitor")?.visibility = if (monitors.size > 1) View.VISIBLE else View.GONE
        }
        showBar()
        image.postDelayed(tickStats, 1000)
    }

    private fun show(w: Int, h: Int, data: ByteArray, off: Int, len: Int) {
        val i = next
        next = (next + 1) % buffers.size
        val reuse = buffers[i]?.takeIf { it.width == w && it.height == h && it.isMutable }
        val opts = BitmapFactory.Options().apply {
            inMutable = true
            inBitmap = reuse
            inPreferredConfig = Bitmap.Config.RGB_565
        }
        val bmp = try {
            BitmapFactory.decodeByteArray(data, off, len, opts)
        } catch (_: IllegalArgumentException) {
            // Buffer did not fit (size changed) – decode into a new one.
            BitmapFactory.decodeByteArray(data, off, len, BitmapFactory.Options().apply { inMutable = true; inPreferredConfig = Bitmap.Config.RGB_565 })
        } ?: return
        buffers[i] = bmp
        image.post {
            image.setImageBitmap(bmp)
            if (waiting.visibility == View.VISIBLE) waiting.visibility = View.GONE
        }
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

    override fun onState(state: RemoteClient.State) {
        if (state != RemoteClient.State.ONLINE) {
            Toast.makeText(this, S.t("Verbindung zum PC verloren", "Connection to the PC lost"), Toast.LENGTH_SHORT).show()
            finish()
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
        }
        super.onDestroy()
    }
}
