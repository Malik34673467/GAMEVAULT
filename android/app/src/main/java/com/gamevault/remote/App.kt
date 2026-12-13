package com.gamevault.remote

import android.app.Activity
import android.app.Application
import android.net.ConnectivityManager
import android.net.Network
import android.os.Bundle
import android.os.Handler
import android.os.Looper
import com.gamevault.remote.net.RemoteClient
import com.gamevault.remote.net.asMap
import com.gamevault.remote.net.str

/** Holds the one connection to the PC for the whole app (screens and services). */
class App : Application() {
    lateinit var store: Store
        private set
    lateinit var client: RemoteClient
        private set
    lateinit var notifier: Notifier
        private set

    val main = Handler(Looper.getMainLooper())
    private var visible = 0
    private var wasOnline = false
    private val lostCheck = Runnable {
        if (wasOnline && client.state != RemoteClient.State.ONLINE && store.credentials != null) notifier.connectionLost()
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
        store = Store(this)
        notifier = Notifier(this)
        client = RemoteClient { r -> main.post(r) }
        client.addListener(object : RemoteClient.Listener {
            override fun onState(state: RemoteClient.State) {
                RemoteService.update(this@App)
                when (state) {
                    RemoteClient.State.ONLINE -> {
                        main.removeCallbacks(lostCheck)
                        if (wasOnline) notifier.connectionBack()
                        wasOnline = true
                        client.connectedHost?.let { store.rememberHost(it) }
                    }
                    // Short drops (Wi-Fi roaming) are not worth a message.
                    RemoteClient.State.OFFLINE, RemoteClient.State.CONNECTING ->
                        if (wasOnline) { main.removeCallbacks(lostCheck); main.postDelayed(lostCheck, 15_000) }
                    RemoteClient.State.DENIED -> notifier.unpaired()
                }
            }

            override fun onEvent(event: String, data: Any?) {
                when (event) {
                    "notify" -> notifier.fromPc(data.asMap())
                    "mirrorStop" -> MirrorService.stop(this@App)
                    "keyframe" -> MirrorService.requestKeyframe()
                    "perms" -> if (!client.can("mirror")) MirrorService.stop(this@App)
                }
            }
        })
        client.subscribe("notify", "status")

        (getSystemService(CONNECTIVITY_SERVICE) as ConnectivityManager).registerDefaultNetworkCallback(
            object : ConnectivityManager.NetworkCallback() {
                override fun onAvailable(network: Network) { main.post { client.kick() } }
            },
        )

        registerActivityLifecycleCallbacks(object : ActivityLifecycleCallbacks {
            override fun onActivityStarted(a: Activity) {
                visible++
                main.removeCallbacks(idleStop)
                connectIfPaired()
            }
            override fun onActivityStopped(a: Activity) {
                visible--
                if (visible == 0 && !store.background) main.postDelayed(idleStop, 30_000)
            }
            override fun onActivityCreated(a: Activity, b: Bundle?) {}
            override fun onActivityResumed(a: Activity) {}
            override fun onActivityPaused(a: Activity) {}
            override fun onActivitySaveInstanceState(a: Activity, b: Bundle) {}
            override fun onActivityDestroyed(a: Activity) {}
        })
    }

    fun connectIfPaired() {
        val c = store.credentials ?: return
        if (client.state == RemoteClient.State.DENIED) return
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

    fun unpair() {
        MirrorService.stop(this)
        client.stop()
        store.credentials = null
        wasOnline = false
        RemoteService.stop(this)
    }

    fun pcName(): String = client.welcome.asMap()["pc"].asMap().str("name") ?: store.credentials?.pcName ?: "PC"

    companion object {
        lateinit var instance: App
            private set
    }
}
