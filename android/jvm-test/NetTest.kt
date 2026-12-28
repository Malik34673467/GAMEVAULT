// Runs the app's network layer (Json, WebSocket, RemoteClient) on a normal JVM
// against the real GAMEVAULT Remote server (src-tauri/examples/remote_test_server.rs).
// Usage: see android/jvm-test/run.sh

import com.gamevault.remote.net.*
import java.util.Base64
import java.util.concurrent.CountDownLatch
import java.util.concurrent.TimeUnit
import com.gamevault.remote.net.FileSync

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

    // Release notes → short list on the update screen
    val md = "## 1.0.0\r\n\r\n- **Vault door:** opens at the start.\r\n- More security. All checked.\r\n* `x` [Link](https://a.b)\r\n\r\n## 0.9.8\r\n- old"
    check(Notes.points(md) == listOf("Vault door", "More security", "x Link"), "release notes shortened")
    check(Notes.points(md, 1).size == 1 && Notes.points(null).isEmpty() && Notes.points("text only").isEmpty(), "release notes: limits")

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
    val link = call("links").data.asList().firstOrNull().asMap()
    check(link.str("route") == "usb" && ((link["delayMs"] as? Number)?.toDouble() ?: 0.0) > 0, "the PC can measure the delay")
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
    check(client.extraHosts.contains("100.100.1.2"), "welcome tells the PC's addresses (Tailscale)")

    // ----- file transfers (resumable, checked) -----
    val sync = FileSync { m, p -> client.call(m, p) }
    val upData = ByteArray(1_234_567) { ((it * 7) % 256).toByte() }
    val upSha = FileSync.sha256(upData.inputStream())
    // First attempt stops after 2 chunks (like a lost connection) …
    var chunks = 0
    val stopped = runCatching {
        sync.upload("Screenshot 1.png", upData.size.toLong(), upSha, { off -> upData.inputStream().also { FileSync.skipFully(it, off) } }, { if (++chunks == 3) sync.stop = true }, chunk = 200_000)
    }
    check(stopped.isFailure, "upload can be interrupted")
    // … the second continues where the PC is.
    var firstReported = -1L
    val upRes = sync.upload("Screenshot 1.png", upData.size.toLong(), upSha, { off -> upData.inputStream().also { FileSync.skipFully(it, off) } }, { if (firstReported < 0) firstReported = it }, chunk = 200_000)
    check(firstReported >= 400_000L, "upload resumes at the PC's offset ($firstReported)")
    check(upRes.str("state") == "complete", "upload complete")
    val got = call("receivedFile", mapOf("name" to "Screenshot 1.png")).data.asMap()
    check(got.str("sha256") == upSha && got.long("len") == upData.size.toLong(), "PC has exactly the same file")

    val list = call("filesList", mapOf("path" to "")).data.asList()
    check(list.any { it.asMap().str("name") == "Saves" && it.asMap().bool("isDir") }, "shared folder listed")
    val inner = call("filesList", mapOf("path" to "Saves")).data.asList()
    val world = inner.first().asMap()
    check(call("filesList", mapOf("path" to "../")).ok.not(), "no way out of the shared folder")
    val open = call("fileOpen", mapOf("path" to world.str("path"))).data.asMap()
    val part = java.io.File.createTempFile("gvtest", ".part")
    part.delete()
    var dlChunks = 0
    check(runCatching { sync.download(open.str("id")!!, open.long("size")!!, part, { if (++dlChunks == 2) sync.stop = true }, chunk = 400_000) }.isFailure, "download can be interrupted")
    val partial = part.length()
    sync.download(open.str("id")!!, open.long("size")!!, part, chunk = 400_000)
    val expected = ByteArray(1_500_000) { (it % 253).toByte() }
    check(partial in 1..1_499_999 && part.readBytes().contentEquals(expected), "download resumes and matches the PC's file")
    part.delete()

    // ----- PC screen on the phone: pictures arrive, acknowledgements limit what is on the way -----
    val pics = java.util.concurrent.atomic.AtomicInteger()
    var badHeader = false
    val stream = ScreenStream(client) { _, w, h, data, off, len ->
        if (w != 1280 || h != 720 || data[off] != 0xFF.toByte() || len != 6) badHeader = true
        Thread.sleep(20) // slow phone
        pics.incrementAndGet()
    }
    stream.attach()
    check(call("screenStart").ok, "screen view starts")
    val deadline = System.currentTimeMillis() + 8000
    while (pics.get() < 40 && System.currentTimeMillis() < deadline) Thread.sleep(50)
    val ss = call("screenStats").data.asMap()
    check(pics.get() == 40 && !badHeader, "40 PC pictures received and parsed (${pics.get()})")
    check((ss.long("maxUnacked") ?: 99) <= 3, "PC never had more than 3 pictures on the way (${ss.long("maxUnacked")})")
    call("screenStop")
    stream.detach()

    // Unknown token → DENIED, no endless retries
    val denied = CountDownLatch(1)
    val c2 = RemoteClient { it.run() }
    c2.addListener(object : RemoteClient.Listener {
        override fun onState(state: RemoteClient.State) { if (state == RemoteClient.State.DENIED) denied.countDown() }
    })
    c2.start(creds.copy(token = "cd".repeat(32)))
    check(denied.await(10, TimeUnit.SECONDS), "removed device is told it is no longer paired")

    // PC set up again (other certificate) → CERT_CHANGED instead of endless retries.
    val certChanged = CountDownLatch(1)
    val c3 = RemoteClient { it.run() }
    c3.addListener(object : RemoteClient.Listener {
        override fun onState(state: RemoteClient.State) { if (state == RemoteClient.State.CERT_CHANGED) certChanged.countDown() }
    })
    c3.start(creds.copy(fp = "00".repeat(32), hosts = listOf("127.0.0.1")))
    check(certChanged.await(25, TimeUnit.SECONDS), "changed PC certificate is reported (not retried forever)")

    // Answers must reach the UI thread (the app builds views in them), blocking calls not.
    val ui = java.util.concurrent.Executors.newSingleThreadExecutor { r -> Thread(r, "ui") }
    val c4 = RemoteClient { r -> ui.execute(r) }
    val c4online = CountDownLatch(1)
    c4.addListener(object : RemoteClient.Listener {
        override fun onState(state: RemoteClient.State) { if (state == RemoteClient.State.ONLINE) c4online.countDown() }
    })
    c4.start(creds.copy(hosts = listOf("127.0.0.1")))
    check(c4online.await(10, TimeUnit.SECONDS), "second client online")
    val onThread = java.util.concurrent.LinkedBlockingQueue<String>()
    c4.request("status") { onThread.offer(Thread.currentThread().name) }
    check(onThread.poll(10, TimeUnit.SECONDS) == "ui", "answers are delivered on the UI thread")
    val syncReply = c4.call("status")
    check(syncReply.ok, "blocking call still answered")
    c4.stop()
    ui.shutdown()

    client.stop()
    c2.stop()
    c3.stop()
    println("ALL PASSED")
    kotlin.system.exitProcess(0)
}
