package com.gamevault.remote.scan

import android.Manifest
import android.annotation.SuppressLint
import android.app.Activity
import android.content.Context
import android.content.Intent
import android.content.pm.PackageManager
import android.graphics.Canvas
import android.graphics.Color
import android.graphics.ImageFormat
import android.graphics.Matrix
import android.graphics.Paint
import android.graphics.RectF
import android.graphics.SurfaceTexture
import android.hardware.camera2.CameraAccessException
import android.hardware.camera2.CameraCaptureSession
import android.hardware.camera2.CameraCharacteristics
import android.hardware.camera2.CameraDevice
import android.hardware.camera2.CameraManager
import android.hardware.camera2.CaptureRequest
import android.media.ImageReader
import android.net.Uri
import android.os.Bundle
import android.os.Handler
import android.os.HandlerThread
import android.os.Looper
import android.provider.Settings
import android.util.Log
import android.util.Size
import android.view.Gravity
import android.view.Surface
import android.view.TextureView
import android.view.View
import android.widget.FrameLayout
import android.widget.LinearLayout
import android.widget.TextView
import com.gamevault.remote.S
import com.gamevault.remote.ui.C
import com.gamevault.remote.ui.Ic
import com.gamevault.remote.ui.Style
import com.gamevault.remote.ui.WRAP
import com.gamevault.remote.ui.button
import com.gamevault.remote.ui.dp
import com.gamevault.remote.ui.hbox
import com.gamevault.remote.ui.icon
import com.gamevault.remote.ui.lp
import com.gamevault.remote.ui.rounded
import com.gamevault.remote.ui.text
import com.gamevault.remote.ui.vbox
import java.util.concurrent.atomic.AtomicBoolean
import kotlin.math.abs
import kotlin.math.max

/**
 * QR scanner for pairing, built on Android's own camera API (Camera2) and ZXing.
 * Replaces the old scanner library (outdated camera API: black preview on newer
 * Samsung phones, no way back after "deny").
 *
 * - asks for the camera permission itself; after "deny" a button opens the app settings
 * - the picture is shown without stretching, portrait only
 * - torch button, and a clear message (+ retry) when the camera delivers no picture
 * - returns the QR text as [EXTRA_TEXT]; every failure is shown, nothing fails silently
 */
class ScanActivity : Activity() {
    private lateinit var texture: TextureView
    private lateinit var message: TextView
    private lateinit var actions: LinearLayout
    private lateinit var torchButton: View
    private var thread: HandlerThread? = null
    private var bg: Handler? = null
    private val main = Handler(Looper.getMainLooper())
    private var camera: CameraDevice? = null
    private var session: CameraCaptureSession? = null
    private var reader: ImageReader? = null
    private var request: CaptureRequest.Builder? = null
    private var previewSize: Size? = null
    private var hasTorch = false
    private var torchOn = false
    private val decoding = AtomicBoolean(false)
    private val decoder = QrDecoder()
    @Volatile private var lastFrameAt = 0L
    @Volatile private var done = false
    private var opening = false
    /** Asked once in this visit; after a "deny" we don't ask again on every resume. */
    private var askedNow = false

