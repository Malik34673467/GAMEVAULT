package com.gamevault.remote

import android.app.Activity
import android.app.Application
import android.content.BroadcastReceiver
import android.content.ClipboardManager
import android.content.Context
import android.content.Intent
import android.content.IntentFilter
import android.net.ConnectivityManager
import android.net.Network
import android.os.BatteryManager
import android.os.Build
import android.os.Bundle
import android.os.Handler
import android.os.Looper
import com.gamevault.remote.net.RemoteClient
import com.gamevault.remote.net.asMap
import com.gamevault.remote.net.str
import com.gamevault.remote.widget.WidgetHub

/** Holds the one connection to the PC for the whole app (screens and services). */
class App : Application() {
    lateinit var store: Store
        private set
    lateinit var client: RemoteClient
        private set
    lateinit var notifier: Notifier
        private set

    val main = Handler(Looper.getMainLooper())
    /** The PC ended the connection on purpose; wait until the app is opened again. */
    var pausedByPc = false
        private set
    /** The PC's schedule: Remote sleeps there until this time ("08:00"). */
    var pausedUntil: String? = null
        private set
    private var visible = 0
    private var resumed: java.lang.ref.WeakReference<Activity>? = null
    /** The activity in front, if any (for questions like "allow control?"). */
    val resumedActivity: Activity? get() = resumed?.get()
    private class Report(val battery: Int, val charging: Boolean, val version: String, val photos: Boolean)
    private var lastReported: Report? = null
    private var wasOnline = false
    private val lostCheck = Runnable {
        if (wasOnline && client.state != RemoteClient.State.ONLINE && store.credentials != null && pausedUntil == null) notifier.connectionLost()
    }
    private val idleStop = Runnable {
        if (visible == 0 && !store.background) {
            wasOnline = false
            client.stop()
        }
    }

    override fun onCreate() {
        super.onCreate()
        instance = this
        com.gamevault.remote.ui.Theme.load(this)
        store = Store(this)
        notifier = Notifier(this)
        UpdateJob.schedule(this)
        client = RemoteClient { r -> main.post(r) }
        client.addListener(object : RemoteClient.Listener {
            override fun onWelcome(welcome: Map<String, Any?>) {
                ClipSync.setPc(welcome["clipSync"] == true, fresh = false)
                if (resumedActivity?.hasWindowFocus() == true) ClipSync.look()
            }

            override fun onState(state: RemoteClient.State) {
                if (state == RemoteClient.State.ONLINE) pausedUntil = null
                RemoteService.update(this@App)
                WidgetHub.onState(state)
                RemoteControl.check()
                when (state) {
                    RemoteClient.State.ONLINE -> {
                        main.removeCallbacks(lostCheck)
                        if (wasOnline) notifier.connectionBack()
                        wasOnline = true
                        client.connectedHost?.let { store.rememberHost(it) }
                        // New addresses of the PC (e.g. Tailscale) are kept for the next time.
                        store.addHosts(client.extraHosts)
                        Transfers.resumeAll()
                        lastReported = null
                        reportDeviceInfo()
                    }
                    // Short drops (Wi-Fi roaming) are not worth a message.
                    RemoteClient.State.OFFLINE, RemoteClient.State.CONNECTING ->
                        if (wasOnline) { main.removeCallbacks(lostCheck); main.postDelayed(lostCheck, 15_000) }
                    RemoteClient.State.DENIED -> unpairedBy("denied")
                    // Keep the pairing: the banner offers "pair again" (a wrong guess must not unpair).
                    RemoteClient.State.CERT_CHANGED -> notifier.certChanged()
                }
            }

            override fun onEvent(event: String, data: Any?) {
                when (event) {
                    "status" -> WidgetHub.onStatus(data.asMap())
                    "notify" -> notifier.fromPc(data.asMap())
                    "mirrorStop" -> MirrorService.stop(this@App)
                    "keyframe" -> MirrorService.requestKeyframe()
                    "perms" -> if (!client.can("mirror")) MirrorService.stop(this@App)
                    "ring" -> Ringer.start(this@App, (data.asMap()["seconds"] as? Number)?.toInt() ?: 30)
                    "text" -> fromPcText(data.asMap())
                    "clip" -> data.asMap().str("text")?.let { ClipSync.fromPc(it) }
                    "clipSync" -> ClipSync.setPc(data.asMap()["on"] == true, fresh = true)
                    "photos" -> Photos.list(data.asMap())
                    "photoGet" -> Photos.send(data.asMap())
                    "recording" -> MirrorService.recorded(this@App, data.asMap()["on"] == true)
                    "pause" -> pausedUntil = data.asMap().str("until")
                    "goodbye" -> goodbye(data.asMap().str("reason"))
                    "fileOffer" -> Transfers.offered(data.asMap())
                    "control" -> RemoteControl.fromPc(this@App, data.asMap())
                }
            }
        })
        client.subscribe("notify", "status")
        // Control from the PC ends together with screen sharing.
        MirrorService.listeners.add { RemoteControl.check() }

        (getSystemService(CONNECTIVITY_SERVICE) as ConnectivityManager).registerDefaultNetworkCallback(
            object : ConnectivityManager.NetworkCallback() {
                override fun onAvailable(network: Network) { main.post { client.kick() } }
            },
        )

        // Copied while the app is open (Android tells only the app in front).
        (getSystemService(CLIPBOARD_SERVICE) as ClipboardManager).addPrimaryClipChangedListener {
            if (resumedActivity?.hasWindowFocus() == true) ClipSync.look()
        }

        // Battery level/charging for the device card on the PC.
        registerReceiver(object : BroadcastReceiver() {
            override fun onReceive(c: Context?, i: Intent?) = reportDeviceInfo(i)
        }, IntentFilter(Intent.ACTION_BATTERY_CHANGED))

        // The widget gets fresh values as soon as the phone is unlocked.
        registerReceiver(object : BroadcastReceiver() {
            override fun onReceive(c: Context?, i: Intent?) = WidgetHub.onUnlocked()
        }, IntentFilter(Intent.ACTION_USER_PRESENT))

        registerActivityLifecycleCallbacks(object : ActivityLifecycleCallbacks {
            override fun onActivityStarted(a: Activity) {
                visible++
                client.foreground = true
                main.removeCallbacks(idleStop)
                Ringer.stop()
                pausedByPc = false
                connectIfPaired()
            }
            override fun onActivityStopped(a: Activity) {
                visible--
                if (visible == 0) client.foreground = false
                if (visible == 0 && !store.background) main.postDelayed(idleStop, 30_000)
            }
            override fun onActivityCreated(a: Activity, b: Bundle?) {}
            override fun onActivityResumed(a: Activity) { resumed = java.lang.ref.WeakReference(a) }
            override fun onActivityPaused(a: Activity) { if (resumed?.get() === a) resumed = null }
            override fun onActivitySaveInstanceState(a: Activity, b: Bundle) {}
            override fun onActivityDestroyed(a: Activity) {}
        })
    }

