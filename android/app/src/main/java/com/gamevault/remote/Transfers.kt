package com.gamevault.remote

import android.app.PendingIntent
import android.content.ContentValues
import android.content.Context
import android.content.Intent
import android.net.Uri
import android.os.Build
import android.os.Environment
import android.provider.MediaStore
import android.provider.OpenableColumns
import android.webkit.MimeTypeMap
import com.gamevault.remote.net.FileSync
import com.gamevault.remote.net.Json
import com.gamevault.remote.net.RemoteClient
import com.gamevault.remote.net.asList
import com.gamevault.remote.net.asMap
import com.gamevault.remote.net.long
import com.gamevault.remote.net.str
import java.io.File
import java.util.UUID
import java.util.concurrent.Executors

/**
 * File transfers with the PC: one at a time, resumable, kept across app restarts.
 * Uploads read from a content Uri (with a persisted read permission); downloads go into
 * a part file inside the app and, when complete and checked, into Downloads/GAMEVAULT.
 */
object Transfers {
    class Item(
        val key: String,
        var id: String?,
        /** up = phone → PC, down = PC → phone */
        val dir: String,
        var name: String,
        var size: Long,
        var done: Long = 0,
        /** offered · hashing · waiting · running · paused · done · failed */
        var state: String,
        val uri: String? = null,
        var sha: String? = null,
        /** Shared-folder path for downloads the phone picked. */
        val path: String? = null,
        var error: String? = null,
        var result: String? = null,
    )

    private val app get() = App.instance
    private val items = ArrayList<Item>()
    private val listeners = java.util.concurrent.CopyOnWriteArrayList<() -> Unit>()
    private val worker = Executors.newSingleThreadExecutor { r -> Thread(r, "gv-transfer").apply { isDaemon = true } }
    @Volatile private var running: Item? = null
    @Volatile private var sync: FileSync? = null
    private var loaded = false

    fun addListener(l: () -> Unit) { listeners.add(l) }
    fun removeListener(l: () -> Unit) { listeners.remove(l) }
    private fun changed() = app.main.post { listeners.forEach { it() } }

    fun all(): List<Item> { load(); return synchronized(items) { items.toList() } }

    // ----- persistence -----

    private fun load() {
        if (loaded) return
        loaded = true
        val raw = app.getSharedPreferences("gamevault", Context.MODE_PRIVATE).getString("transfers", null) ?: return
        try {
            for (x in Json.parse(raw).asList()) {
                val m = x.asMap()
                val st = m.str("state") ?: continue
                items.add(Item(
                    key = m.str("key") ?: continue, id = m.str("id"), dir = m.str("dir") ?: continue,
                    name = m.str("name") ?: "", size = m.long("size") ?: 0, done = m.long("done") ?: 0,
                    // Interrupted by the app closing → paused, continues when online.
                    state = if (st == "running" || st == "hashing") "paused" else st,
                    uri = m.str("uri"), sha = m.str("sha"), path = m.str("path"), error = m.str("error"), result = m.str("result"),
                ))
            }
        } catch (_: Exception) {}
    }

    private fun save() {
        val list = synchronized(items) {
            items.takeLast(50).map {
                mapOf("key" to it.key, "id" to it.id, "dir" to it.dir, "name" to it.name, "size" to it.size, "done" to it.done,
                    "state" to it.state, "uri" to it.uri, "sha" to it.sha, "path" to it.path, "error" to it.error, "result" to it.result)
            }
        }
        app.getSharedPreferences("gamevault", Context.MODE_PRIVATE).edit().putString("transfers", Json.write(list)).apply()
        changed()
    }

    private fun part(it: Item) = File(File(app.filesDir, "transfers").apply { mkdirs() }, "${it.key}.part")

    // ----- actions -----

