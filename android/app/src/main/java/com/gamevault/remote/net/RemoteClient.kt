package com.gamevault.remote.net

import java.io.IOException
import java.net.DatagramPacket
import java.net.DatagramSocket
import java.net.InetAddress
import java.net.SocketTimeoutException
import java.util.Base64
import java.util.concurrent.ConcurrentHashMap
import java.util.concurrent.Executors
import java.util.concurrent.LinkedBlockingQueue
import java.util.concurrent.TimeUnit
import java.util.concurrent.atomic.AtomicLong

/** What the PC's QR code (`gamevault://pair?d=…`) contains. */
data class PairingInfo(val pc: String, val hosts: List<String>, val port: Int, val fp: String?, val code: String) {
    companion object {
        fun parse(uri: String): PairingInfo? {
            val u = uri.trim()
            if (!u.startsWith("gamevault://pair")) return null
            val d = u.substringAfter("d=", "").substringBefore('&')
            if (d.isEmpty()) return null
            return try {
                val json = String(Base64.getUrlDecoder().decode(d.trimEnd('=')), Charsets.UTF_8)
                val m = Json.obj(json)
                val hosts = m.list("hosts").mapNotNull { it as? String }
                val port = m.long("port")?.toInt() ?: return null
                val code = m.str("code") ?: return null
                val fp = m.str("fp")?.lowercase()
                if (hosts.isEmpty() || fp == null || fp.length != 64) return null
                PairingInfo(m.str("pc") ?: "PC", hosts, port, fp, code)
            } catch (_: Exception) {
                null
            }
        }
    }
}

/** What the phone keeps after pairing (stored encrypted on the phone). */
data class Credentials(
    val deviceId: String,
    val token: String,
    val fp: String,
    val hosts: List<String>,
    val port: Int,
    val pcName: String,
)

class PairingFailed(val reason: String) : IOException(reason)

/** The paired PC now shows a different certificate. */
class CertChanged : IOException("certificate changed")

/** Did the TLS handshake fail because the certificate is not the paired one? */
fun isPinMismatch(e: Throwable): Boolean {
    var t: Throwable? = e
    var depth = 0
    while (t != null && depth++ < 8) {
        if (t is java.security.cert.CertificateException && t.message?.contains("does not match") == true) return true
        t = t.cause
    }
    return false
}

data class FoundPc(val host: String, val port: Int, val fp: String, val pc: String)

object Discovery {
    /** Asks every GAMEVAULT PC in the network (UDP broadcast on port+1). */
    fun find(port: Int = 47820, timeoutMs: Int = 1500, extraTargets: List<String> = emptyList()): List<FoundPc> {
        val found = LinkedHashMap<String, FoundPc>()
        DatagramSocket().use { s ->
            s.broadcast = true
            s.soTimeout = 300
            val msg = "GVDISCOVER".toByteArray()
            val targets = (listOf("255.255.255.255") + extraTargets).distinct()
            for (ports in listOf(port + 1, 47821).distinct()) {
                for (t in targets) {
                    try { s.send(DatagramPacket(msg, msg.size, InetAddress.getByName(t), ports)) } catch (_: Exception) {}
                }
            }
            val end = System.currentTimeMillis() + timeoutMs
            val buf = ByteArray(2048)
            while (System.currentTimeMillis() < end) {
                val p = DatagramPacket(buf, buf.size)
                try {
                    s.receive(p)
                    val m = Json.obj(String(p.data, 0, p.length, Charsets.UTF_8))
                    val host = p.address.hostAddress ?: continue
                    val fp = m.str("fp") ?: continue
                    found[host] = FoundPc(host, m.long("port")?.toInt() ?: port, fp.lowercase(), m.str("pc") ?: host)
                } catch (_: SocketTimeoutException) {
                } catch (_: Exception) {
                }
            }
        }
        return found.values.toList()
    }
}

/**
 * The connection to the PC: connects with the stored credentials, logs in,
 * answers requests, forwards events and reconnects with backoff when the
 * connection drops. Callbacks run on [post] (the Android main thread in the app).
 */