    override fun onCreate(savedInstanceState: Bundle?) {
        super.onCreate(savedInstanceState)
        val root = FrameLayout(this).apply { setBackgroundColor(Color.BLACK) }
        texture = TextureView(this)
        root.addView(texture, FrameLayout.LayoutParams(-1, -1))
        root.addView(Frame(this), FrameLayout.LayoutParams(-1, -1))

        // Top bar: close + torch.
        root.addView(hbox {
            setPadding(dp(12), dp(36), dp(12), dp(12))
            addView(icon(Ic.CLOSE, Color.WHITE, 28).apply {
                setOnClickListener { finishWith(null) }
                contentDescription = S.t("Schließen", "Close")
                setPadding(dp(2), dp(2), dp(2), dp(2))
            })
            addView(View(context), lp(0, 1, weight = 1f))
            torchButton = icon(Ic.BOLT, Color.WHITE, 28).apply {
                setOnClickListener { toggleTorch() }
                contentDescription = S.t("Taschenlampe", "Torch")
                visibility = View.GONE
            }
            addView(torchButton)
        }, FrameLayout.LayoutParams(-1, WRAP, Gravity.TOP))

        // Bottom: message + actions.
        message = text(S.t("Richte die Kamera auf den QR-Code am PC.", "Point the camera at the QR code on the PC."), 15f, Color.WHITE, true).apply { gravity = Gravity.CENTER }
        actions = vbox()
        root.addView(vbox(20) {
            gravity = Gravity.CENTER_HORIZONTAL
            background = rounded(Color.argb(200, 16, 17, 20), dp(22).toFloat())
            addView(message)
            addView(actions, lp(top = dp(6)))
        }, FrameLayout.LayoutParams(-1, WRAP, Gravity.BOTTOM).apply { setMargins(dp(14), 0, dp(14), dp(28)) })
        setContentView(root)
        texture.surfaceTextureListener = object : TextureView.SurfaceTextureListener {
            override fun onSurfaceTextureAvailable(st: SurfaceTexture, w: Int, h: Int) = startIfAllowed()
            override fun onSurfaceTextureSizeChanged(st: SurfaceTexture, w: Int, h: Int) = applyTransform()
            override fun onSurfaceTextureDestroyed(st: SurfaceTexture) = true
            override fun onSurfaceTextureUpdated(st: SurfaceTexture) {}
        }
    }

    override fun onResume() {
        super.onResume()
        // Coming back from the app settings: the permission may now be granted.
        if (texture.isAvailable) startIfAllowed()
    }

    override fun onPause() {
        closeCamera()
        super.onPause()
    }

    // ----- Permission -----------------------------------------------------------------

    private fun startIfAllowed() {
        if (done || camera != null || opening) return
        val prefs = getSharedPreferences("scan", MODE_PRIVATE)
        if (checkSelfPermission(Manifest.permission.CAMERA) == PackageManager.PERMISSION_GRANTED) {
            openCamera()
        } else if (!askedNow && (!prefs.getBoolean("asked", false) || shouldShowRequestPermissionRationale(Manifest.permission.CAMERA))) {
            askedNow = true
            prefs.edit().putBoolean("asked", true).apply()
            requestPermissions(arrayOf(Manifest.permission.CAMERA), REQ_CAMERA)
        } else {
            showDenied()
        }
    }

    override fun onRequestPermissionsResult(requestCode: Int, permissions: Array<out String>, grantResults: IntArray) {
        super.onRequestPermissionsResult(requestCode, permissions, grantResults)
        if (requestCode != REQ_CAMERA) return
        if (grantResults.firstOrNull() == PackageManager.PERMISSION_GRANTED) {
            if (texture.isAvailable) openCamera()
        } else {
            showDenied()
        }
    }

    private fun showDenied() {
        setMessage(
            S.t("GAMEVAULT darf die Kamera nicht benutzen.", "GAMEVAULT may not use the camera."),
            S.t("Erlaube „Kamera“ in den App-Einstellungen – oder verbinde dich ohne Kamera.", "Allow \"Camera\" in the app settings – or connect without the camera."),
        )
        actions.removeAllViews()
        if (shouldShowRequestPermissionRationale(Manifest.permission.CAMERA)) {
            actions.addView(button(S.t("Kamera erlauben", "Allow camera"), Style.PRIMARY) {
                requestPermissions(arrayOf(Manifest.permission.CAMERA), REQ_CAMERA)
            }, lp(top = dp(10)))
        } else {
            actions.addView(button(S.t("App-Einstellungen öffnen", "Open app settings"), Style.PRIMARY) {
                startActivity(Intent(Settings.ACTION_APPLICATION_DETAILS_SETTINGS, Uri.fromParts("package", packageName, null)))
            }, lp(top = dp(10)))
        }
        actions.addView(button(S.t("Ohne Kamera verbinden", "Connect without camera"), Style.GHOST) { finishWith(null, manual = true) }, lp(top = dp(6)))
    }

    // ----- Camera -------------------------------------------------------------------

    private fun startThread() {
        if (thread != null) return
        thread = HandlerThread("gv-scan").also { it.start() }
        bg = Handler(thread!!.looper)
    }

