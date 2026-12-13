// Runs the app's network layer (Json, WebSocket, RemoteClient) on a normal JVM
// against the real GAMEVAULT Remote server (src-tauri/examples/remote_test_server.rs).
// Usage: see android/jvm-test/run.sh

import com.gamevault.remote.net.*
import java.util.Base64
import java.util.concurrent.CountDownLatch
import java.util.concurrent.TimeUnit

fun check(cond: Boolean, msg: String) {
    if (!cond) { System.err.println("FAIL: $msg"); kotlin.system.exitProcess(1) }
    println("ok  - $msg")
}

fun main(args: Array<String>) {
    val port = args[0].toInt()
    val fp = args[1]
    val code = args[2]

    // JSON round trip
    val j = Json.obj("""{"a":[1,2.5,"x\nä"],"b":{"c":null,"d":true},"e":-3}""")
    check(j.list("a")[0] == 1L && j.list("a")[1] == 2.5 && j.list("a")[2] == "x\nä", "json parse")
    check(Json.obj(Json.write(j)) == j, "json write/parse round trip")

    // QR link
    val payload = """{"v":1,"pc":"TEST-PC","hosts":["127.0.0.1"],"port":$port,"fp":"$fp","code":"$code"}"""
    val uri = "gamevault://pair?d=" + Base64.getUrlEncoder().withoutPadding().encodeToString(payload.toByteArray())
    val info = PairingInfo.parse(uri)
    check(info != null && info.port == port && info.fp == fp && info.code == code, "pairing link parsed")
    check(PairingInfo.parse("https://evil/pair?d=x") == null, "foreign links rejected")

    // Wrong certificate → no connection at all
    val wrong = runCatching { WebSocket.connect("127.0.0.1", port, PinnedTrustManager("0".repeat(64))) }
    check(wrong.isFailure, "wrong certificate refused")

    // Wrong code → denied
    val bad = runCatching { RemoteClient.pair(info!!.copy(code = "000000000000"), "Pixel", "Pixel 8", PinnedTrustManager(fp)) }
    check((bad.exceptionOrNull() as? PairingFailed)?.reason == "wrong_code", "wrong code denied")

    // Pairing
    var waited = false
    val phoneId = "ef".repeat(32)
    val first = RemoteClient.pair(info!!, "Pixel", "Pixel 8", PinnedTrustManager(fp), phoneId) { waited = true }
    check(waited && first.deviceId.isNotEmpty() && first.token.length == 64 && first.pcName == "TEST-PC", "paired after confirmation")

    // App reinstalled → pairs again with the same phone identity: same entry, new secret.
    val creds = RemoteClient.pair(info, "Pixel", "Pixel 8", PinnedTrustManager(fp), phoneId)
    check(creds.deviceId == first.deviceId && creds.token != first.token, "same phone keeps its entry after re-pairing")
    val other = RemoteClient.pair(info, "Tablet", null, PinnedTrustManager(fp), "01".repeat(32))
    check(other.deviceId != creds.deviceId, "another phone gets its own entry")

    // Manual flow: record the fingerprint instead of pinning it
    val rec = PinnedTrustManager(null)
    WebSocket.connect("127.0.0.1", port, rec).close()
    check(rec.seen == fp, "manual flow sees the same fingerprint")

    // Discovery
    val found = Discovery.find(port, 1200, listOf("127.0.0.1"))
    check(found.any { it.fp == fp && it.port == port }, "UDP discovery finds the PC")

    // Connect, requests, events, binary
    val client = RemoteClient { it.run() }
    val online = CountDownLatch(1)
    val hw = CountDownLatch(2)
    val note = CountDownLatch(1)
    client.addListener(object : RemoteClient.Listener {
        override fun onState(state: RemoteClient.State) { if (state == RemoteClient.State.ONLINE) online.countDown() }
        override fun onEvent(event: String, data: Any?) {
            if (event == "hw" && data.asMap().dbl("cpuPct") == 12.5) hw.countDown()
            if (event == "notify" && data.asMap().str("body") == "ok") note.countDown()
        }
    })
    client.subscribe("hw", "notify")
    client.start(creds.copy(hosts = listOf("10.255.255.1", "127.0.0.1")))
    check(online.await(20, TimeUnit.SECONDS), "online (skips the unreachable address)")
    check(client.can("mirror") && !client.can("power"), "rights from welcome")

    fun call(m: String, p: Map<String, Any?> = emptyMap()): RemoteClient.Reply {
        val l = CountDownLatch(1)
        var r: RemoteClient.Reply? = null
        client.request(m, p) { r = it; l.countDown() }
        l.await(10, TimeUnit.SECONDS)
        return r!!
    }
    val st = call("status")
    check(st.ok && st.data.asMap().str("pc") == "TEST-PC", "status request")
    val echo = call("echo", mapOf("text" to "Grüße \"PC\"", "n" to 5))
    check(echo.data.asMap().str("text") == "Grüße \"PC\"" && echo.data.asMap().long("n") == 5L, "echo with unicode")
    check(call("power", mapOf("action" to "shutdown")).error == "forbidden:power", "server checks rights")
    check(hw.await(5, TimeUnit.SECONDS), "subscribed events arrive")
    call("notifyTest")
    check(note.await(5, TimeUnit.SECONDS), "notification event arrives")

    val big = ByteArray(300_000) { (it % 251).toByte() }
    repeat(20) { client.sendBinary(byteArrayOf(2) + ByteArray(8) + big) }
    Thread.sleep(1500)
    val fr = call("frames").data.asMap()
    check(fr.long("count") == 20L && fr.long("bytes") == 20L * (big.size + 9), "20 video frames (6 MB) received")
    check(client.binaryBacklog() == 0L, "send queue empty again")

    // Unknown token → DENIED, no endless retries
    val denied = CountDownLatch(1)
    val c2 = RemoteClient { it.run() }
    c2.addListener(object : RemoteClient.Listener {
        override fun onState(state: RemoteClient.State) { if (state == RemoteClient.State.DENIED) denied.countDown() }
    })
    c2.start(creds.copy(token = "cd".repeat(32)))
    check(denied.await(10, TimeUnit.SECONDS), "removed device is told it is no longer paired")

    client.stop()
    c2.stop()
    println("ALL PASSED")
    kotlin.system.exitProcess(0)
}