class RemoteClient(private val post: (Runnable) -> Unit) {
    /** CERT_CHANGED: the PC answers with another certificate (set up again) – pair once more. */
    enum class State { OFFLINE, CONNECTING, ONLINE, DENIED, CERT_CHANGED }

    interface Listener {
        fun onState(state: State) {}
        fun onWelcome(welcome: Map<String, Any?>) {}
        fun onEvent(event: String, data: Any?) {}
        /** Binary frame from the PC (screen video). Called on the network thread. */
        fun onBinary(data: ByteArray) {}
    }

    class Reply(val ok: Boolean, val data: Any?, val error: String?)

    @Volatile var state = State.OFFLINE
        private set
    @Volatile var welcome: Map<String, Any?> = emptyMap()
        private set
    @Volatile var permissions: List<String> = emptyList()
        private set
    @Volatile var connectedHost: String? = null
        private set

    private val listeners = java.util.concurrent.CopyOnWriteArrayList<Listener>()
    private val pending = ConcurrentHashMap<Long, (Reply) -> Unit>()
    /** Requests from [call]: answered on the network thread, not posted to the UI thread. */
    private val syncIds = java.util.Collections.newSetFromMap(ConcurrentHashMap<Long, Boolean>())
    private val nextId = AtomicLong(1)
    private val topics = java.util.Collections.synchronizedSet(LinkedHashSet<String>())
    private val timeouts = Executors.newSingleThreadScheduledExecutor { r -> Thread(r, "gv-timeouts").apply { isDaemon = true } }
    private val outbox = LinkedBlockingQueue<Any>()
    private val queuedBinary = AtomicLong(0)

    @Volatile private var creds: Credentials? = null
    @Volatile private var running = false
    @Volatile private var ws: WebSocket? = null
    @Volatile private var supervisor: Thread? = null
    private val wake = Object()

    fun addListener(l: Listener) { listeners.add(l) }
    fun removeListener(l: Listener) { listeners.remove(l) }

    fun can(perm: String) = permissions.contains(perm)

    /** App in front: retry every few seconds instead of backing off to 30 s. */
    @Volatile var foreground = false

    fun start(c: Credentials) {
        creds = c
        if (running) { kick(); return }
        running = true
        supervisor = Thread({ supervise() }, "gv-remote").apply { isDaemon = true; start() }
    }

    fun stop() {
        running = false
        ws?.close()
        synchronized(wake) { wake.notifyAll() }
        supervisor?.interrupt()
        supervisor = null
        setState(State.OFFLINE)
    }

    /** Try again right away (network came back, app came to the front). */
    fun kick() {
        synchronized(wake) { wake.notifyAll() }
    }

    fun subscribe(vararg t: String) {
        val added = t.filter { topics.add(it) }
        if (added.isNotEmpty()) sendJson(mapOf("t" to "sub", "topics" to topics.toList()))
    }

    fun unsubscribe(vararg t: String) {
        if (t.any { topics.remove(it) }) sendJson(mapOf("t" to "sub", "topics" to topics.toList()))
    }

    /** Blocking request – only for worker threads (file transfers). */
    fun call(method: String, params: Map<String, Any?> = emptyMap(), timeoutSec: Long = 30): Reply {
        if (state != State.ONLINE) return Reply(false, null, "offline")
        val latch = java.util.concurrent.CountDownLatch(1)
        var out = Reply(false, null, "timeout")
        val id = nextId.getAndIncrement()
        pending[id] = { r -> out = r; latch.countDown() }
        syncIds.add(id)
        sendJson(mapOf("t" to "req", "id" to id, "m" to method, "p" to params))
        if (!latch.await(timeoutSec, TimeUnit.SECONDS)) pending.remove(id)
        return out
    }

    fun request(method: String, params: Map<String, Any?> = emptyMap(), timeoutSec: Long = 15, cb: (Reply) -> Unit) {
        if (state != State.ONLINE) { post(Runnable { cb(Reply(false, null, "offline")) }); return }
        val id = nextId.getAndIncrement()
        pending[id] = cb
        timeouts.schedule({ pending.remove(id)?.let { f -> post(Runnable { f(Reply(false, null, "timeout")) }) } }, timeoutSec, TimeUnit.SECONDS)
        sendJson(mapOf("t" to "req", "id" to id, "m" to method, "p" to params))
    }

