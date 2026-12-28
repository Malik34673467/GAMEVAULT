package com.gamevault.remote

import android.Manifest
import android.content.ContentUris
import android.content.pm.PackageManager
import android.graphics.Bitmap
import android.net.Uri
import android.os.Build
import android.provider.MediaStore
import android.util.Base64
import android.util.Size
import com.gamevault.remote.net.long
import com.gamevault.remote.net.str
import java.io.ByteArrayOutputStream
import java.util.concurrent.Executors

/**
 * The newest photos on the PC's Remote page. Off until it is switched on here (Android asks
 * for the permission, too). The PC only gets small previews; the original is sent as a normal
 * file transfer when somebody clicks it there.
 */
object Photos {
    private const val SIDE = 260
    private val app get() = App.instance
    private val worker = Executors.newSingleThreadExecutor { r -> Thread(r, "gv-photos").apply { isDaemon = true } }

    /** What Android has to be asked for. */
    fun permissions(): Array<String> = when {
        Build.VERSION.SDK_INT >= 34 -> arrayOf(Manifest.permission.READ_MEDIA_IMAGES, Manifest.permission.READ_MEDIA_VISUAL_USER_SELECTED)
        Build.VERSION.SDK_INT >= 33 -> arrayOf(Manifest.permission.READ_MEDIA_IMAGES)
        else -> arrayOf(Manifest.permission.READ_EXTERNAL_STORAGE)
    }

    /** "Only selected photos" (Android 14) is enough: then the PC sees exactly those. */
    fun allowed() = permissions().any { app.checkSelfPermission(it) == PackageManager.PERMISSION_GRANTED }

    val on: Boolean get() = app.store.photos && allowed()

    private fun refusal(): String? = when {
        !app.store.photos -> "off"
        !allowed() -> "no_permission"
        else -> null
    }

    private fun answer(req: Any?, what: () -> Map<String, Any?>) = worker.execute {
        val a = refusal()?.let { mapOf("err" to it) } ?: try { what() } catch (_: Exception) { mapOf("err" to "failed") }
        app.client.request("photosReply", a + ("req" to req)) {}
    }

    /** The PC wants to see a page of previews. */
    fun list(m: Map<String, Any?>) {
        val offset = (m.long("offset") ?: 0L).coerceIn(0, 5000).toInt()
        val limit = (m.long("limit") ?: 24L).coerceIn(1, 24).toInt()
        answer(m["req"]) {
            val out = ArrayList<Map<String, Any?>>()
            var more = false
            val cols = arrayOf(
                MediaStore.Images.Media._ID, MediaStore.Images.Media.DISPLAY_NAME, MediaStore.Images.Media.SIZE,
                MediaStore.Images.Media.DATE_ADDED, MediaStore.Images.Media.WIDTH, MediaStore.Images.Media.HEIGHT,
            )
            app.contentResolver.query(MediaStore.Images.Media.EXTERNAL_CONTENT_URI, cols, null, null, MediaStore.Images.Media.DATE_ADDED + " DESC")?.use { c ->
                var ok = c.moveToPosition(offset)
                while (ok && out.size < limit) {
                    val id = c.getLong(0)
                    val t = thumb(id)
                    if (t != null) {
                        out.add(mapOf(
                            "id" to id.toString(), "name" to c.getString(1), "size" to c.getLong(2),
                            "taken" to c.getLong(3) * 1000, "width" to c.getInt(4), "height" to c.getInt(5), "thumb" to t,
                        ))
                    }
                    ok = c.moveToNext()
                }
                more = ok
            }
            mapOf("photos" to out, "more" to more)
        }
    }

    /** One of those photos was clicked at the PC: send the original. */
    fun send(m: Map<String, Any?>) {
        val id = m.str("id")?.toLongOrNull()
        answer(m["req"]) {
            val uri = id?.let { uri(it) }
            val there = uri != null && app.contentResolver.query(uri, arrayOf(MediaStore.Images.Media._ID), null, null, null)?.use { it.moveToFirst() } == true
            if (!there) return@answer mapOf("err" to "gone")
            app.main.post { Transfers.upload(uri!!) }
            mapOf("ok" to true)
        }
    }

    private fun uri(id: Long): Uri = ContentUris.withAppendedId(MediaStore.Images.Media.EXTERNAL_CONTENT_URI, id)

    private fun thumb(id: Long): String? = try {
        val b: Bitmap? = if (Build.VERSION.SDK_INT >= 29) {
            app.contentResolver.loadThumbnail(uri(id), Size(SIDE, SIDE), null)
        } else {
            @Suppress("DEPRECATION")
            MediaStore.Images.Thumbnails.getThumbnail(app.contentResolver, id, MediaStore.Images.Thumbnails.MINI_KIND, null)
        }
        b?.let { src ->
            // Some phones return a bigger one than asked for.
            val k = SIDE.toFloat() / maxOf(src.width, src.height)
            val small = if (k < 0.9f) Bitmap.createScaledBitmap(src, maxOf(1, (src.width * k).toInt()), maxOf(1, (src.height * k).toInt()), true) else src
            val out = ByteArrayOutputStream()
            small.compress(Bitmap.CompressFormat.JPEG, 72, out)
            Base64.encodeToString(out.toByteArray(), Base64.NO_WRAP)
        }
    } catch (_: Exception) {
        null
    }
}
