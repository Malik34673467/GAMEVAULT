package com.gamevault.remote

import android.Manifest
import android.annotation.SuppressLint
import android.app.Activity
import android.app.Notification
import android.app.PendingIntent
import android.app.Service
import android.content.Context
import android.content.Intent
import android.content.pm.PackageManager
import android.content.pm.ServiceInfo
import android.graphics.Color
import android.hardware.display.DisplayManager
import android.hardware.display.VirtualDisplay
import android.media.AudioAttributes
import android.media.AudioFormat
import android.media.AudioPlaybackCaptureConfiguration
import android.media.AudioRecord
import android.media.MediaCodec
import android.media.MediaCodecInfo
import android.media.MediaFormat
import android.media.projection.MediaProjection
import android.media.projection.MediaProjectionManager
import android.os.Build
import android.os.Bundle
import android.os.IBinder
import android.os.SystemClock
import android.util.DisplayMetrics
import android.view.Surface
import android.view.WindowManager
import android.widget.Toast
import com.gamevault.remote.net.RemoteClient
import com.gamevault.remote.net.asMap
import com.gamevault.remote.net.bool
import com.gamevault.remote.net.long
import java.nio.ByteBuffer

/**
 * Sends the phone's screen (and, if allowed, its sound) to the PC:
 * MediaProjection → hardware H.264 encoder (+ Opus/AAC for sound) → the encrypted
 * connection. Runs only after the user agreed to Android's prompt, always with a
 * visible notification and a stop button.
 *
 * Smoothness: the video bitrate adapts to the Wi-Fi – when frames pile up on the
 * way to the PC the encoder gets a lower bitrate at once and slowly more again
 * afterwards, instead of stuttering. Only when the queue is really full are frames
 * skipped until the next key frame.
 */
class MirrorService : Service() {
    private var projection: MediaProjection? = null
    private var display: VirtualDisplay? = null
    private var codec: MediaCodec? = null
    private var surface: Surface? = null
    private var drain: Thread? = null
    private var audioThread: Thread? = null
    private var audioRecord: AudioRecord? = null
    private var audioCodec: MediaCodec? = null
    @Volatile private var active = false
    @Volatile private var keyRequested = false
    @Volatile private var stoppedByPc = false
    @Volatile private var targetKbps = 6000
    @Volatile var withAudio = false
        private set
    /** What was asked at the start – asked again after a reconnect. */
    private var lastAsk: Map<String, Any?>? = null
    /** Codec set-up packets, sent again after a reconnect (a restarted PC needs them). */
    @Volatile private var videoConfig: ByteArray? = null
    @Volatile private var audioConfig: ByteArray? = null
    /** Since when the PC is not reachable (0 = connected). Sharing waits, it does not stop. */
    @Volatile var offlineSince = 0L
        private set
    private val stateListener = object : RemoteClient.Listener {
        override fun onState(state: RemoteClient.State) {
            when (state) {
                RemoteClient.State.ONLINE -> if (active && offlineSince != 0L) resume()
                RemoteClient.State.DENIED, RemoteClient.State.CERT_CHANGED -> { stoppedByPc = true; finish() }
                else -> if (active && offlineSince == 0L) {
                    val mark = SystemClock.elapsedRealtime()
                    offlineSince = mark
                    // Gone for long (PC off): end the sharing after all.
                    App.instance.main.postDelayed({ if (active && offlineSince == mark) { stoppedByPc = true; finish() } }, OFFLINE_GRACE_MS)
                    listeners.forEach { it() }
                }
            }
        }
    }