    /** The widget only needed the connection for a moment. */
    fun releaseIfIdle() {
        if (visible > 0 || store.background) return
        wasOnline = false
        client.stop()
    }

    fun connectIfPaired() {
        if (pausedByPc) return
        val c = store.credentials ?: return
        if (client.state == RemoteClient.State.DENIED || client.state == RemoteClient.State.CERT_CHANGED) return
        client.start(c)
        if (store.background) RemoteService.start(this) else RemoteService.stop(this)
    }

    /** After pairing again: forget the old state and connect. */
    fun paired() {
        client.stop()
        wasOnline = false
        connectIfPaired()
    }

    /** Background connection switched off (in the app or from the notification). */
    fun setBackground(on: Boolean) {
        store.background = on
        if (on) {
            connectIfPaired()
        } else {
            RemoteService.stop(this)
            if (visible == 0) {
                wasOnline = false
                client.stop()
            }
        }
    }

    /**
     * Why the last pairing ended (removed on the PC, unknown to the PC, new certificate).
     * The pairing screen shows it once.
     */
    var unpairNotice: String? = null
    var lastPcName: String? = null

    /** The PC does not know this phone any more: forget the pairing and go to "pair". */
    fun unpairedBy(reason: String) {
        if (store.credentials == null) return
        if (reason == "cert") notifier.certChanged() else notifier.unpaired()
        unpairNotice = reason
        lastPcName = pcName()
        unpair()
        (resumedActivity as? MainActivity)?.showPairing()
    }

    fun unpair() {
        MirrorService.stop(this)
        client.stop()
        store.credentials = null
        wasOnline = false
        RemoteService.stop(this)
        WidgetHub.draw(this)
    }

    /** Sends battery, Android and app version to the PC – only when something changed. */
    fun reportDeviceInfo(batteryIntent: Intent? = null) {
        if (client.state != RemoteClient.State.ONLINE) return
        val i = batteryIntent ?: registerReceiver(null, IntentFilter(Intent.ACTION_BATTERY_CHANGED))
        val level = i?.getIntExtra(BatteryManager.EXTRA_LEVEL, -1) ?: -1
        val scale = i?.getIntExtra(BatteryManager.EXTRA_SCALE, 100) ?: 100
        val status = i?.getIntExtra(BatteryManager.EXTRA_STATUS, -1) ?: -1
        val pct = if (level >= 0 && scale > 0) level * 100 / scale else -1
        val charging = status == BatteryManager.BATTERY_STATUS_CHARGING || status == BatteryManager.BATTERY_STATUS_FULL
        val version = try { packageManager.getPackageInfo(packageName, 0).versionName ?: "" } catch (_: Exception) { "" }
        val now = Report(pct, charging, version, Photos.on)
        val last = lastReported
        // Every 5 % or when charging changes – enough for the PC, easy on the battery.
        if (last != null && last.charging == charging && kotlin.math.abs(last.battery - pct) < 5 && last.version == version && last.photos == now.photos) return
        lastReported = now
        client.request(
            "deviceInfo",
            mapOf(
                "battery" to pct.takeIf { it >= 0 },
                "charging" to charging,
                "android" to Build.VERSION.RELEASE,
                "app" to version,
                "photos" to now.photos,
            ),
        ) {}
    }

    private fun fromPcText(m: Map<String, Any?>) {
        val text = m.str("text") ?: return
        ClipSync.put(text)
        notifier.textFromPc(m.str("from") ?: pcName(), text)
    }

    private fun goodbye(reason: String?) {
        MirrorService.stop(this)
        pausedUntil = null
        wasOnline = false
        client.stop()
        RemoteService.stop(this)
        if (reason == "removed") {
            unpairedBy("removed")
        } else {
            pausedByPc = true
            notifier.disconnectedByPc()
        }
    }

    /** "Connect again" after the PC disconnected this phone. */
    fun resume() {
        pausedByPc = false
        connectIfPaired()
    }

    fun pcName(): String = client.welcome.asMap()["pc"].asMap().str("name") ?: store.credentials?.pcName ?: "PC"

    companion object {
        lateinit var instance: App
            private set
    }
}
