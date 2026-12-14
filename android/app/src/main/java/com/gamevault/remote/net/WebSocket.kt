package com.gamevault.remote.net

import java.io.BufferedInputStream
import java.io.EOFException
import java.io.IOException
import java.io.InputStream
import java.io.OutputStream
import java.net.InetSocketAddress
import java.net.Socket
import java.security.MessageDigest
import java.security.SecureRandom
import java.security.cert.CertificateException
import java.security.cert.X509Certificate
import java.util.Base64
import javax.net.ssl.SSLContext
import javax.net.ssl.SSLSocket
import javax.net.ssl.X509TrustManager

/** Trusts exactly the certificate whose SHA-256 matches the one from the QR code. */
class PinnedTrustManager(private val expected: String?) : X509TrustManager {
    /** The fingerprint the server actually presented (for the manual "compare" flow). */
    @Volatile var seen: String? = null
        private set

    override fun checkServerTrusted(chain: Array<out X509Certificate>?, authType: String?) {
        val leaf = chain?.firstOrNull() ?: throw CertificateException("no certificate")
        val fp = sha256Hex(leaf.encoded)
        seen = fp
        if (expected != null && !fp.equals(expected, ignoreCase = true)) {
            throw CertificateException("certificate does not match the paired PC")
        }
    }

    override fun checkClientTrusted(chain: Array<out X509Certificate>?, authType: String?) =
        throw CertificateException("not a server")

    override fun getAcceptedIssuers(): Array<X509Certificate> = emptyArray()

    companion object {
        fun sha256Hex(b: ByteArray): String =
            MessageDigest.getInstance("SHA-256").digest(b).joinToString("") { "%02x".format(it) }
    }
}

class WsClosed(msg: String) : IOException(msg)

/**
 * Minimal RFC 6455 WebSocket client over TLS (client frames are masked,
 * fragmented messages are joined, ping is answered).
 */