    /** Bytes of video waiting to go out – the encoder drops frames when this grows. */
    fun binaryBacklog(): Long = queuedBinary.get()

    fun sendBinary(data: ByteArray): Boolean {
        if (state != State.ONLINE) return false
        queuedBinary.addAndGet(data.size.toLong())
        outbox.offer(data)
        return true
    }

    private fun sendJson(m: Map<String, Any?>) {
        if (ws != null) outbox.offer(Json.write(m))
    }

    private fun setState(s: State) {
        if (state == s) return
        state = s
        post(Runnable { listeners.forEach { it.onState(s) } })
    }

    private fun supervise() {
        var backoff = 1000L
        while (running) {
            val c = creds ?: break
            setState(State.CONNECTING)
            val socket = try { open(c) } catch (e: PairingFailed) {
                setState(State.DENIED)
                running = false
                break
            } catch (e: CertChanged) {
                setState(State.CERT_CHANGED)
                running = false
                break
            } catch (e: Exception) { log("-", "round failed: ${e.message}"); null }
            if (socket != null) {
                backoff = 1000L
                runConnection(socket)
                if (!running) break
            }
            setState(State.OFFLINE)
            synchronized(wake) { try { wake.wait(backoff) } catch (_: InterruptedException) {} }
            backoff = (backoff * 2).coerceAtMost(if (foreground) 5_000L else 30_000L)
        }
    }

    /**
     * Tries all known addresses at the same time (first one that logs in wins), then asks
     * the network where the PC is now. 127.0.0.1 comes first: with a USB cable and
     * "adb reverse" the PC is reachable there.
     */
    private fun open(c: Credentials): WebSocket {
        pinMismatches.set(0)
        val order = (listOf(USB_HOST) + listOfNotNull(connectedHost) + c.hosts + extraHosts).distinct()
        race(order.map { it to c.port }, c)?.let { return it }
        val found = try { Discovery.find(c.port) } catch (e: Exception) { log("-", "discovery: ${e.javaClass.simpleName}"); emptyList() }
        val fresh = found.filter { it.fp == c.fp && it.host !in order }.map { it.host to it.port }
        if (found.isNotEmpty()) log("-", "discovery: ${found.size} PC(s), ${fresh.size} new address(es)")
        if (fresh.isNotEmpty()) race(fresh, c)?.let { return it }
        // The PC's own address answered, but with another certificate: it was set up again.
        if (pinMismatches.get() > 0 && ++pinRounds >= 2) throw CertChanged()
        throw IOException("PC not reachable")
    }

    /** Logs in on all [targets] in parallel. Denied by the PC → [PairingFailed]. */
    private fun race(targets: List<Pair<String, Int>>, c: Credentials): WebSocket? {
        if (targets.isEmpty()) return null
        val results = LinkedBlockingQueue<Any>()
        val winner = java.util.concurrent.atomic.AtomicBoolean(false)
        for ((host, port) in targets) {
            Thread({
                val r: Any = try { tryLogin(host, port, c) ?: NONE } catch (e: PairingFailed) { e }
                if (r is WebSocket && !winner.compareAndSet(false, true)) r.close() else results.offer(r)
            }, "gv-try-$host").apply { isDaemon = true; start() }
        }
        var left = targets.size
        val end = System.currentTimeMillis() + LOGIN_WAIT_MS
        var denied: PairingFailed? = null
        while (left > 0) {
            val wait = end - System.currentTimeMillis()
            if (wait <= 0) break
            val r = results.poll(wait, TimeUnit.MILLISECONDS) ?: break
            left--
            when (r) {
                is WebSocket -> return r
                is PairingFailed -> denied = r
            }
        }
        // A late winner after the timeout closes itself (winner flag).
        if (!winner.compareAndSet(false, true)) {
            // Someone won in the meantime: take it.
            results.poll(200, TimeUnit.MILLISECONDS)?.let { if (it is WebSocket) return it }
        }
        denied?.let { throw it }
        return null
    }