    /** Sends a file (picked with the system file picker) to the PC. */
    fun upload(uri: Uri) {
        load()
        val cr = app.contentResolver
        try { cr.takePersistableUriPermission(uri, Intent.FLAG_GRANT_READ_URI_PERMISSION) } catch (_: Exception) {}
        var name = "Datei"
        var size = -1L
        cr.query(uri, arrayOf(OpenableColumns.DISPLAY_NAME, OpenableColumns.SIZE), null, null, null)?.use { c ->
            if (c.moveToFirst()) {
                name = c.getString(0) ?: name
                if (!c.isNull(1)) size = c.getLong(1)
            }
        }
        val it = Item(UUID.randomUUID().toString(), null, "up", name, size.coerceAtLeast(0), state = "hashing", uri = uri.toString())
        synchronized(items) { items.add(it) }
        save()
        worker.execute {
            try {
                // Size and checksum first: the PC checks the file against them at the end.
                var n = 0L
                val md = java.security.MessageDigest.getInstance("SHA-256")
                cr.openInputStream(uri)!!.use { input ->
                    val buf = ByteArray(1 shl 16)
                    while (true) {
                        val r = input.read(buf)
                        if (r < 0) break
                        md.update(buf, 0, r)
                        n += r
                    }
                }
                it.size = n
                it.sha = md.digest().joinToString("") { b -> "%02x".format(b) }
                it.state = "waiting"
            } catch (e: Exception) {
                it.state = "failed"
                it.error = "unreadable"
            }
            save()
            pump()
        }
    }

    /** Downloads a file from the PC's shared folder. */
    fun download(path: String, name: String, size: Long) {
        load()
        synchronized(items) {
            if (items.any { it.dir == "down" && it.path == path && it.state != "done" && it.state != "failed" }) return
            items.add(Item(UUID.randomUUID().toString(), null, "down", name, size, state = "waiting", path = path))
        }
        save()
        pump()
    }

    /** The PC offers a file (the user sent it from the PC). */
    fun offered(m: Map<String, Any?>) {
        load()
        val id = m.str("id") ?: return
        val name = m.str("name") ?: return
        val it = synchronized(items) {
            items.firstOrNull { x -> x.id == id } ?: Item(UUID.randomUUID().toString(), id, "down", name, m.long("size") ?: 0, state = "offered").also { x -> items.add(x) }
        }
        save()
        val open = PendingIntent.getActivity(
            app, 20, Intent(app, MainActivity::class.java).putExtra("open", "files").addFlags(Intent.FLAG_ACTIVITY_NEW_TASK or Intent.FLAG_ACTIVITY_SINGLE_TOP),
            PendingIntent.FLAG_IMMUTABLE or PendingIntent.FLAG_UPDATE_CURRENT,
        )
        app.notifier.file(S.t("${app.pcName()} sendet eine Datei", "${app.pcName()} sends a file"), "${it.name} · ${com.gamevault.remote.ui.formatBytes(it.size)} – " + S.t("tippen zum Annehmen", "tap to accept"), 3000 + (id.hashCode() and 0xff), open)
    }

    fun accept(key: String) = set(key) { if (it.state == "offered") it.state = "waiting" }

    fun pause(key: String) {
        set(key) { if (it.state == "waiting" || it.state == "running") it.state = "paused" }
        if (running?.key == key) sync?.stop = true
    }

    fun resume(key: String) = set(key) { if (it.state == "paused" || it.state == "failed") { it.state = "waiting"; it.error = null } }

    fun remove(key: String) {
        val it = synchronized(items) { items.firstOrNull { x -> x.key == key } } ?: return
        if (running?.key == key) sync?.stop = true
        if (it.state != "done") {
            it.id?.let { id -> app.client.request("transferCancel", mapOf("id" to id)) {} }
            part(it).delete()
        }
        synchronized(items) { items.remove(it) }
        save()
    }

    /** Called when the connection is back. */
    fun resumeAll() {
        load()
        synchronized(items) { items.filter { it.state == "paused" && it.error == "offline" }.forEach { it.state = "waiting"; it.error = null } }
        save()
        pump()
    }

    private fun set(key: String, f: (Item) -> Unit) {
        synchronized(items) { items.firstOrNull { it.key == key }?.let(f) }
        save()
        pump()
    }

    // ----- worker -----

    private fun pump() {
        worker.execute {
            if (running != null) return@execute
            val next = synchronized(items) { items.firstOrNull { it.state == "waiting" } } ?: return@execute
            if (app.client.state != RemoteClient.State.ONLINE) {
                next.state = "paused"; next.error = "offline"; save(); return@execute
            }
            run(next)
            pump()
        }
    }

