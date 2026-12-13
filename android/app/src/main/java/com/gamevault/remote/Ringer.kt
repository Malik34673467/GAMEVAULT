package com.gamevault.remote

import android.app.Notification
import android.app.NotificationManager
import android.app.PendingIntent
import android.content.BroadcastReceiver
import android.content.Context
import android.content.Intent
import android.content.IntentFilter
import android.graphics.Color
import android.media.AudioAttributes
import android.media.AudioManager
import android.media.MediaPlayer
import android.media.RingtoneManager
import android.os.Build
import android.os.VibrationEffect
import android.os.Vibrator
import android.os.VibratorManager

/** "Find my phone": loud ringtone + vibration until stopped or the time is up. */
object Ringer {
    private var player: MediaPlayer? = null
    private var vibrator: Vibrator? = null
    private var oldVolume = -1
    private const val ACTION_STOP = "com.gamevault.remote.STOP_RING"
    private const val ID = 9
    private val stopper = Runnable { stop() }
    private var receiverRegistered = false

    fun start(app: App, seconds: Int) {
        stop()
        val am = app.getSystemService(Context.AUDIO_SERVICE) as AudioManager
        try {
            oldVolume = am.getStreamVolume(AudioManager.STREAM_ALARM)
            am.setStreamVolume(AudioManager.STREAM_ALARM, am.getStreamMaxVolume(AudioManager.STREAM_ALARM), 0)
        } catch (_: Exception) {
            oldVolume = -1
        }
        val uri = RingtoneManager.getDefaultUri(RingtoneManager.TYPE_ALARM) ?: RingtoneManager.getDefaultUri(RingtoneManager.TYPE_RINGTONE)
        try {
            player = MediaPlayer().apply {
                setAudioAttributes(AudioAttributes.Builder().setUsage(AudioAttributes.USAGE_ALARM).setContentType(AudioAttributes.CONTENT_TYPE_SONIFICATION).build())
                setDataSource(app, uri)
                isLooping = true
                prepare()
                start()
            }
        } catch (_: Exception) {
            player = null
        }
        vibrator = if (Build.VERSION.SDK_INT >= 31) {
            (app.getSystemService(Context.VIBRATOR_MANAGER_SERVICE) as VibratorManager).defaultVibrator
        } else {
            @Suppress("DEPRECATION") app.getSystemService(Context.VIBRATOR_SERVICE) as Vibrator
        }
        try { vibrator?.vibrate(VibrationEffect.createWaveform(longArrayOf(0, 600, 400), 0)) } catch (_: Exception) {}

        if (!receiverRegistered) {
            val filter = IntentFilter(ACTION_STOP)
            val r = object : BroadcastReceiver() {
                override fun onReceive(c: Context?, i: Intent?) = stop()
            }
            if (Build.VERSION.SDK_INT >= 33) app.registerReceiver(r, filter, Context.RECEIVER_NOT_EXPORTED) else app.registerReceiver(r, filter)
            receiverRegistered = true
        }
        val stopIntent = PendingIntent.getBroadcast(app, 3, Intent(ACTION_STOP).setPackage(app.packageName), PendingIntent.FLAG_IMMUTABLE)
        val n = Notification.Builder(app, Notifier.CH_ALERTS)
            .setSmallIcon(R.drawable.ic_stat_gv)
            .setColor(Color.parseColor("#8B6CFF"))
            .setContentTitle(S.t("Dein PC sucht dieses Handy", "Your PC is looking for this phone"))
            .setContentText(S.t("Tippen zum Stoppen", "Tap to stop"))
            .setContentIntent(stopIntent)
            .setDeleteIntent(stopIntent)
            .addAction(Notification.Action.Builder(null, S.t("Stopp", "Stop"), stopIntent).build())
            .setAutoCancel(true)
            .build()
        try { (app.getSystemService(Context.NOTIFICATION_SERVICE) as NotificationManager).notify(ID, n) } catch (_: SecurityException) {}
        app.main.removeCallbacks(stopper)
        app.main.postDelayed(stopper, seconds.coerceIn(5, 60) * 1000L)
    }

    fun stop() {
        val app = App.instance
        app.main.removeCallbacks(stopper)
        try { player?.stop() } catch (_: Exception) {}
        try { player?.release() } catch (_: Exception) {}
        player = null
        try { vibrator?.cancel() } catch (_: Exception) {}
        vibrator = null
        if (oldVolume >= 0) {
            try { (app.getSystemService(Context.AUDIO_SERVICE) as AudioManager).setStreamVolume(AudioManager.STREAM_ALARM, oldVolume, 0) } catch (_: Exception) {}
            oldVolume = -1
        }
        try { (app.getSystemService(Context.NOTIFICATION_SERVICE) as NotificationManager).cancel(ID) } catch (_: Exception) {}
    }
}