    /** Back online: tell the PC again, resend the set-up, start with a key frame. */
    private fun resume() {
        val ask = lastAsk ?: return
        App.instance.client.request("mirrorStart", ask) { r ->
            if (!active) return@request
            if (!r.ok) {
                Toast.makeText(this, S.error(r.error), Toast.LENGTH_LONG).show()
                stoppedByPc = true
                finish()
                return@request
            }
            offlineSince = 0L
            videoConfig?.let { App.instance.client.sendBinary(it) }
            audioConfig?.let { App.instance.client.sendBinary(it) }
            keyRequested = true
            listeners.forEach { it() }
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
        stoppedByPc = false
        val store = App.instance.store
        val mpm = getSystemService(MEDIA_PROJECTION_SERVICE) as MediaProjectionManager
        val p = try { mpm.getMediaProjection(code, data) } catch (_: Exception) { null }
        if (p == null) { finish(); return START_NOT_STICKY }
        projection = p
        p.registerCallback(object : MediaProjection.Callback() {
            override fun onStop() { finish() }
        }, App.instance.main)

        val (w, h, dpi) = size(store.mirrorHeight)
        val audio = audioFormat(store.mirrorAudio)
        val ask = mutableMapOf<String, Any?>("width" to w, "height" to h, "fps" to store.mirrorFps, "bitrateKbps" to store.mirrorBitrate)
        if (audio != null) ask["audio"] = mapOf("codec" to audio.first, "sampleRate" to SAMPLE_RATE, "channels" to 2)
        lastAsk = ask
        offlineSince = 0L
        App.instance.client.addListener(stateListener)
        App.instance.client.request("mirrorStart", ask) { r ->
            if (!r.ok) {
                Toast.makeText(this, S.error(r.error), Toast.LENGTH_LONG).show()
                stoppedByPc = true
                finish()
                return@request
            }
            // The PC may lower size and frame rate (its limits for this phone) or refuse sound.
            val m = r.data.asMap()
            val fw = m.long("width")?.toInt() ?: w
            val fh = m.long("height")?.toInt() ?: h
            val fps = m.long("fps")?.toInt() ?: store.mirrorFps
            targetKbps = m.long("bitrateKbps")?.toInt() ?: store.mirrorBitrate
            if (!startEncoder(fw, fh, dpi, fps, targetKbps)) {
                Toast.makeText(this, S.t("Der Video-Encoder dieses Handys konnte nicht starten.", "This phone's video encoder could not start."), Toast.LENGTH_LONG).show()
                finish()
                return@request
            }
            if (audio != null && m.bool("audio")) startAudio(audio.first, audio.second)
            listeners.forEach { it() }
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

    // ----- Video -------------------------------------------------------------------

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
                    setInteger(MediaFormat.KEY_OPERATING_RATE, fps)
                    if (Build.VERSION.SDK_INT >= 29) {
                        setInteger(MediaFormat.KEY_MAX_B_FRAMES, 0)
                        setFloat(MediaFormat.KEY_MAX_FPS_TO_ENCODER, fps.toFloat())
                    }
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
                drain = Thread({ drainLoop(c) }, "gv-mirror").apply { priority = Thread.MAX_PRIORITY; start() }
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
        var kbps = targetKbps
        var lastCheck = SystemClock.elapsedRealtime()
        var calmSince = lastCheck
        while (active) {
            val idx = try { c.dequeueOutputBuffer(info, 50_000) } catch (_: Exception) { break }
            if (idx >= 0) {
                try {
                    val buf: ByteBuffer = c.getOutputBuffer(idx) ?: continue
                    if (info.size > 0) {
                        val config = info.flags and MediaCodec.BUFFER_FLAG_CODEC_CONFIG != 0
                        val key = info.flags and MediaCodec.BUFFER_FLAG_KEY_FRAME != 0
                        if (!config && !key && (waitForKey || client.binaryBacklog() > HARD_LIMIT)) {
                            // Really congested: skip until the next key frame instead of lagging.
                            if (!waitForKey) { waitForKey = true; keyRequested = true }
                        } else {
                            if (key) waitForKey = false
                            val pkt = packet(if (config) 1 else if (key) 2 else 0, info.presentationTimeUs, buf, info)
                            if (config) videoConfig = pkt
                            // Not connected right now: continue with a key frame when back.
                            if (!client.sendBinary(pkt) && !config) waitForKey = true
                        }
                    }
                } finally {
                    try { c.releaseOutputBuffer(idx, false) } catch (_: Exception) {}
                }
            }
            // Adapt the bitrate to the network a few times per second.
            val now = SystemClock.elapsedRealtime()
            if (now - lastCheck >= 250) {
                lastCheck = now
                val backlog = client.binaryBacklog()
                val next = when {
                    backlog > SOFT_LIMIT -> { calmSince = now; maxOf(targetKbps / 4, (kbps * 0.7).toInt()) }
                    backlog < SOFT_LIMIT / 4 && now - calmSince > 2000 -> { calmSince = now; minOf(targetKbps, (kbps * 1.15).toInt() + 100) }
                    else -> kbps
                }
                if (next != kbps) {
                    kbps = next
                    try { c.setParameters(Bundle().apply { putInt(MediaCodec.PARAMETER_KEY_VIDEO_BITRATE, kbps * 1000) }) } catch (_: Exception) {}
                }
            }
            if (keyRequested && client.binaryBacklog() < SOFT_LIMIT) {
                keyRequested = false
                try { c.setParameters(Bundle().apply { putInt(MediaCodec.PARAMETER_KEY_REQUEST_SYNC_FRAME, 0) }) } catch (_: Exception) {}
            }
        }
    }

    // ----- Sound -------------------------------------------------------------------

    /** Opus where the phone has an encoder (Android 10+), else AAC; null = no sound. */
    private fun audioFormat(wanted: Boolean): Pair<String, String>? {
        if (!wanted || Build.VERSION.SDK_INT < 29) return null
        if (checkSelfPermission(Manifest.permission.RECORD_AUDIO) != PackageManager.PERMISSION_GRANTED) return null
        val list = android.media.MediaCodecList(android.media.MediaCodecList.REGULAR_CODECS)
        fun has(mime: String) = list.codecInfos.any { ci -> ci.isEncoder && ci.supportedTypes.any { it.equals(mime, true) } }
        return when {
            has(MediaFormat.MIMETYPE_AUDIO_OPUS) -> "opus" to MediaFormat.MIMETYPE_AUDIO_OPUS
            has(MediaFormat.MIMETYPE_AUDIO_AAC) -> "aac" to MediaFormat.MIMETYPE_AUDIO_AAC
            else -> null
        }
    }

    @SuppressLint("MissingPermission")
    private fun startAudio(name: String, mime: String) {
        if (Build.VERSION.SDK_INT < 29) return
        val proj = projection ?: return
        try {
            val capture = AudioPlaybackCaptureConfiguration.Builder(proj)
                .addMatchingUsage(AudioAttributes.USAGE_MEDIA)
                .addMatchingUsage(AudioAttributes.USAGE_GAME)
                .addMatchingUsage(AudioAttributes.USAGE_UNKNOWN)
                .build()
            val fmt = AudioFormat.Builder()
                .setEncoding(AudioFormat.ENCODING_PCM_16BIT)
                .setSampleRate(SAMPLE_RATE)
                .setChannelMask(AudioFormat.CHANNEL_IN_STEREO)
                .build()
            val minBuf = AudioRecord.getMinBufferSize(SAMPLE_RATE, AudioFormat.CHANNEL_IN_STEREO, AudioFormat.ENCODING_PCM_16BIT)
            val rec = AudioRecord.Builder()
                .setAudioFormat(fmt)
                .setBufferSizeInBytes(maxOf(minBuf, FRAME_BYTES * 4))
                .setAudioPlaybackCaptureConfig(capture)
                .build()
            val enc = MediaCodec.createEncoderByType(mime)
            val af = MediaFormat.createAudioFormat(mime, SAMPLE_RATE, 2).apply {
                setInteger(MediaFormat.KEY_BIT_RATE, if (name == "opus") 96_000 else 128_000)
                if (name == "aac") setInteger(MediaFormat.KEY_AAC_PROFILE, MediaCodecInfo.CodecProfileLevel.AACObjectLC)
                setInteger(MediaFormat.KEY_MAX_INPUT_SIZE, FRAME_BYTES * 2)
            }
            enc.configure(af, null, null, MediaCodec.CONFIGURE_FLAG_ENCODE)
            enc.start()
            rec.startRecording()
            audioRecord = rec
            audioCodec = enc
            withAudio = true
            audioThread = Thread({ audioLoop(rec, enc, name) }, "gv-audio").apply { start() }
        } catch (_: Exception) {
            withAudio = false
            try { audioRecord?.release() } catch (_: Exception) {}
            try { audioCodec?.release() } catch (_: Exception) {}
            audioRecord = null
            audioCodec = null
        }
    }

    private fun audioLoop(rec: AudioRecord, enc: MediaCodec, name: String) {
        val client = App.instance.client
        val pcm = ByteArray(FRAME_BYTES)
        val info = MediaCodec.BufferInfo()
        var samples = 0L
        while (active) {
            val n = try { rec.read(pcm, 0, pcm.size) } catch (_: Exception) { break }
            if (n <= 0) continue
            try {
                val inIdx = enc.dequeueInputBuffer(10_000)
                if (inIdx >= 0) {
                    val ib = enc.getInputBuffer(inIdx) ?: continue
                    ib.clear()
                    val len = minOf(n, ib.remaining())
                    ib.put(pcm, 0, len)
                    enc.queueInputBuffer(inIdx, 0, len, samples * 1_000_000L / SAMPLE_RATE, 0)
                    samples += len / 4
                }
                while (true) {
                    val outIdx = enc.dequeueOutputBuffer(info, 0)
                    if (outIdx < 0) break
                    val ob = enc.getOutputBuffer(outIdx)
                    if (ob != null && info.size > 0) {
                        val config = info.flags and MediaCodec.BUFFER_FLAG_CODEC_CONFIG != 0
                        // Opus needs no configuration on the PC; AAC sends its AudioSpecificConfig.
                        val skip = config && name == "opus"
                        // Sound is small – it is only dropped when the line is badly congested.
                        if (!skip && client.binaryBacklog() < HARD_LIMIT) {
                            val pkt = packet(4 or (if (config) 1 else 0), info.presentationTimeUs, ob, info)
                            if (config) audioConfig = pkt
                            client.sendBinary(pkt)
                        }
                    }
                    enc.releaseOutputBuffer(outIdx, false)
                }
            } catch (_: Exception) {
                break
            }
        }
    }

    private fun packet(flags: Int, ts: Long, buf: ByteBuffer, info: MediaCodec.BufferInfo): ByteArray {
        val p = ByteArray(9 + info.size)
        p[0] = flags.toByte()
        for (i in 0 until 8) p[1 + i] = (ts shr (56 - 8 * i)).toByte()
        buf.position(info.offset)
        buf.limit(info.offset + info.size)
        buf.get(p, 9, info.size)
        return p
    }

    // ----- Stop ----------------------------------------------------------------------

    private fun finish() {
        recorded = false
        if (!active && projection == null) { stopSelf(); return }
        val wasActive = active
        active = false
        App.instance.client.removeListener(stateListener)
        if (wasActive && !stoppedByPc) App.instance.client.request("mirrorStop") {}
        // The worker threads notice `active == false` within ~50 ms; release in the background.
        val d = drain
        val a = audioThread
        val toRelease = listOf(display, codec, surface, projection, audioRecord, audioCodec)
        display = null; codec = null; surface = null; projection = null; audioRecord = null; audioCodec = null
        withAudio = false
        Thread {
            try { d?.join(500) } catch (_: Exception) {}
            try { a?.join(500) } catch (_: Exception) {}
            for (x in toRelease) {
                try {
                    when (x) {
                        is VirtualDisplay -> x.release()
                        is MediaCodec -> { try { x.stop() } catch (_: Exception) {}; x.release() }
                        is Surface -> x.release()
                        is AudioRecord -> { try { x.stop() } catch (_: Exception) {}; x.release() }
                        is MediaProjection -> x.stop()
                    }
                } catch (_: Exception) {
                }
            }
        }.start()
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
            .setContentText(if (recorded) S.t("Dein PC nimmt den Bildschirm gerade auf.", "Your PC is recording the screen.") else S.t("Dein PC sieht und hört gerade dein Handy.", "Your PC currently sees and hears your phone."))
            .setOngoing(true)
            .setContentIntent(Notifier.openApp(this))
            .addAction(Notification.Action.Builder(null, S.t("Beenden", "Stop"), stop).build())
            .build()
    }

    companion object {
        /** The PC records what it sees – the notification says so. */
        @Volatile private var recorded = false

        fun recorded(ctx: Context, on: Boolean) {
            val s = instance ?: return
            recorded = on
            val nm = ctx.getSystemService(Context.NOTIFICATION_SERVICE) as android.app.NotificationManager
            try { nm.notify(Notifier.ID_MIRROR, s.notification()) } catch (_: SecurityException) {}
        }

        private const val EXTRA_CODE = "code"
        private const val EXTRA_DATA = "data"
        private const val ACTION_STOP = "stop"
        /** Over this, the encoder gets a lower bitrate. */
        private const val SOFT_LIMIT = 400_000L
        /** Over this, frames are skipped until the next key frame. */
        private const val HARD_LIMIT = 2_000_000L
        private const val SAMPLE_RATE = 48_000
        /** PC not reachable this long: the sharing ends after all. */
        private const val OFFLINE_GRACE_MS = 10 * 60 * 1000L
        /** 20 ms of 16-bit stereo – one Opus frame. */
        private const val FRAME_BYTES = SAMPLE_RATE / 50 * 4
        @Volatile private var instance: MirrorService? = null
        val listeners = java.util.concurrent.CopyOnWriteArrayList<() -> Unit>()

        val running: Boolean get() = instance?.active == true
        /** Sharing waits for the PC (connection lost for the moment). */
        val waiting: Boolean get() = (instance?.offlineSince ?: 0L) != 0L
        val audioOn: Boolean get() = instance?.withAudio == true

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
