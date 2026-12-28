package com.gamevault.remote

import android.app.Notification
import android.app.NotificationManager
import android.app.PendingIntent
import android.app.Service
import android.content.Context
import android.content.Intent
import android.content.pm.ServiceInfo
import android.graphics.Color
import android.os.Build
import android.os.IBinder
import com.gamevault.remote.net.RemoteClient

/**
 * Keeps the connection to the PC while the app is in the background, so phone
 * notifications arrive. Shows a quiet, permanent notification (Android requires it).
 */
class RemoteService : Service() {
    override fun onBind(intent: Intent?): IBinder? = null

    override fun onStartCommand(intent: Intent?, flags: Int, startId: Int): Int {
        val app = App.instance
        if (intent?.action == ACTION_OFF) {
            app.setBackground(false)
            stopSelf()
            return START_NOT_STICKY
        }
        if (app.store.credentials == null || !app.store.background) {
            stopSelf()
            return START_NOT_STICKY
        }
        try {
            if (Build.VERSION.SDK_INT >= 29) {
                startForeground(Notifier.ID_SERVICE, build(this), ServiceInfo.FOREGROUND_SERVICE_TYPE_CONNECTED_DEVICE)
            } else {
                startForeground(Notifier.ID_SERVICE, build(this))
            }
        } catch (_: Exception) {
            // Android may refuse a start from the background – the app connects when opened.
            stopSelf()
            return START_NOT_STICKY
        }
        app.connectIfPaired()
        return START_STICKY
    }

    companion object {
        private const val ACTION_OFF = "off"
        @Volatile private var running = false

        fun start(ctx: Context) {
            if (running) return
            try {
                ctx.startForegroundService(Intent(ctx, RemoteService::class.java))
                running = true
            } catch (_: Exception) {
            }
        }

        fun stop(ctx: Context) {
            running = false
            ctx.stopService(Intent(ctx, RemoteService::class.java))
        }

        /** Refreshes the permanent notification with the current state. */
        fun update(ctx: Context) {
            if (!running) return
            val nm = ctx.getSystemService(Context.NOTIFICATION_SERVICE) as NotificationManager
            try { nm.notify(Notifier.ID_SERVICE, build(ctx)) } catch (_: SecurityException) {}
        }

        private fun build(ctx: Context): Notification {
            val app = App.instance
            val text = when (app.client.state) {
                RemoteClient.State.ONLINE -> S.t("Verbunden mit ${app.pcName()}", "Connected to ${app.pcName()}")
                RemoteClient.State.CONNECTING, RemoteClient.State.OFFLINE -> if (app.pausedUntil != null) S.t("Remote macht am PC Pause bis ${app.pausedUntil}", "Remote is paused on the PC until ${app.pausedUntil}") else if (app.client.state == RemoteClient.State.CONNECTING) S.t("Verbinde mit ${app.pcName()} …", "Connecting to ${app.pcName()} …") else S.t("${app.pcName()} nicht erreichbar – versuche es weiter", "${app.pcName()} not reachable – still trying")
                RemoteClient.State.DENIED -> S.t("Nicht mehr gekoppelt", "No longer paired")
                RemoteClient.State.CERT_CHANGED -> S.t("PC neu eingerichtet – bitte neu koppeln", "PC set up again – please pair again")
            }
            val off = PendingIntent.getService(
                ctx, 1, Intent(ctx, RemoteService::class.java).setAction(ACTION_OFF),
                PendingIntent.FLAG_IMMUTABLE,
            )
            return Notification.Builder(ctx, Notifier.CH_CONNECTION)
                .setSmallIcon(R.drawable.ic_stat_gv)
                .setColor(Color.parseColor("#8B6CFF"))
                .setContentTitle("GAMEVAULT Remote")
                .setContentText(text)
                .setOngoing(true)
                .setContentIntent(Notifier.openApp(ctx))
                .addAction(Notification.Action.Builder(null, S.t("Im Hintergrund trennen", "Disconnect in background"), off).build())
                .build()
        }
    }
}