    private fun run(it: Item) {
        running = it
        it.state = "running"
        it.error = null
        save()
        val s = FileSync { m, p -> app.client.call(m, p) }
        sync = s
        var lastSave = 0L
        val progress: (Long) -> Unit = { d ->
            it.done = d
            val now = System.currentTimeMillis()
            if (now - lastSave > 400) { lastSave = now; changed() }
        }
        try {
            if (it.dir == "up") {
                val uri = Uri.parse(it.uri)
                val res = s.upload(it.name, it.size, it.sha ?: "", { off ->
                    app.contentResolver.openInputStream(uri)!!.also { input -> FileSync.skipFully(input, off) }
                }, progress)
                it.result = res.str("path")?.let { p -> p.substringAfterLast('\\').substringAfterLast('/') }
                it.state = "done"
                it.done = it.size
            } else {
                if (it.id == null) {
                    val r = app.client.call("fileOpen", mapOf("path" to it.path))
                    if (!r.ok) throw FileSync.Failed(r.error ?: "error")
                    val t = r.data.asMap()
                    it.id = t.str("id")
                    it.size = t.long("size") ?: it.size
                    it.name = t.str("name") ?: it.name
                    save()
                }
                val p = part(it)
                s.download(it.id!!, it.size, p, progress)
                it.result = publish(p, it.name)
                p.delete()
                it.state = "done"
                it.done = it.size
                notifyDone(it)
            }
        } catch (e: Exception) {
            val reason = (e as? FileSync.Failed)?.reason ?: "error"
            when {
                reason == "stopped" -> { if (it.state == "running") it.state = "paused" }
                reason == "offline" || reason == "timeout" -> { it.state = "paused"; it.error = "offline" }
                else -> { it.state = "failed"; it.error = reason }
            }
        } finally {
            running = null
            sync = null
            save()
        }
    }

    /** Moves a finished download to Downloads/GAMEVAULT. Returns a Uri or path to open it. */
    private fun publish(part: File, name: String): String {
        val ext = name.substringAfterLast('.', "").lowercase()
        val mime = MimeTypeMap.getSingleton().getMimeTypeFromExtension(ext) ?: "application/octet-stream"
        if (Build.VERSION.SDK_INT >= 29) {
            val cr = app.contentResolver
            val values = ContentValues().apply {
                put(MediaStore.Downloads.DISPLAY_NAME, name)
                put(MediaStore.Downloads.MIME_TYPE, mime)
                put(MediaStore.Downloads.RELATIVE_PATH, Environment.DIRECTORY_DOWNLOADS + "/GAMEVAULT")
            }
            val uri = cr.insert(MediaStore.Downloads.EXTERNAL_CONTENT_URI, values) ?: throw FileSync.Failed("storage")
            cr.openOutputStream(uri)!!.use { out -> part.inputStream().use { it.copyTo(out) } }
            return uri.toString()
        }
        // Android 8/9: app folder on the shared storage (no extra permission needed).
        val dir = File(app.getExternalFilesDir(Environment.DIRECTORY_DOWNLOADS), "GAMEVAULT").apply { mkdirs() }
        var target = File(dir, name)
        var i = 2
        while (target.exists()) target = File(dir, name.substringBeforeLast('.') + " ($i)" + (if (ext.isNotEmpty()) ".$ext" else "")).also { i++ }
        part.copyTo(target)
        return target.absolutePath
    }

    /** Intent to open a finished download (Android 10+). */
    fun openIntent(it: Item): Intent? {
        val r = it.result ?: return null
        if (!r.startsWith("content://")) return null
        val ext = it.name.substringAfterLast('.', "").lowercase()
        val mime = MimeTypeMap.getSingleton().getMimeTypeFromExtension(ext) ?: "*/*"
        return Intent(Intent.ACTION_VIEW).setDataAndType(Uri.parse(r), mime).addFlags(Intent.FLAG_GRANT_READ_URI_PERMISSION or Intent.FLAG_ACTIVITY_NEW_TASK)
    }

    private fun notifyDone(it: Item) {
        val open = openIntent(it)?.let { i -> PendingIntent.getActivity(app, 21, i, PendingIntent.FLAG_IMMUTABLE or PendingIntent.FLAG_UPDATE_CURRENT) }
        app.notifier.file(S.t("Datei gespeichert", "File saved"), "${it.name} → " + S.t("Downloads/GAMEVAULT", "Downloads/GAMEVAULT"), 3500 + (it.key.hashCode() and 0xff), open)
    }
}