    /** Addresses the PC told us in its last welcome (e.g. Tailscale for mobile data). */
    @Volatile var extraHosts: List<String> = emptyList()
    private val pinMismatches = java.util.concurrent.atomic.AtomicInteger(0)
    @Volatile private var pinRounds = 0

    /** Last connection attempts, newest last (shown under "Verbindung prüfen"). */
    private val diagLog = java.util.ArrayDeque<String>()
    fun diagnostics(): List<String> = synchronized(diagLog) { diagLog.toList() }
    /** Short reason of the last failed round, e.g. "timeout" or "refused". */
    @Volatile var lastProblem: String? = null
        private set

    /** A request that failed (shown under "Verbindung prüfen"). */
    fun noteFailure(method: String, error: String?) = log("req", "$method: ${error ?: "?"}")

    private fun log(host: String, what: String) {
        val time = java.text.SimpleDateFormat("HH:mm:ss", java.util.Locale.ROOT).format(java.util.Date())
        synchronized(diagLog) {
            diagLog.addLast("$time  $host  $what")
            while (diagLog.size > 80) diagLog.removeFirst()
        }
    }

    private fun tryLogin(host: String, port: Int, c: Credentials): WebSocket? {
        val socket = try { WebSocket.connect(host, port, PinnedTrustManager(c.fp), if (host == USB_HOST) 1500 else 4000) } catch (e: Exception) {
            val why = describe(e)
            // Nothing listening on the phone itself is normal without a cable.
            if (host != USB_HOST || why != "refused") log(host, why)
            if (host != USB_HOST) lastProblem = why
            if (isPinMismatch(e)) pinMismatches.incrementAndGet()
            return null
        }
        try {
            socket.sendText(Json.write(mapOf("t" to "hello", "device" to c.deviceId, "token" to c.token)))
            val reply = (socket.receive() as? WebSocket.Msg.Text)?.text ?: throw IOException("bad reply")
            val m = Json.obj(reply)
            when (m.str("t")) {
                "welcome" -> {
                    val w = m.map("d")
                    welcome = w
                    permissions = w.list("perms").mapNotNull { it as? String }
                    extraHosts = w.list("hosts").mapNotNull { it as? String }
                    connectedHost = host
                    pinRounds = 0
                    lastProblem = null
                    log(host, "ok" + if (host == USB_HOST) " (USB)" else "")
                    return socket
                }
                "denied" -> {
                    socket.close()
                    val reason = m.str("reason") ?: "denied"
                    log(host, "denied: $reason")
                    throw PairingFailed(reason)
                }
                else -> { socket.close(); log(host, "unexpected reply"); return null }
            }
        } catch (e: PairingFailed) {
            throw e
        } catch (e: Exception) {
            log(host, "login: ${describe(e)}")
            socket.close()
            return null
        }
    }

    private fun runConnection(socket: WebSocket) {
        ws = socket
        outbox.clear()
        queuedBinary.set(0)
        val writer = Thread({ writeLoop(socket) }, "gv-writer").apply { isDaemon = true; start() }
        setState(State.ONLINE)
        val w = welcome
        post(Runnable { listeners.forEach { it.onWelcome(w) } })
        if (topics.isNotEmpty()) sendJson(mapOf("t" to "sub", "topics" to topics.toList()))
        try {
            while (running) {
                when (val msg = socket.receive()) {
                    is WebSocket.Msg.Text -> handle(msg.text)
                    is WebSocket.Msg.Binary -> listeners.forEach { it.onBinary(msg.data) }
                }
            }
        } catch (_: Exception) {
        } finally {
            socket.close()
            ws = null
            outbox.offer(STOP)
            writer.interrupt()
            val failedSync = syncIds.toList().mapNotNull { id -> syncIds.remove(id); pending.remove(id) }
            failedSync.forEach { it(Reply(false, null, "offline")) }
            val failed = pending.keys.toList().mapNotNull { pending.remove(it) }
            post(Runnable { failed.forEach { it(Reply(false, null, "offline")) } })
        }
    }

