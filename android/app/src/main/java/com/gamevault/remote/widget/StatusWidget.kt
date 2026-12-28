package com.gamevault.remote.widget

import android.app.PendingIntent
import android.appwidget.AppWidgetManager
import android.appwidget.AppWidgetProvider
import android.content.ComponentName
import android.content.Context
import android.content.Intent
import android.graphics.Bitmap
import android.graphics.Canvas
import android.os.Build
import android.os.Bundle
import android.os.PowerManager
import android.util.SizeF
import android.widget.RemoteViews
import com.gamevault.remote.App
import com.gamevault.remote.MainActivity
import com.gamevault.remote.R
import com.gamevault.remote.S
import com.gamevault.remote.net.Json
import com.gamevault.remote.net.RemoteClient
import com.gamevault.remote.net.asMap
import com.gamevault.remote.net.dbl
import com.gamevault.remote.net.list
import com.gamevault.remote.net.long
import com.gamevault.remote.net.str
import com.gamevault.remote.ui.Covers
import com.gamevault.remote.ui.Theme
import java.util.Date

/** Home screen widget: is the PC on, what is running, how warm is it. */
class StatusWidget : AppWidgetProvider() {
    override fun onUpdate(ctx: Context, mgr: AppWidgetManager, ids: IntArray) {
        WidgetHub.draw(ctx, force = true)
        renew(ctx)
    }

    override fun onAppWidgetOptionsChanged(ctx: Context, mgr: AppWidgetManager, id: Int, options: Bundle?) = WidgetHub.draw(ctx, force = true)

    override fun onReceive(ctx: Context, intent: Intent) {
        if (intent.action == ACTION_REFRESH) renew(ctx) else super.onReceive(ctx, intent)
    }

    /** Asks the PC; Android gives a receiver about ten seconds for that. */
    private fun renew(ctx: Context) {
        val pending = goAsync()
        WidgetHub.refresh(ctx) { pending?.finish() }
    }

    companion object {
        const val ACTION_REFRESH = "com.gamevault.remote.WIDGET_REFRESH"
    }
}

/** Collects what the widget shows and draws it. All calls on the main thread. */
object WidgetHub {
    private const val WAIT_MS = 8_000L
    private const val EVERY_MS = 45_000L
    private const val KEY = "widget.last"

    private var pc: String? = null
    private var game: String? = null
    private var gameId: Long? = null
    private var gameSince: Long? = null
    private var cpu: Int? = null
    private var cpuTemp: Int? = null
    private var gpu: Int? = null
    private var gpuTemp: Int? = null
    private var ram: Int? = null
    private var cover: Bitmap? = null
    private var connecting = false
    private var drawn: Any? = null

    private val app get() = App.instance

    private fun ids(ctx: Context): IntArray = try {
        AppWidgetManager.getInstance(ctx)?.getAppWidgetIds(ComponentName(ctx, StatusWidget::class.java)) ?: IntArray(0)
    } catch (_: Exception) { IntArray(0) }

    fun exists(ctx: Context) = ids(ctx).isNotEmpty()

    // ----- News from the PC --------------------------------------------------------------

    private val tick = object : Runnable {
        override fun run() {
            app.main.removeCallbacks(this)
            if (app.client.state != RemoteClient.State.ONLINE || !exists(app)) return
            // Nobody looks at a dark screen.
            val power = app.getSystemService(PowerManager::class.java)
            if (power == null || power.isInteractive) fetch {}
            app.main.postDelayed(this, EVERY_MS)
        }
    }

    /** The connection came or went. */
    fun onState(state: RemoteClient.State) {
        if (!exists(app)) return
        app.main.removeCallbacks(gone)
        if (state == RemoteClient.State.ONLINE) { connecting = false; tick.run() }
        // Changing between Wi-Fi and mobile data takes a moment – that is not "off".
        else app.main.postDelayed(gone, 12_000)
    }

    private val gone = Runnable { if (app.client.state != RemoteClient.State.ONLINE && !connecting) draw(app) }

    /** The screen was unlocked: do not show old values. */
    fun onUnlocked() { if (exists(app)) tick.run() }

    /** A game started or ended on the PC. */
    fun onStatus(s: Map<String, Any?>) {
        if (!exists(app)) return
        take(s)
        draw(app)
    }

    private fun take(s: Map<String, Any?>) {
        // The one started last.
        val g = s.list("runningGames").map { it.asMap() }.maxByOrNull { it.long("startedAt") ?: 0 }
        val id = g?.long("gameId")
        if (id != gameId) cover = null
        gameId = id
        game = g?.str("title")
        gameSince = g?.long("startedAt")
        if (id != null && cover == null) Covers.get(id) { bmp -> if (gameId == id) { cover = bmp; draw(app) } }
    }

