package com.gamevault.remote.net

/**
 * Receives the PC screen: JPEG pictures as binary frames `[8][seq][w][h][jpeg]`.
 * Every picture is acknowledged after `onFrame` returned (= decoded), so the PC sends
 * only as fast as this phone can show them. No Android classes – tested on a JVM.
 */
class ScreenStream(
    private val client: RemoteClient,
    /** Called on the network thread with the JPEG bytes at `data[offset until offset+len]`. */
    private val onFrame: (seq: Long, width: Int, height: Int, data: ByteArray, offset: Int, len: Int) -> Unit,
) : RemoteClient.Listener {
    @Volatile var frames = 0L
        private set
    @Volatile var bytes = 0L
        private set
    @Volatile private var lastSeq = 0L

    fun attach() = client.addListener(this)
    fun detach() = client.removeListener(this)

    override fun onBinary(data: ByteArray) {
        if (data.size < 10 || data[0].toInt() != FRAME_SCREEN) return
        val seq = ((data[1].toLong() and 0xff) shl 24) or ((data[2].toLong() and 0xff) shl 16) or
            ((data[3].toLong() and 0xff) shl 8) or (data[4].toLong() and 0xff)
        val w = ((data[5].toInt() and 0xff) shl 8) or (data[6].toInt() and 0xff)
        val h = ((data[7].toInt() and 0xff) shl 8) or (data[8].toInt() and 0xff)
        // Late pictures (after a newer one) are dropped, but still acknowledged.
        if (seq > lastSeq || seq < lastSeq - 1_000_000) {
            lastSeq = seq
            try { onFrame(seq, w, h, data, 9, data.size - 9) } catch (_: Exception) {}
            frames++
            bytes += data.size
        }
        client.request("screenAck", mapOf("seq" to seq)) {}
    }

    companion object {
        const val FRAME_SCREEN = 8
    }
}