    @SuppressLint("MissingPermission")
    private fun openCamera() {
        if (done || camera != null || opening) return
        val cm = getSystemService(Context.CAMERA_SERVICE) as CameraManager
        val id = try { pickCamera(cm) } catch (e: Exception) { null }
        if (id == null) {
            showError(S.t("Keine Kamera gefunden.", "No camera found."))
            return
        }
        val ch = cm.getCameraCharacteristics(id)
        hasTorch = ch.get(CameraCharacteristics.FLASH_INFO_AVAILABLE) == true
        torchButton.visibility = if (hasTorch) View.VISIBLE else View.GONE
        val map = ch.get(CameraCharacteristics.SCALER_STREAM_CONFIGURATION_MAP)
        val yuvSizes = map?.getOutputSizes(ImageFormat.YUV_420_888)?.toList().orEmpty()
        val previewSizes = map?.getOutputSizes(SurfaceTexture::class.java)?.toList().orEmpty()
        // One size for picture and analysis: about 720p, the same shape for both.
        val size = chooseSize(yuvSizes.filter { s -> previewSizes.any { it.width == s.width && it.height == s.height } }.ifEmpty { yuvSizes })
        if (size == null) {
            showError(S.t("Die Kamera liefert kein passendes Bildformat.", "The camera offers no usable picture format."))
            return
        }
        previewSize = size
        startThread()
        opening = true
        lastFrameAt = 0L
        setMessage(S.t("Richte die Kamera auf den QR-Code am PC.", "Point the camera at the QR code on the PC."), null)
        actions.removeAllViews()
        try {
            cm.openCamera(id, object : CameraDevice.StateCallback() {
                override fun onOpened(cd: CameraDevice) {
                    opening = false
                    if (done) { cd.close(); return }
                    camera = cd
                    startPreview(cd, size)
                }

                override fun onDisconnected(cd: CameraDevice) {
                    opening = false
                    cd.close()
                    camera = null
                    main.post { showError(S.t("Die Kamera wurde von einer anderen App übernommen.", "Another app took over the camera.")) }
                }

                override fun onError(cd: CameraDevice, error: Int) {
                    opening = false
                    cd.close()
                    camera = null
                    Log.w(TAG, "camera error $error")
                    val text = when (error) {
                        ERROR_CAMERA_IN_USE, ERROR_MAX_CAMERAS_IN_USE -> S.t("Die Kamera wird gerade von einer anderen App benutzt.", "The camera is being used by another app.")
                        ERROR_CAMERA_DISABLED -> S.t("Die Kamera ist auf diesem Handy gesperrt (z. B. durch eine Richtlinie).", "The camera is disabled on this phone (e.g. by a policy).")
                        else -> S.t("Die Kamera konnte nicht gestartet werden (Fehler $error).", "The camera could not be started (error $error).")
                    }
                    main.post { showError(text) }
                }
            }, bg)
        } catch (e: CameraAccessException) {
            opening = false
            Log.w(TAG, "open failed", e)
            showError(S.t("Kein Zugriff auf die Kamera.", "No access to the camera."))
        } catch (e: SecurityException) {
            opening = false
            showDenied()
        }
    }

    private fun pickCamera(cm: CameraManager): String? {
        val ids = cm.cameraIdList
        return ids.firstOrNull { cm.getCameraCharacteristics(it).get(CameraCharacteristics.LENS_FACING) == CameraCharacteristics.LENS_FACING_BACK }
            ?: ids.firstOrNull()
    }

    /** Close to 1280×720 (enough for a QR code on a monitor, light on the battery). */
    private fun chooseSize(sizes: List<Size>): Size? {
        val ok = sizes.filter { it.width <= 1920 && it.height <= 1080 && it.width >= 480 }
        return (ok.ifEmpty { sizes }).minByOrNull { abs(it.width * it.height - 1280 * 720) + abs(it.width * 9 - it.height * 16) }
    }

