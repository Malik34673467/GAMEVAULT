package com.gamevault.remote

import android.app.Activity
import android.app.Notification
import android.app.PendingIntent
import android.app.Service
import android.content.Context
import android.content.Intent
import android.content.pm.ServiceInfo
import android.graphics.Color
import android.hardware.display.DisplayManager
import android.hardware.display.VirtualDisplay
import android.media.MediaCodec
import android.media.MediaCodecInfo
import android.media.MediaFormat
import android.media.projection.MediaProjection
import android.media.projection.MediaProjectionManager
import android.os.Build
import android.os.Bundle
import android.os.IBinder
import android.util.DisplayMetrics
import android.view.Surface
import android.view.WindowManager
import android.widget.Toast
import com.gamevault.remote.net.RemoteClient
import java.nio.ByteBuffer

/**
 * Sends the phone's screen to the PC: MediaProjection → hardware H.264 encoder →
 * the encrypted connection. Runs only after the user agreed to Android's prompt,
 * always with a visible notification and a stop button.
 */
class MirrorService : Service() {
    private var projection: MediaProjection? = null
    private var display: VirtualDisplay? = null
    private var codec: MediaCodec? = null
    private var surface: Surface? = null
    private var drain: Thread? = null
    @Volatile private var active = false
    @Volatile private var keyRequested = false
    private var stoppedByPc = false
    private val stateListener = object : RemoteClient.Listener {
        override fun onState(state: RemoteClient.State) {
            if (state != RemoteClient.State.ONLINE) { stoppedByPc = true; finish() }
        }
    }

    override fun onBind(intent: Intent?): IBinder? = null

    override fun onStartCommand(intent: Intent?, flags: Int, startId: Int): Int {
        if (intent?.action == ACTION_STOP) { finish(); return START_NOT_STICKY }
        val data: Intent? = if (Build.VERSION.SDK_INT >= 33) intent?.getParcelableExtra(EXTRA_DATA, Intent::class.java)
        else @Suppress("DEPRECATION") intent?.getParcelableExtra(EXTRA_DATA)
        val code = intent?.getIntExtra(EXTRA_CODE, 0) ?: 0
        if (data == null || code != Activity.RESULT_OK || active) { if (!active) stopSelf(); return START_NOT_STICKY }

        // Android requires the notification before the screen may be captured.
        try {
            if (Build.VERSION.SDK_INT >= 29) startForeground(Notifier.ID_MIRROR, notification(), ServiceInfo.FOREGROUND_SERVICE_TYPE_MEDIA_PROJECTION)
            else startForeground(Notifier.ID_MIRROR, notification())
        } catch (e: Exception) {
            stopSelf()
            return START_NOT_STICKY
        }
        instance = this
        active = true
        val store = App.instance.store
        val mpm = getSystemService(MEDIA_PROJECTION_SERVICE) as MediaProjectionManager
        val p = try { mpm.getMediaProjection(code, data) } catch (_: Exception) { null }
        if (p == null) { finish(); return START_NOT_STICKY }
        projection = p
        p.registerCallback(object : MediaProjection.Callback() {
            override fun onStop() { finish() }
        }, App.instance.main)

        val (w, h, dpi) = size(store.mirrorHeight)
        val fps = store.mirrorFps
        val kbps = store.mirrorBitrate
        App.instance.client.addListener(stateListener)
        App.instance.client.request("mirrorStart", mapOf("width" to w, "height" to h, "fps" to fps, "bitrateKbps" to kbps)) { r ->
            if (!r.ok) {
                Toast.makeText(this, S.error(r.error), Toast.LENGTH_LONG).show()
                stoppedByPc = true
                finish()
                return@request
            }
            if (!startEncoder(w, h, dpi, fps, kbps)) {
                Toast.makeText(this, S.t("Der Video-Encoder dieses Handys konnte nicht starten.", "This phone's video encoder could not start."), Toast.LENGTH_LONG).show()
                finish()
            }
        }
        return START_NOT_STICKY
    }

