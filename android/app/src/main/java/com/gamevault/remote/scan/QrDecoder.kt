package com.gamevault.remote.scan

import com.google.zxing.BarcodeFormat
import com.google.zxing.BinaryBitmap
import com.google.zxing.DecodeHintType
import com.google.zxing.NotFoundException
import com.google.zxing.PlanarYUVLuminanceSource
import com.google.zxing.ReaderException
import com.google.zxing.common.HybridBinarizer
import com.google.zxing.qrcode.QRCodeReader

/**
 * Finds a QR code in one camera frame (the brightness plane of a YUV image).
 * Plain Kotlin + ZXing core, so it is tested on a normal JVM too.
 */
class QrDecoder {
    private val reader = QRCodeReader()
    private val hints = mapOf(
        DecodeHintType.TRY_HARDER to true,
        DecodeHintType.POSSIBLE_FORMATS to listOf(BarcodeFormat.QR_CODE),
        DecodeHintType.CHARACTER_SET to "UTF-8",
    )
    private var buf = ByteArray(0)

    /**
     * [y] holds the brightness rows; a row is [rowStride] bytes long (≥ [width], cameras add padding).
     * Returns the QR text or null. QR codes are found in any rotation, so the frame is not turned.
     */
    fun decode(y: ByteArray, width: Int, height: Int, rowStride: Int = width): String? {
        val data = if (rowStride == width) {
            y
        } else {
            if (buf.size < width * height) buf = ByteArray(width * height)
            for (row in 0 until height) System.arraycopy(y, row * rowStride, buf, row * width, width)
            buf
        }
        val src = PlanarYUVLuminanceSource(data, width, height, 0, 0, width, height, false)
        return tryDecode(src) ?: tryDecode(src.invert()) // also light-on-dark codes
    }

    private fun tryDecode(src: com.google.zxing.LuminanceSource): String? = try {
        reader.decode(BinaryBitmap(HybridBinarizer(src)), hints).text
    } catch (_: NotFoundException) {
        null
    } catch (_: ReaderException) {
        null
    } catch (_: RuntimeException) {
        null
    } finally {
        reader.reset()
    }
}