    private fun takeHw(s: Map<String, Any?>) {
        if (s.isEmpty()) return
        cpu = s.dbl("cpuPct")?.toInt()
        cpuTemp = s.dbl("cpuTempC")?.toInt()
        val g = s.list("gpus").firstOrNull().asMap()
        gpu = g.dbl("usagePct")?.toInt()
        gpuTemp = g.dbl("tempC")?.toInt()
        val total = s.long("ramTotal") ?: 0
        ram = if (total > 0) ((s.long("ramUsed") ?: 0) * 100 / total).toInt() else null
    }

    private fun fetch(done: () -> Unit) {
        app.client.request("status", timeoutSec = 5) { r ->
            if (r.ok) take(r.data.asMap())
            app.client.request("hw", timeoutSec = 5) { h ->
                if (h.ok) takeHw(h.data.asMap()["sample"].asMap())
                if (r.ok || h.ok) remember()
                draw(app)
                done()
            }
        }
    }

    /** Refresh button and the half-hourly update: connects for a moment if necessary. */
    fun refresh(ctx: Context, done: () -> Unit) {
        val c = app.client
        if (app.store.credentials == null) { draw(ctx); done(); return }
        if (c.state == RemoteClient.State.ONLINE) { fetch(done); return }
        var over = false
        lateinit var watch: RemoteClient.Listener
        val end = Runnable {
            if (!over) {
                over = true
                connecting = false
                c.removeListener(watch)
                app.releaseIfIdle()
                draw(ctx)
                done()
            }
        }
        watch = object : RemoteClient.Listener {
            override fun onState(state: RemoteClient.State) {
                if (state == RemoteClient.State.ONLINE) fetch { app.main.removeCallbacks(end); end.run() }
            }
        }
        connecting = true
        draw(ctx)
        c.addListener(watch)
        app.connectIfPaired()
        c.kick()
        app.main.postDelayed(end, WAIT_MS)
    }

    // ----- Memory: the last known name and time survive a restart ------------------------------

    private fun prefs(ctx: Context) = ctx.getSharedPreferences("gamevault", Context.MODE_PRIVATE)

    private fun remember() {
        pc = app.pcName()
        prefs(app).edit().putString(KEY, Json.write(mapOf("pc" to pc, "at" to System.currentTimeMillis()))).apply()
    }

    private fun lastSeen(ctx: Context): Map<String, Any?> = try {
        prefs(ctx).getString(KEY, null)?.let { Json.obj(it) } ?: emptyMap()
    } catch (_: Exception) { emptyMap() }

    // ----- Drawing ---------------------------------------------------------------------------------

    private fun clock(ctx: Context, ms: Long) = android.text.format.DateFormat.getTimeFormat(ctx).format(Date(ms))

    private fun state(ctx: Context): WidgetState {
        if (app.store.credentials == null) return WidgetState(
            "GAMEVAULT", "unpaired",
            S.t("Tippen, um dein Handy mit dem PC zu koppeln", "Tap to pair your phone with the PC"),
            S.t("Nicht gekoppelt", "Not paired"),
        )
        if (app.client.state != RemoteClient.State.ONLINE) {
            val last = lastSeen(ctx)
            val at = last.long("at")
            val today = at != null && android.text.format.DateUtils.isToday(at)
            val note = when {
                connecting -> S.t("Frage den PC …", "Asking the PC …")
                at == null -> S.t("Der PC ist gerade nicht erreichbar", "The PC cannot be reached right now")
                today -> S.t("Zuletzt an um ${clock(ctx, at!!)} Uhr", "Last seen at ${clock(ctx, at)}")
                else -> android.text.format.DateFormat.getDateFormat(ctx).format(Date(at!!)).let { S.t("Zuletzt an am $it", "Last seen on $it") }
            }
            return WidgetState(
                last.str("pc") ?: app.pcName(), if (connecting) "connecting" else "offline", note,
                if (connecting) S.t("Verbinde", "Connecting") else S.t("Aus", "Off"),
            )
        }
        return WidgetState(
            pc = app.pcName(), state = "online",
            note = S.t("Kein Spiel läuft", "No game running"),
            statusText = S.t("An", "On"),
            game = game,
            gameSince = gameSince?.let { S.t("seit ${clock(ctx, it * 1000)} Uhr", "since ${clock(ctx, it * 1000)}") },
            cpu = cpu, cpuTemp = cpuTemp, gpu = gpu, gpuTemp = gpuTemp, ram = ram,
        )
    }

    /** What a screen reader says. */
    private fun spoken(s: WidgetState) = listOfNotNull(
        s.pc, s.statusText, s.game ?: s.note,
        s.cpuTemp?.let { S.t("CPU $it Grad", "CPU $it degrees") },
        s.gpuTemp?.let { S.t("Grafikkarte $it Grad", "Graphics card $it degrees") },
    ).joinToString(", ")