    /** Screen size scaled so the short side matches the chosen quality (480/720/1080). */
    private fun size(shortSide: Int): Triple<Int, Int, Int> {
        val wm = getSystemService(WINDOW_SERVICE) as WindowManager
        val (rw, rh) = if (Build.VERSION.SDK_INT >= 30) {
            val b = wm.currentWindowMetrics.bounds
            b.width() to b.height()
        } else {
            val m = DisplayMetrics()
            @Suppress("DEPRECATION") wm.defaultDisplay.getRealMetrics(m)
            m.widthPixels to m.heightPixels
        }
        val scale = minOf(1.0, shortSide.toDouble() / minOf(rw, rh))
        fun even16(v: Double) = maxOf(160, (v / 16).toInt() * 16)
        return Triple(even16(rw * scale), even16(rh * scale), resources.displayMetrics.densityDpi)
    }

    private fun startEncoder(w: Int, h: Int, dpi: Int, fps: Int, kbps: Int): Boolean {
        if (!active) return true
        // Large sizes some encoders refuse → try smaller ones.
        val tries = listOf(1.0, 0.75, 0.5).map { s -> (((w * s) / 16).toInt() * 16) to (((h * s) / 16).toInt() * 16) }
        for ((tw, th) in tries) {
            try {
                val format = MediaFormat.createVideoFormat(MediaFormat.MIMETYPE_VIDEO_AVC, tw, th).apply {
                    setInteger(MediaFormat.KEY_COLOR_FORMAT, MediaCodecInfo.CodecCapabilities.COLOR_FormatSurface)
                    setInteger(MediaFormat.KEY_BIT_RATE, kbps * 1000)
                    setInteger(MediaFormat.KEY_FRAME_RATE, fps)
                    setInteger(MediaFormat.KEY_I_FRAME_INTERVAL, 2)
                    // A still screen still sends an image now and then (new viewers, lost frames).
                    setLong(MediaFormat.KEY_REPEAT_PREVIOUS_FRAME_AFTER, 1_000_000L / fps * 3)
                    setInteger(MediaFormat.KEY_PRIORITY, 0)
                    if (Build.VERSION.SDK_INT >= 29) setInteger(MediaFormat.KEY_MAX_B_FRAMES, 0)
                }
                val c = MediaCodec.createEncoderByType(MediaFormat.MIMETYPE_VIDEO_AVC)
                try {
                    c.configure(format, null, null, MediaCodec.CONFIGURE_FLAG_ENCODE)
                } catch (e: Exception) {
                    c.release()
                    continue
                }
                val s = c.createInputSurface()
                c.start()
                codec = c
                surface = s
                display = projection?.createVirtualDisplay(
                    "GAMEVAULT", tw, th, dpi, DisplayManager.VIRTUAL_DISPLAY_FLAG_AUTO_MIRROR, s, null, null,
                )
                drain = Thread({ drainLoop(c) }, "gv-mirror").apply { start() }
                return true
            } catch (_: Exception) {
            }
        }
        return false
    }