    private fun writeLoop(socket: WebSocket) {
        try {
            while (!socket.closed) {
                val item = outbox.poll(20, TimeUnit.SECONDS)
                when (item) {
                    null -> socket.sendText("{\"t\":\"ping\"}")
                    STOP -> return
                    is String -> socket.sendText(item)
                    is ByteArray -> {
                        queuedBinary.addAndGet(-item.size.toLong())
                        socket.sendBinary(item)
                    }
                }
            }
        } catch (_: Exception) {
            socket.close()
        }
    }

    private fun handle(text: String) {
        val m = try { Json.obj(text) } catch (_: Exception) { return }
        when (m.str("t")) {
            "res" -> {
                val id = m.long("id") ?: return
                val r = Reply(m.bool("ok"), m["d"], m.str("err"))
                // Only blocking calls (file transfers) are answered here; everything else
                // belongs to the UI thread. (Set.remove returns a Boolean – never null.)
                if (syncIds.remove(id)) { pending.remove(id)?.invoke(r); return }
                val cb = pending.remove(id) ?: return
                post(Runnable { cb(r) })
            }
            "evt" -> {
                val e = m.str("e") ?: return
                val d = m["d"]
                if (e == "perms") permissions = d.asList().mapNotNull { it as? String }
                post(Runnable { listeners.forEach { it.onEvent(e, d) } })
            }
        }
    }

    companion object {
        private val STOP = Any()
        private val NONE = Any()
        /** PC through the USB cable (`adb reverse tcp:PORT tcp:PORT`). */
        const val USB_HOST = "127.0.0.1"
        private const val LOGIN_WAIT_MS = 7_000L

        /** Short, readable cause of a failed connection. */
        fun describe(e: Throwable): String {
            if (isPinMismatch(e)) return "certificate changed"
            var t: Throwable? = e
            while (t != null) {
                when (t) {
                    is java.net.SocketTimeoutException -> return "timeout"
                    is java.net.ConnectException -> return if (t.message?.contains("ECONNREFUSED") == true || t.message?.contains("refused", true) == true) "refused" else "unreachable"
                    is java.net.NoRouteToHostException -> return "no route"
                    is java.net.UnknownHostException -> return "unknown host"
                    is javax.net.ssl.SSLException -> return "tls: ${t.message?.take(60)}"
                }
                t = t.cause
            }
            return e.javaClass.simpleName + (e.message?.let { ": " + it.take(60) } ?: "")
        }

        /**
         * Pairs with a PC. Blocks until the user at the PC allowed or denied it
         * (up to ~100 s). [trust] pins the QR fingerprint, or records it (manual flow).
         */
        fun pair(info: PairingInfo, name: String, model: String?, trust: PinnedTrustManager, hw: String? = null, onWaiting: () -> Unit = {}): Credentials {
            var last: Exception? = null
            for (host in info.hosts) {
                val socket = try { WebSocket.connect(host, info.port, trust, 5000) } catch (e: Exception) { last = e; continue }
                try {
                    // `hw`: fixed identity of this phone, so the PC reuses its old entry after a reinstall.
                    socket.sendText(Json.write(mapOf("t" to "pair", "code" to info.code.replace(" ", "").lowercase(), "name" to name, "model" to model, "hw" to hw)))
                    while (true) {
                        val m = Json.obj((socket.receive() as? WebSocket.Msg.Text)?.text ?: continue)
                        when (m.str("t")) {
                            "pairPending" -> onWaiting()
                            "paired" -> {
                                val fp = trust.seen ?: info.fp ?: throw IOException("no certificate")
                                val d = m.map("d")
                                return Credentials(
                                    deviceId = m.str("device") ?: throw IOException("no device id"),
                                    token = m.str("token") ?: throw IOException("no token"),
                                    fp = fp,
                                    hosts = listOf(host) + info.hosts.filter { it != host },
                                    port = info.port,
                                    pcName = d.map("pc").str("name") ?: info.pc,
                                )
                            }
                            "denied" -> throw PairingFailed(m.str("reason") ?: "denied")
                        }
                    }
                } finally {
                    socket.close()
                }
            }
            throw last ?: IOException("PC not reachable")
        }
    }
}
