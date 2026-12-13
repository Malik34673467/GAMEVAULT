package com.gamevault.remote

import android.app.Notification
import android.app.NotificationChannel
import android.app.NotificationManager
import android.app.PendingIntent
import android.content.Context
import android.content.Intent
import android.graphics.Color
import com.gamevault.remote.net.str

/**
 * Phone notifications for messages from the PC. The user picks the groups in the
 * app; everything arrives over the app's own connection (no cloud service).
 */
class Notifier(private val ctx: Context) {
    private val nm = ctx.getSystemService(Context.NOTIFICATION_SERVICE) as NotificationManager
    private var nextId = 100

    init {
        nm.createNotificationChannel(
            NotificationChannel(CH_ALERTS, S.t("Meldungen vom PC", "Messages from the PC"), NotificationManager.IMPORTANCE_HIGH),
        )
        nm.createNotificationChannel(
            NotificationChannel(CH_CONNECTION, S.t("Verbindung", "Connection"), NotificationManager.IMPORTANCE_MIN).apply {
                setShowBadge(false)
            },
        )
        nm.createNotificationChannel(
            NotificationChannel(CH_MIRROR, S.t("Bildschirm teilen", "Screen sharing"), NotificationManager.IMPORTANCE_LOW),
        )
    }

    data class Group(val id: String, val de: String, val en: String) {
        val label get() = S.t(de, en)
    }

    fun groupOf(kind: String): String = when (kind) {
        "downloadDone" -> "downloadDone"
        "downloadFailed" -> "downloadFailed"
        "notifyDownloads" -> "downloadDone"
        "pcShutdown", "pcRestart" -> "power"
        "notifyCrash" -> "crash"
        "tempAlert" -> "temp"
        "test" -> "test"
        else -> "messages"
    }

    fun fromPc(m: Map<String, Any?>) {
        val kind = m.str("kind") ?: "messages"
        val group = groupOf(kind)
        if (group != "test" && !App.instance.store.notifyEnabled(group)) return
        show(m.str("title") ?: "GAMEVAULT", m.str("body") ?: "", nextId++)
    }

    fun connectionLost() {
        if (!App.instance.store.notifyEnabled("connection")) return
        show(
            S.t("Verbindung zum PC verloren", "Connection to the PC lost"),
            S.t("GAMEVAULT verbindet sich automatisch neu, sobald der PC erreichbar ist.", "GAMEVAULT reconnects automatically once the PC is reachable."),
            ID_LOST,
        )
    }

    fun connectionBack() = nm.cancel(ID_LOST)

    fun unpaired() = show(
        S.t("Nicht mehr gekoppelt", "No longer paired"),
        S.t("Der PC kennt dieses Handy nicht mehr. Bitte neu koppeln.", "The PC no longer knows this phone. Please pair again."),
        ID_LOST,
    )

    private fun show(title: String, body: String, id: Int) {
        val n = Notification.Builder(ctx, CH_ALERTS)
            .setSmallIcon(R.drawable.ic_stat_gv)
            .setColor(Color.parseColor("#8B6CFF"))
            .setContentTitle(title)
            .setContentText(body)
            .setStyle(Notification.BigTextStyle().bigText(body))
            .setContentIntent(openApp(ctx))
            .setAutoCancel(true)
            .build()
        try { nm.notify(id, n) } catch (_: SecurityException) {}
    }

    companion object {
        const val CH_ALERTS = "alerts"
        const val CH_CONNECTION = "connection"
        const val CH_MIRROR = "mirror"
        const val ID_SERVICE = 1
        const val ID_MIRROR = 2
        const val ID_LOST = 3

        val GROUPS = listOf(
            Group("downloadDone", "Download fertig", "Download finished"),
            Group("downloadFailed", "Download fehlgeschlagen", "Download failed"),
            Group("power", "PC fährt herunter / startet neu", "PC shuts down / restarts"),
            Group("crash", "Spiel abgestürzt", "Game crashed"),
            Group("temp", "Kritische Temperatur", "Critical temperature"),
            Group("connection", "Verbindung verloren", "Connection lost"),
            Group("messages", "Wichtige Meldungen (Guardian, Speicher, Updates …)", "Important messages (Guardian, storage, updates …)"),
        )

        fun openApp(ctx: Context): PendingIntent = PendingIntent.getActivity(
            ctx, 0,
            Intent(ctx, MainActivity::class.java).addFlags(Intent.FLAG_ACTIVITY_SINGLE_TOP or Intent.FLAG_ACTIVITY_CLEAR_TOP),
            PendingIntent.FLAG_IMMUTABLE or PendingIntent.FLAG_UPDATE_CURRENT,
        )
    }
}