    private fun drainLoop(c: MediaCodec) {
        val client = App.instance.client
        val info = MediaCodec.BufferInfo()
        var waitForKey = false
        while (active) {
            val idx = try { c.dequeueOutputBuffer(info, 100_000) } catch (_: Exception) { break }
            if (idx < 0) continue
            try {
                val buf: ByteBuffer = c.getOutputBuffer(idx) ?: continue
                if (info.size > 0) {
                    val config = info.flags and MediaCodec.BUFFER_FLAG_CODEC_CONFIG != 0
                    val key = info.flags and MediaCodec.BUFFER_FLAG_KEY_FRAME != 0
                    // Behind (slow Wi-Fi)? Skip frames until the next key frame instead of lagging.
                    if (!config && !key && (waitForKey || client.binaryBacklog() > BACKLOG_LIMIT)) {
                        if (!waitForKey) { waitForKey = true; keyRequested = true }
                    } else {
                        if (key) waitForKey = false
                        val packet = ByteArray(9 + info.size)
                        packet[0] = ((if (config) 1 else 0) or (if (key) 2 else 0)).toByte()
                        val ts = info.presentationTimeUs
                        for (i in 0 until 8) packet[1 + i] = (ts shr (56 - 8 * i)).toByte()
                        buf.position(info.offset)
                        buf.limit(info.offset + info.size)
                        buf.get(packet, 9, info.size)
                        client.sendBinary(packet)
                    }
                }
            } finally {
                try { c.releaseOutputBuffer(idx, false) } catch (_: Exception) {}
            }
            if (keyRequested && client.binaryBacklog() < BACKLOG_LIMIT / 2) {
                keyRequested = false
                try { c.setParameters(Bundle().apply { putInt(MediaCodec.PARAMETER_KEY_REQUEST_SYNC_FRAME, 0) }) } catch (_: Exception) {}
            }
        }
    }

    private fun finish() {
        if (!active && projection == null) { stopSelf(); return }
        val wasActive = active
        active = false
        App.instance.client.removeListener(stateListener)
        if (wasActive && !stoppedByPc) App.instance.client.request("mirrorStop") {}
        try { drain?.join(500) } catch (_: Exception) {}
        try { display?.release() } catch (_: Exception) {}
        try { codec?.stop() } catch (_: Exception) {}
        try { codec?.release() } catch (_: Exception) {}
        try { surface?.release() } catch (_: Exception) {}
        try { projection?.stop() } catch (_: Exception) {}
        display = null; codec = null; surface = null; projection = null
        if (instance === this) instance = null
        stopForeground(STOP_FOREGROUND_REMOVE)
        stopSelf()
        listeners.forEach { it() }
    }

    override fun onDestroy() {
        if (active) finish()
        super.onDestroy()
    }

    private fun notification(): Notification {
        val stop = PendingIntent.getService(this, 2, Intent(this, MirrorService::class.java).setAction(ACTION_STOP), PendingIntent.FLAG_IMMUTABLE)
        return Notification.Builder(this, Notifier.CH_MIRROR)
            .setSmallIcon(R.drawable.ic_stat_gv)
            .setColor(Color.parseColor("#F2555A"))
            .setContentTitle(S.t("Bildschirm wird geteilt", "Sharing your screen"))
            .setContentText(S.t("Dein PC sieht gerade deinen Handybildschirm.", "Your PC currently sees your phone screen."))
            .setOngoing(true)
            .setContentIntent(Notifier.openApp(this))
            .addAction(Notification.Action.Builder(null, S.t("Beenden", "Stop"), stop).build())
            .build()
    }

    companion object {
        private const val EXTRA_CODE = "code"
        private const val EXTRA_DATA = "data"
        private const val ACTION_STOP = "stop"
        private const val BACKLOG_LIMIT = 1_500_000L
        @Volatile private var instance: MirrorService? = null
        val listeners = java.util.concurrent.CopyOnWriteArrayList<() -> Unit>()

        val running: Boolean get() = instance?.active == true

        fun start(ctx: Context, resultCode: Int, data: Intent) {
            ctx.startForegroundService(
                Intent(ctx, MirrorService::class.java).putExtra(EXTRA_CODE, resultCode).putExtra(EXTRA_DATA, data),
            )
        }

        fun stop(ctx: Context) {
            val s = instance ?: return
            s.stoppedByPc = true
            App.instance.main.post { s.finish() }
        }

        /** The PC asked for a full picture (new viewer or lost frames). */
        fun requestKeyframe() {
            instance?.keyRequested = true
        }

        fun stopFromPhone(ctx: Context) {
            val s = instance ?: return
            App.instance.main.post { s.finish() }
        }
    }
}
