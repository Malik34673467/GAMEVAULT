// Checks the app's QR decoding on a normal JVM: real QR codes from ZXing's writer,
// as camera frames (with row padding, rotated, dark/light swapped, noisy, small).
import com.gamevault.remote.scan.QrDecoder
import com.google.zxing.BarcodeFormat
import com.google.zxing.EncodeHintType
import com.google.zxing.qrcode.QRCodeWriter
import kotlin.random.Random

fun check(cond: Boolean, msg: String) {
    if (!cond) { System.err.println("FAIL: $msg"); kotlin.system.exitProcess(1) }
    println("ok  - $msg")
}

/** Draws the QR into a grey camera-like frame; returns the Y plane with padding per row. */
fun frame(text: String, w: Int, h: Int, size: Int, stride: Int, rotate: Boolean, invert: Boolean, noise: Int): ByteArray {
    val m = QRCodeWriter().encode(text, BarcodeFormat.QR_CODE, size, size, mapOf(EncodeHintType.MARGIN to 2))
    val y = ByteArray(stride * h)
    val rnd = Random(7)
    val ox = (w - size) / 2
    val oy = (h - size) / 2
    for (r in 0 until h) for (c in 0 until w) {
        var v = 150 + rnd.nextInt(-noise, noise + 1)
        val qx = c - ox
        val qy = r - oy
        if (qx in 0 until size && qy in 0 until size) {
            val black = if (rotate) m.get(qy, size - 1 - qx) else m.get(qx, qy)
            v = if (black xor invert) 25 + rnd.nextInt(0, noise + 1) else 230 - rnd.nextInt(0, noise + 1)
        }
        y[r * stride + c] = v.coerceIn(0, 255).toByte()
    }
    return y
}

fun main() {
    val text = "gamevault://pair?d=eyJ2IjoxLCJwYyI6IkRFU0tUT1AtR0NQSjEyRiIsImhvc3RzIjpbIjE5Mi4xNjguMTc4LjI0Il0sInBvcnQiOjQ3ODIwfQ"
    val d = QrDecoder()
    check(d.decode(frame(text, 640, 480, 300, 640, false, false, 0), 640, 480) == text, "plain frame")
    check(d.decode(frame(text, 1280, 720, 420, 1344, false, false, 0), 1280, 720, 1344) == text, "camera row padding (stride 1344)")
    check(d.decode(frame(text, 1280, 720, 420, 1280, true, false, 0), 1280, 720) == text, "turned by 90°")
    check(d.decode(frame(text, 1280, 720, 420, 1280, false, true, 0), 1280, 720) == text, "light on dark")
    check(d.decode(frame(text, 1920, 1080, 500, 1920, false, false, 25), 1920, 1080) == text, "noisy 1080p frame")
    check(d.decode(frame(text, 640, 480, 200, 640, false, false, 10), 640, 480) == text, "small code")
    check(d.decode(ByteArray(640 * 480) { 120 }, 640, 480) == null, "empty frame → null")
    val t0 = System.nanoTime()
    val f = frame(text, 1280, 720, 420, 1280, false, false, 15)
    repeat(20) { d.decode(f, 1280, 720) }
    val ms = (System.nanoTime() - t0) / 20 / 1_000_000
    check(ms < 200, "fast enough ($ms ms per 720p frame on this machine)")
    println("ALL PASSED")
}