    private fun startPreview(cd: CameraDevice, size: Size) {
        val st = texture.surfaceTexture ?: run { main.post { showError(S.t("Die Kameraansicht ist nicht bereit.", "The camera view is not ready.")) }; return }
        st.setDefaultBufferSize(size.width, size.height)
        val preview = Surface(st)
        val ir = ImageReader.newInstance(size.width, size.height, ImageFormat.YUV_420_888, 2)
        reader = ir
        ir.setOnImageAvailableListener({ r -> analyze(r) }, bg)
        main.post { applyTransform() }
        try {
            val b = cd.createCaptureRequest(CameraDevice.TEMPLATE_PREVIEW).apply {
                addTarget(preview)
                addTarget(ir.surface)
                set(CaptureRequest.CONTROL_MODE, CaptureRequest.CONTROL_MODE_AUTO)
                set(CaptureRequest.CONTROL_AF_MODE, focusMode(cd.id))
                set(CaptureRequest.CONTROL_AE_MODE, CaptureRequest.CONTROL_AE_MODE_ON)
            }
            request = b
            @Suppress("DEPRECATION")
            cd.createCaptureSession(listOf(preview, ir.surface), object : CameraCaptureSession.StateCallback() {
                override fun onConfigured(s: CameraCaptureSession) {
                    if (camera == null || done) { s.close(); return }
                    session = s
                    try {
                        s.setRepeatingRequest(b.build(), null, bg)
                        watchForPicture()
                    } catch (e: Exception) {
                        Log.w(TAG, "repeating request failed", e)
                        main.post { showError(S.t("Die Kamera liefert kein Bild.", "The camera delivers no picture.")) }
                    }
                }

                override fun onConfigureFailed(s: CameraCaptureSession) {
                    main.post { showError(S.t("Die Kamera liefert kein Bild.", "The camera delivers no picture.")) }
                }
            }, bg)
        } catch (e: Exception) {
            Log.w(TAG, "session failed", e)
            main.post { showError(S.t("Die Kamera konnte nicht gestartet werden.", "The camera could not be started.")) }
        }
    }

    private fun focusMode(id: String): Int {
        val modes = (getSystemService(Context.CAMERA_SERVICE) as CameraManager)
            .getCameraCharacteristics(id).get(CameraCharacteristics.CONTROL_AF_AVAILABLE_MODES)?.toList().orEmpty()
        return when {
            CaptureRequest.CONTROL_AF_MODE_CONTINUOUS_PICTURE in modes -> CaptureRequest.CONTROL_AF_MODE_CONTINUOUS_PICTURE
            CaptureRequest.CONTROL_AF_MODE_CONTINUOUS_VIDEO in modes -> CaptureRequest.CONTROL_AF_MODE_CONTINUOUS_VIDEO
            CaptureRequest.CONTROL_AF_MODE_AUTO in modes -> CaptureRequest.CONTROL_AF_MODE_AUTO
            else -> CaptureRequest.CONTROL_AF_MODE_OFF
        }
    }

    /** No picture within 4 s → say so and offer a restart (never a silent black screen). */
    private fun watchForPicture() {
        main.postDelayed({
            if (!done && camera != null && lastFrameAt == 0L) {
                showError(S.t("Die Kamera liefert kein Bild.", "The camera delivers no picture."))
            }
        }, 4000)
    }

    private fun analyze(r: ImageReader) {
        val img = try { r.acquireLatestImage() } catch (_: Exception) { null } ?: return
        lastFrameAt = System.currentTimeMillis()
        try {
            if (done || !decoding.compareAndSet(false, true)) return
            val plane = img.planes[0]
            val buf = plane.buffer
            val bytes = ByteArray(buf.remaining())
            buf.get(bytes)
            val w = img.width
            val h = img.height
            val stride = plane.rowStride
            // The last row may be shorter than the stride; pad it.
            val full = if (bytes.size < stride * h) bytes.copyOf(stride * h) else bytes
            val text = decoder.decode(full, w, h, stride)
            decoding.set(false)
            if (text != null && !done) {
                done = true
                main.post { finishWith(text) }
            }
        } catch (e: Exception) {
            decoding.set(false)
            Log.w(TAG, "decode failed", e)
        } finally {
            img.close()
        }
    }

