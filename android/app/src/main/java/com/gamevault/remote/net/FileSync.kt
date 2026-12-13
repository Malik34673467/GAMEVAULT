package com.gamevault.remote.net

import java.io.File
import java.io.IOException
import java.io.InputStream
import java.io.RandomAccessFile
import java.security.MessageDigest
import java.util.Base64

/**
 * Resumable file transfers with the PC (no Android classes, so it is tested on a JVM).
 *
 * Upload: the PC is told name, size and SHA-256 first. Chunks always start where the PC
 * is; after a break `upload` is simply called again and continues at the PC's offset.
 * Download: data is appended to a local part file; after a break `download` continues at
 * its length. At the end the SHA-256 is compared with the PC's.
 */
class FileSync(private val call: (String, Map<String, Any?>) -> RemoteClient.Reply) {
    class Failed(val reason: String) : IOException(reason)

    /** Stops a running transfer (pause or cancel – the part stays for resuming). */
    @Volatile var stop = false

    private fun ok(method: String, params: Map<String, Any?>): Map<String, Any?> {
        val r = call(method, params)
        if (!r.ok) throw Failed(r.error ?: "error")
        return r.data.asMap()
    }

    /**
     * Sends a file. `open(offset)` must return a stream positioned at `offset`.
     * Returns the PC's transfer (with the final file name).
     */
    fun upload(
        name: String,
        size: Long,
        sha256: String,
        open: (Long) -> InputStream,
        progress: (Long) -> Unit = {},
        chunk: Int = 512 * 1024,
    ): Map<String, Any?> {
        stop = false
        val t = ok("uploadBegin", mapOf("name" to name, "size" to size, "sha256" to sha256))
        val id = t.str("id") ?: throw Failed("no_id")
        var done = t.long("done") ?: 0L
        progress(done)
        var input = open(done)
        try {
            val buf = ByteArray(chunk)
            while (done < size) {
                if (stop) throw Failed("stopped")
                val n = readFully(input, buf, minOf(chunk.toLong(), size - done).toInt())
                if (n <= 0) throw Failed("source_short")
                val data = if (n == buf.size) buf else buf.copyOf(n)
                val reply = ok("uploadChunk", mapOf("id" to id, "offset" to done, "data" to Base64.getEncoder().encodeToString(data)))
                val pcDone = reply.long("done") ?: throw Failed("bad_reply")
                if (pcDone == done + n) {
                    done = pcDone
                } else {
                    // The PC is somewhere else (e.g. after a break) – continue from there.
                    input.close()
                    done = pcDone
                    input = open(done)
                }
                progress(done)
            }
        } finally {
            input.close()
        }
        return ok("uploadFinish", mapOf("id" to id))
    }

    /** Downloads transfer `id` into `part`, continuing at its length. Checks the SHA-256. */
    fun download(id: String, size: Long, part: File, progress: (Long) -> Unit = {}, chunk: Int = 512 * 1024) {
        stop = false
        RandomAccessFile(part, "rw").use { f ->
            var done = f.length().coerceAtMost(size)
            f.setLength(done)
            f.seek(done)
            progress(done)
            while (done < size) {
                if (stop) throw Failed("stopped")
                val r = ok("fileRead", mapOf("id" to id, "offset" to done, "len" to chunk))
                val data = Base64.getDecoder().decode(r.str("data") ?: "")
                if (data.isEmpty()) throw Failed("empty_chunk")
                f.write(data)
                done += data.size
                progress(done)
            }
        }
        val want = ok("fileHash", mapOf("id" to id)).str("sha256")
        val have = sha256(part)
        if (!have.equals(want, ignoreCase = true)) {
            // Broken download: start again next time instead of keeping a bad file.
            part.delete()
            throw Failed("checksum")
        }
    }

    companion object {
        fun sha256(input: InputStream): String {
            val md = MessageDigest.getInstance("SHA-256")
            val buf = ByteArray(1 shl 16)
            input.use {
                while (true) {
                    val n = it.read(buf)
                    if (n < 0) break
                    md.update(buf, 0, n)
                }
            }
            return md.digest().joinToString("") { "%02x".format(it) }
        }

        fun sha256(f: File): String = sha256(f.inputStream())

        private fun readFully(input: InputStream, buf: ByteArray, len: Int): Int {
            var n = 0
            while (n < len) {
                val r = input.read(buf, n, len - n)
                if (r < 0) break
                n += r
            }
            return n
        }

        /** Skips exactly `n` bytes (InputStream.skip may skip less). */
        fun skipFully(input: InputStream, n: Long) {
            var left = n
            val buf = ByteArray(1 shl 16)
            while (left > 0) {
                val s = input.skip(left)
                if (s > 0) { left -= s; continue }
                val r = input.read(buf, 0, minOf(buf.size.toLong(), left).toInt())
                if (r < 0) throw IOException("source ended early")
                left -= r
            }
        }
    }
}