class WebSocket private constructor(
    private val socket: SSLSocket,
    private val input: InputStream,
    private val output: OutputStream,
) {
    private val random = SecureRandom()
    private val writeLock = Any()
    @Volatile var closed = false
        private set

    sealed class Msg {
        class Text(val text: String) : Msg()
        class Binary(val data: ByteArray) : Msg()
    }

    companion object {
        const val MAX_MESSAGE = 8 shl 20

        /**
         * Connects, checks the pinned certificate (null = record only, for the
         * manual pairing flow where the user compares the fingerprint).
         */
        fun connect(host: String, port: Int, trust: PinnedTrustManager, timeoutMs: Int = 6000): WebSocket {
            val ctx = SSLContext.getInstance("TLS")
            ctx.init(null, arrayOf(trust), SecureRandom())
            // A plain TLS socket (not one layered over a connected Socket): on Android the
            // layered kind can hold back writes while another thread waits in read().
            val ssl = ctx.socketFactory.createSocket() as SSLSocket
            val raw: Socket = ssl
            try {
                ssl.connect(InetSocketAddress(host, port), timeoutMs)
                ssl.tcpNoDelay = true
                ssl.soTimeout = timeoutMs
                ssl.startHandshake()
                val input = BufferedInputStream(ssl.inputStream, 64 * 1024)
                val output = ssl.outputStream
                handshake(host, port, input, output)
                ssl.soTimeout = 0
                return WebSocket(ssl, input, output)
            } catch (e: Exception) {
                try { raw.close() } catch (_: Exception) {}
                throw e
            }
        }

        private fun handshake(host: String, port: Int, input: InputStream, output: OutputStream) {
            val keyBytes = ByteArray(16).also { SecureRandom().nextBytes(it) }
            val key = Base64.getEncoder().encodeToString(keyBytes)
            val req = "GET / HTTP/1.1\r\n" +
                "Host: $host:$port\r\n" +
                "Upgrade: websocket\r\n" +
                "Connection: Upgrade\r\n" +
                "Sec-WebSocket-Key: $key\r\n" +
                "Sec-WebSocket-Version: 13\r\n" +
                "User-Agent: GAMEVAULT-Remote\r\n\r\n"
            output.write(req.toByteArray(Charsets.US_ASCII))
            output.flush()
            val lines = ArrayList<String>()
            val line = StringBuilder()
            var total = 0
            while (true) {
                val b = input.read()
                if (b < 0) throw EOFException("handshake: connection closed")
                if (++total > 16_384) throw IOException("handshake: response too long")
                if (b == '\n'.code) {
                    val l = line.toString().trimEnd('\r')
                    line.setLength(0)
                    if (l.isEmpty()) break
                    lines.add(l)
                } else {
                    line.append(b.toChar())
                }
            }
            if (lines.isEmpty() || !lines[0].contains(" 101")) throw IOException("handshake refused: ${lines.firstOrNull()}")
            val accept = lines.drop(1).firstOrNull { it.startsWith("sec-websocket-accept:", ignoreCase = true) }
                ?.substringAfter(':')?.trim()
            val expected = Base64.getEncoder().encodeToString(
                MessageDigest.getInstance("SHA-1").digest((key + "258EAFA5-E914-47DA-95CA-C5AB0DC85B11").toByteArray()),
            )
            if (accept != expected) throw IOException("handshake: bad accept key")
        }
    }

    fun sendText(text: String) = sendFrame(0x1, text.toByteArray(Charsets.UTF_8))

    fun sendBinary(data: ByteArray) = sendFrame(0x2, data)

    private fun sendFrame(opcode: Int, payload: ByteArray) {
        if (closed) throw WsClosed("closed")
        val len = payload.size
        val header = ByteArray(14)
        var n = 0
        header[n++] = (0x80 or opcode).toByte()
        when {
            len < 126 -> header[n++] = (0x80 or len).toByte()
            len < 65536 -> {
                header[n++] = (0x80 or 126).toByte()
                header[n++] = (len shr 8).toByte()
                header[n++] = len.toByte()
            }
            else -> {
                header[n++] = (0x80 or 127).toByte()
                for (s in 7 downTo 0) header[n++] = (len.toLong() shr (8 * s)).toByte()
            }
        }
        val mask = ByteArray(4).also { random.nextBytes(it) }
        System.arraycopy(mask, 0, header, n, 4)
        n += 4
        val masked = ByteArray(len)
        for (i in 0 until len) masked[i] = (payload[i].toInt() xor mask[i and 3].toInt()).toByte()
        synchronized(writeLock) {
            try {
                output.write(header, 0, n)
                output.write(masked)
                output.flush()
            } catch (e: IOException) {
                closed = true
                throw e
            }
        }
    }

    /** Blocks until the next text/binary message. Throws when the connection ends. */
    fun receive(): Msg {
        var opcode = -1
        var buf = java.io.ByteArrayOutputStream()
        while (true) {
            val b0 = readByte()
            val b1 = readByte()
            val fin = b0 and 0x80 != 0
            val op = b0 and 0x0F
            var len = (b1 and 0x7F).toLong()
            if (len == 126L) len = ((readByte() shl 8) or readByte()).toLong()
            else if (len == 127L) { len = 0; repeat(8) { len = (len shl 8) or readByte().toLong() } }
            val maskedFrame = b1 and 0x80 != 0
            val mask = if (maskedFrame) ByteArray(4).also { readFully(it) } else null
            if (len > MAX_MESSAGE) throw IOException("message too large")
            val data = ByteArray(len.toInt()).also { readFully(it) }
            if (mask != null) for (i in data.indices) data[i] = (data[i].toInt() xor mask[i and 3].toInt()).toByte()
            when (op) {
                0x8 -> { closed = true; try { sendClose() } catch (_: Exception) {}; throw WsClosed("closed by server") }
                0x9 -> { sendFrameQuiet(0xA, data); continue }
                0xA -> continue
                0x0 -> { if (opcode < 0) throw IOException("unexpected continuation") }
                0x1, 0x2 -> { opcode = op; buf = java.io.ByteArrayOutputStream() }
                else -> throw IOException("unknown opcode $op")
            }
            buf.write(data)
            if (buf.size() > MAX_MESSAGE) throw IOException("message too large")
            if (fin) {
                val bytes = buf.toByteArray()
                return if (opcode == 0x1) Msg.Text(String(bytes, Charsets.UTF_8)) else Msg.Binary(bytes)
            }
        }
    }

    private fun sendFrameQuiet(op: Int, data: ByteArray) {
        try { sendFrame(op, data) } catch (_: Exception) {}
    }

    private fun sendClose() = sendFrame(0x8, byteArrayOf(0x03, 0xE8.toByte()))

    private fun readByte(): Int {
        val b = input.read()
        if (b < 0) { closed = true; throw EOFException("connection closed") }
        return b
    }

    private fun readFully(b: ByteArray) {
        var off = 0
        while (off < b.size) {
            val n = input.read(b, off, b.size - off)
            if (n < 0) { closed = true; throw EOFException("connection closed") }
            off += n
        }
    }

    fun close() {
        if (!closed) {
            try { sendClose() } catch (_: Exception) {}
        }
        closed = true
        try { socket.close() } catch (_: Exception) {}
    }
}