    fun draw(ctx: Context, force: Boolean = false) {
        val all = ids(ctx)
        if (all.isEmpty()) return
        val s = state(ctx)
        // Only send a new picture when something on it changed.
        val key = listOf(s, cover != null, Theme.accent, Theme.heroA)
        if (!force && key == drawn) return
        drawn = key
        val mgr = AppWidgetManager.getInstance(ctx) ?: return
        for (id in all) try { mgr.updateAppWidget(id, views(ctx, mgr.getAppWidgetOptions(id), s)) } catch (e: Exception) {
            android.util.Log.w("GameVaultWidget", "widget could not be drawn", e)
        }
    }

    private fun views(ctx: Context, o: Bundle?, s: WidgetState): RemoteViews {
        if (Build.VERSION.SDK_INT >= 31) {
            @Suppress("DEPRECATION")
            val sizes = o?.getParcelableArrayList<SizeF>(AppWidgetManager.OPTION_APPWIDGET_SIZES)?.distinct().orEmpty().take(4)
            if (sizes.isNotEmpty()) {
                val d = sharpness(ctx, sizes.map { it.width * it.height })
                return RemoteViews(sizes.associateWith { one(ctx, it.width, it.height, s, d) })
            }
        }
        val minW = (o?.getInt(AppWidgetManager.OPTION_APPWIDGET_MIN_WIDTH) ?: 0).takeIf { it > 0 } ?: 320
        val minH = (o?.getInt(AppWidgetManager.OPTION_APPWIDGET_MIN_HEIGHT) ?: 0).takeIf { it > 0 } ?: 110
        val maxW = (o?.getInt(AppWidgetManager.OPTION_APPWIDGET_MAX_WIDTH) ?: 0).coerceAtLeast(minW)
        val maxH = (o?.getInt(AppWidgetManager.OPTION_APPWIDGET_MAX_HEIGHT) ?: 0).coerceAtLeast(minH)
        val d = sharpness(ctx, listOf(maxW.toFloat() * minH, minW.toFloat() * maxH))
        // First for the phone held sideways, second for upright.
        return RemoteViews(one(ctx, maxW.toFloat(), minH.toFloat(), s, d), one(ctx, minW.toFloat(), maxH.toFloat(), s, d))
    }

    /**
     * Pixels per dp. Android refuses a widget whose pictures together are larger than 1.5
     * screens; a widget pulled up to the whole screen is drawn a little coarser instead.
     */
    private fun sharpness(ctx: Context, areas: List<Float>): Float {
        val dm = ctx.resources.displayMetrics
        val d = dm.density.coerceIn(1f, 3f)
        val room = 0.9f * dm.widthPixels * dm.heightPixels
        val area = areas.sum().coerceAtLeast(1f)
        return if (area * d * d <= room) d else Math.sqrt((room / area).toDouble()).toFloat()
    }

    private fun one(ctx: Context, w: Float, h: Float, s: WidgetState, d: Float): RemoteViews {
        val pw = (w * d).toInt().coerceIn(1, 2400)
        val ph = (h * d).toInt().coerceIn(1, 2400)
        val bmp = Bitmap.createBitmap(pw, ph, Bitmap.Config.ARGB_8888)
        WidgetArt(d, WidgetColors(Theme.accent, Theme.heroA, Theme.heroB)).draw(Canvas(bmp), pw.toFloat(), ph.toFloat(), s, cover)
        val open = PendingIntent.getActivity(
            ctx, 20, Intent(ctx, MainActivity::class.java).addFlags(Intent.FLAG_ACTIVITY_NEW_TASK or Intent.FLAG_ACTIVITY_SINGLE_TOP),
            PendingIntent.FLAG_IMMUTABLE or PendingIntent.FLAG_UPDATE_CURRENT,
        )
        val again = PendingIntent.getBroadcast(
            ctx, 21, Intent(ctx, StatusWidget::class.java).setAction(StatusWidget.ACTION_REFRESH),
            PendingIntent.FLAG_IMMUTABLE or PendingIntent.FLAG_UPDATE_CURRENT,
        )
        return RemoteViews(ctx.packageName, R.layout.widget).apply {
            setImageViewBitmap(R.id.widget_art, bmp)
            setContentDescription(R.id.widget_art, spoken(s))
            setOnClickPendingIntent(R.id.widget_root, open)
            setOnClickPendingIntent(R.id.widget_refresh, again)
        }
    }

    /** Asks the launcher to put the widget on the home screen (More → App). */
    fun pin(ctx: Context): Boolean {
        val mgr = AppWidgetManager.getInstance(ctx) ?: return false
        if (!mgr.isRequestPinAppWidgetSupported) return false
        return try { mgr.requestPinAppWidget(ComponentName(ctx, StatusWidget::class.java), null, null) } catch (_: Exception) { false }
    }
}