    private fun toggleTorch() {
        val b = request ?: return
        val s = session ?: return
        torchOn = !torchOn
        b.set(CaptureRequest.FLASH_MODE, if (torchOn) CaptureRequest.FLASH_MODE_TORCH else CaptureRequest.FLASH_MODE_OFF)
        try { s.setRepeatingRequest(b.build(), null, bg) } catch (_: Exception) {}
    }

    /** Shows the picture like a photo (filling the screen, not stretched). Portrait only. */
    private fun applyTransform() {
        val size = previewSize ?: return
        val vw = texture.width.toFloat()
        val vh = texture.height.toFloat()
        if (vw == 0f || vh == 0f) return
        // In portrait the camera picture arrives turned: width and height swap.
        val bw = size.height.toFloat()
        val bh = size.width.toFloat()
        val scale = max(vw / bw, vh / bh)
        val m = Matrix()
        m.setScale(bw * scale / vw, bh * scale / vh, vw / 2, vh / 2)
        texture.setTransform(m)
    }

    private fun showError(text: String) {
        if (done) return
        closeCamera()
        setMessage(text, S.t("Andere Kamera-Apps schließen und neu versuchen – oder ohne Kamera verbinden.", "Close other camera apps and try again – or connect without the camera."))
        actions.removeAllViews()
        actions.addView(button(S.t("Neu versuchen", "Try again"), Style.PRIMARY) { startIfAllowed() }, lp(top = dp(10)))
        actions.addView(button(S.t("Ohne Kamera verbinden", "Connect without camera"), Style.GHOST) { finishWith(null, manual = true) }, lp(top = dp(6)))
    }

    private fun setMessage(title: String, sub: String?) {
        message.text = if (sub != null) "$title\n\n$sub" else title
    }

    private fun closeCamera() {
        try { session?.close() } catch (_: Exception) {}
        session = null
        try { camera?.close() } catch (_: Exception) {}
        camera = null
        try { reader?.close() } catch (_: Exception) {}
        reader = null
        opening = false
        torchOn = false
        thread?.quitSafely()
        thread = null
        bg = null
    }

    private fun finishWith(text: String?, manual: Boolean = false) {
        done = true
        closeCamera()
        val data = Intent()
        if (text != null) data.putExtra(EXTRA_TEXT, text)
        if (manual) data.putExtra(EXTRA_MANUAL, true)
        setResult(if (text != null) RESULT_OK else RESULT_CANCELED, data)
        finish()
    }

    @Deprecated("Deprecated in Java")
    override fun onBackPressed() {
        finishWith(null)
    }

    /** Darkened screen with a clear square in the middle. */
    private class Frame(ctx: Context) : View(ctx) {
        private val shade = Paint().apply { color = Color.argb(140, 0, 0, 0) }
        private val corner = Paint(Paint.ANTI_ALIAS_FLAG).apply {
            color = C.accent2
            style = Paint.Style.STROKE
            strokeWidth = ctx.dp(4).toFloat()
            strokeCap = Paint.Cap.ROUND
        }
        private val r = RectF()

        override fun onDraw(c: Canvas) {
            val s = minOf(width, height) * 0.68f
            r.set((width - s) / 2, (height - s) / 2.4f, (width + s) / 2, (height - s) / 2.4f + s)
            c.drawRect(0f, 0f, width.toFloat(), r.top, shade)
            c.drawRect(0f, r.bottom, width.toFloat(), height.toFloat(), shade)
            c.drawRect(0f, r.top, r.left, r.bottom, shade)
            c.drawRect(r.right, r.top, width.toFloat(), r.bottom, shade)
            val l = s * 0.12f
            for ((x, y, dx, dy) in listOf(
                arrayOf(r.left, r.top, 1f, 1f), arrayOf(r.right, r.top, -1f, 1f),
                arrayOf(r.left, r.bottom, 1f, -1f), arrayOf(r.right, r.bottom, -1f, -1f),
            )) {
                c.drawLine(x, y, x + dx * l, y, corner)
                c.drawLine(x, y, x, y + dy * l, corner)
            }
        }
    }

    companion object {
        const val EXTRA_TEXT = "text"
        const val EXTRA_MANUAL = "manual"
        private const val REQ_CAMERA = 51
        private const val TAG = "GameVaultScan"
    }
}
