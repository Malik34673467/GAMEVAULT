package com.gamevault.remote.widget

import android.graphics.Bitmap
import android.graphics.BitmapShader
import android.graphics.Canvas
import android.graphics.Color
import android.graphics.LinearGradient
import android.graphics.Matrix
import android.graphics.Paint
import android.graphics.Path
import android.graphics.RectF
import android.graphics.Shader
import android.graphics.Typeface
import com.gamevault.remote.art.VaultArt

/** Everything the home screen widget shows. */
data class WidgetState(
    val pc: String,
    /** online · connecting · offline · unpaired */
    val state: String,
    /** Second line when no game runs, e.g. "Kein Spiel läuft". */
    val note: String,
    val statusText: String,
    val game: String? = null,
    val gameSince: String? = null,
    val cpu: Int? = null,
    val cpuTemp: Int? = null,
    val gpu: Int? = null,
    val gpuTemp: Int? = null,
    val ram: Int? = null,
)

class WidgetColors(val accent: Int, val heroA: Int, val heroB: Int)

/**
 * Draws the widget as one picture, so it looks the same on every phone and follows the
 * design chosen in the app.
 */
class WidgetArt(private val density: Float, private val colors: WidgetColors) {
    private val soft = Color.argb(190, 255, 255, 255)
    private val faint = Color.argb(130, 255, 255, 255)
    private fun d(v: Float) = v * density

    private fun text(size: Float, color: Int = Color.WHITE, bold: Boolean = false) = Paint(Paint.ANTI_ALIAS_FLAG).apply {
        textSize = d(size)
        this.color = color
        typeface = Typeface.create(Typeface.DEFAULT, if (bold) Typeface.BOLD else Typeface.NORMAL)
    }

    /** Shortens a text with "…" until it fits. */
    private fun fit(s: String, p: Paint, width: Float): String {
        if (p.measureText(s) <= width) return s
        var n = s.length
        while (n > 1 && p.measureText(s.substring(0, n).trimEnd() + "…") > width) n--
        return s.substring(0, n).trimEnd() + "…"
    }

    private fun statusColor(state: String) = when (state) {
        "online" -> Color.rgb(62, 207, 142)
        "connecting" -> Color.rgb(245, 181, 71)
        else -> Color.rgb(150, 154, 166)
    }

    private fun heat(temp: Int?) = when {
        temp == null -> soft
        temp >= 85 -> Color.rgb(255, 122, 126)
        temp >= 75 -> Color.rgb(255, 201, 107)
        else -> Color.WHITE
    }

    fun draw(c: Canvas, w: Float, h: Float, s: WidgetState, cover: Bitmap?) {
        val r = RectF(0f, 0f, w, h)
        val round = d(24f)
        val bg = Paint(Paint.ANTI_ALIAS_FLAG)
        bg.shader = LinearGradient(0f, 0f, w, h, colors.heroA, colors.heroB, Shader.TileMode.CLAMP)
        c.drawRoundRect(r, round, round, bg)
        val clip = Path()
        clip.addRoundRect(r, round, round, Path.Direction.CW)
        c.save()
        c.clipPath(clip)
        // A big, quiet vault ring in the corner.
        val mark = minOf(maxOf(w, h) * 0.8f, h * 1.5f)
        c.saveLayer(r, Paint().apply { color = Color.argb(15, 255, 255, 255) })
        VaultArt.logo(c, w - mark * 0.16f, h - mark * 0.06f, mark, Color.WHITE)
        c.restore()

        val wide = w >= d(230f)
        val tall = h >= d(150f)
        val high = h >= d(92f)
        when {
            wide && high -> large(c, w, h, s, cover, tall)
            high -> narrow(c, w, h, s)
            else -> strip(c, w, h, s, wide)
        }
        c.restore()
    }

    private fun header(c: Canvas, w: Float, s: WidgetState, pad: Float): Float {
        val y = pad + d(11f)
        VaultArt.logo(c, pad + d(11f), y, d(22f), colors.accent)
        val name = text(15f, bold = true)
        // Room on the right for the round refresh arrow.
        val status = text(12f, soft)
        val right = w - pad - d(30f)
        val label = s.statusText
        val labelW = status.measureText(label) + d(12f)
        c.drawText(fit(s.pc, name, right - labelW - d(10f) - pad - d(30f)), pad + d(30f), y + d(5.4f), name)
        c.drawCircle(right - labelW + d(3f), y, d(4f), Paint(Paint.ANTI_ALIAS_FLAG).apply { color = statusColor(s.state) })
        c.drawText(label, right - labelW + d(12f), y + d(4.3f), status)
        refresh(c, w - pad - d(9f), y)
        return y + d(11f)
    }

    /** Round arrow: tap to refresh. */
    private fun refresh(c: Canvas, cx: Float, cy: Float) {
        val p = Paint(Paint.ANTI_ALIAS_FLAG).apply {
            style = Paint.Style.STROKE
            strokeCap = Paint.Cap.ROUND
            strokeWidth = d(1.9f)
            color = soft
        }
        val r = d(6.4f)
        c.drawArc(RectF(cx - r, cy - r, cx + r, cy + r), 30f, 285f, false, p)
        // The head sits at the end of the arc (315 degrees) and points along it.
        val a = Math.toRadians(315.0)
        val nx = Math.cos(a).toFloat()
        val ny = Math.sin(a).toFloat()
        val x = cx + r * nx
        val y = cy + r * ny
        val tip = Path()
        tip.moveTo(x - ny * d(4.6f), y + nx * d(4.6f))
        tip.lineTo(x + nx * d(3.6f) + ny * d(0.6f), y + ny * d(3.6f) - nx * d(0.6f))
        tip.lineTo(x - nx * d(3.6f) + ny * d(0.6f), y - ny * d(3.6f) - nx * d(0.6f))
        tip.close()
        c.drawPath(tip, Paint(Paint.ANTI_ALIAS_FLAG).apply { color = soft })
    }

    private fun large(c: Canvas, w: Float, h: Float, s: WidgetState, cover: Bitmap?, tall: Boolean) {
        val pad = d(15f)
        val top = header(c, w, s, pad)
        // Never connected or switched off: the whole width belongs to the text.
        if (s.cpu == null && s.gpu == null && s.cpuTemp == null && s.gpuTemp == null) return game(c, pad, top + d(6f), w - pad, h - pad, s, cover)
        val ringSize = if (tall) minOf(d(74f), h * 0.36f) else minOf(d(62f), h - top - pad - d(8f))
        val rings = listOf(Triple("CPU", s.cpu, s.cpuTemp), Triple("GPU", s.gpu, s.gpuTemp)) +
            if (tall) listOf(Triple("RAM", s.ram, null)) else emptyList()
        if (tall) {
            val rowTop = top + d(11f)
            val rowBottom = h - pad - ringSize - d(12f)
            game(c, pad, rowTop, w - pad, rowBottom, s, cover)
            val gap = (w - 2 * pad - ringSize * rings.size) / (rings.size - 1)
            rings.forEachIndexed { i, (label, v, t) -> gauge(c, pad + i * (ringSize + gap), h - pad - ringSize, ringSize, label, v, t) }
        } else {
            val y = top + (h - top - pad - ringSize) / 2 + d(5f)
            val x2 = w - pad - ringSize
            val x1 = x2 - ringSize - d(9f)
            gauge(c, x1, y, ringSize, rings[0].first, rings[0].second, rings[0].third)
            gauge(c, x2, y, ringSize, rings[1].first, rings[1].second, rings[1].third)
            game(c, pad, top + d(9f), x1 - d(12f), h - pad, s, cover)
        }
    }

    private fun game(c: Canvas, left: Float, top: Float, right: Float, bottom: Float, s: WidgetState, cover: Bitmap?) {
        var x = left
        val height = bottom - top
        if (s.game != null && height > d(30f)) {
            val ch = minOf(height, d(78f))
            val cw = ch * 2 / 3
            val y = top + (height - ch) / 2
            picture(c, RectF(left, y, left + cw, y + ch), cover, s.game)
            x = left + cw + d(11f)
        }
        val mid = top + height / 2
        if (s.game == null) {
            val p = text(14f, soft)
            val lines = wrap(s.note, p, right - x)
            lines.forEachIndexed { i, l -> c.drawText(l, x, mid + d(5f) + (i - (lines.size - 1) / 2f) * d(18f), p) }
            return
        }
        // A little smaller before a title gets cut off.
        var title = text(15f, bold = true)
        val sub = text(12f, soft)
        fun split() = if (height >= d(50f)) wrap(s.game, title, right - x) else listOf(fit(s.game, title, right - x))
        var lines = split()
        for (size in floatArrayOf(14f, 13f)) if (lines.last().endsWith("…")) { title = text(size, bold = true); lines = split() }
        // The block of title and time is centred.
        var y = mid - (lines.size * d(18f) + (if (s.gameSince != null) d(15f) else 0f)) / 2 + d(13.5f)
        for (l in lines) { c.drawText(l, x, y, title); y += d(18f) }
        s.gameSince?.let { c.drawText(fit(it, sub, right - x), x, y - d(2f), sub) }
    }

    /** Up to two lines; what does not fit ends with "…". */
    private fun wrap(s: String, p: Paint, width: Float): List<String> {
        val words = s.split(" ").filter { it.isNotEmpty() }
        var first = ""
        var n = 0
        while (n < words.size) {
            val next = if (first.isEmpty()) words[n] else first + " " + words[n]
            if (first.isNotEmpty() && p.measureText(next) > width) break
            first = next
            n++
        }
        val rest = words.drop(n).joinToString(" ")
        return if (rest.isEmpty()) listOf(fit(first, p, width)) else listOf(fit(first, p, width), fit(rest, p, width))
    }

    private fun picture(c: Canvas, r: RectF, cover: Bitmap?, title: String) {
        if (cover != null && cover.width > 0 && cover.height > 0) {
            // Centre crop, with smooth corners.
            val scale = maxOf(r.width() / cover.width, r.height() / cover.height)
            val m = Matrix()
            m.setScale(scale, scale)
            m.postTranslate(r.left + (r.width() - cover.width * scale) / 2, r.top + (r.height() - cover.height * scale) / 2)
            val p = Paint(Paint.ANTI_ALIAS_FLAG or Paint.FILTER_BITMAP_FLAG)
            p.shader = BitmapShader(cover, Shader.TileMode.CLAMP, Shader.TileMode.CLAMP).apply { setLocalMatrix(m) }
            c.drawRoundRect(r, d(9f), d(9f), p)
            return
        }
        c.drawRoundRect(r, d(9f), d(9f), Paint(Paint.ANTI_ALIAS_FLAG).apply { color = Color.argb(46, 255, 255, 255) })
        val p = text(17f, bold = true)
        p.textAlign = Paint.Align.CENTER
        c.drawText(title.take(1).uppercase(), r.centerX(), r.centerY() + d(6f), p)
    }

    /** Ring with the temperature in the middle; the load is the coloured part. */
    private fun gauge(c: Canvas, x: Float, y: Float, size: Float, label: String, load: Int?, temp: Int?) {
        val sw = size * 0.085f
        val r = RectF(x + sw, y + sw, x + size - sw, y + size - sw)
        val p = Paint(Paint.ANTI_ALIAS_FLAG).apply {
            style = Paint.Style.STROKE
            strokeCap = Paint.Cap.ROUND
            strokeWidth = sw
            color = Color.argb(40, 255, 255, 255)
        }
        c.drawArc(r, 135f, 270f, false, p)
        if (load != null && load > 0) {
            // Full load is normal while playing; only heat is worth a colour.
            p.color = if (temp != null && temp >= 75) heat(temp) else mixWhite(colors.accent, 0.38f)
            c.drawArc(r, 135f, 270f * load.coerceIn(0, 100) / 100f, false, p)
        }
        val value = when {
            temp != null -> "$temp°"
            load != null -> "$load%"
            else -> "–"
        }
        val big = text(1f, heat(temp), true).apply { textSize = size * 0.27f; textAlign = Paint.Align.CENTER }
        val small = text(1f, faint).apply { textSize = size * 0.155f; textAlign = Paint.Align.CENTER }
        c.drawText(value, x + size / 2, y + size * 0.57f, big)
        c.drawText(label, x + size / 2, y + size * 0.88f, small)
    }

    private fun mixWhite(col: Int, t: Float) = Color.rgb(
        (Color.red(col) * (1 - t) + 255 * t).toInt(), (Color.green(col) * (1 - t) + 255 * t).toInt(), (Color.blue(col) * (1 - t) + 255 * t).toInt(),
    )

    /** About 2 × 2 cells. */
    private fun narrow(c: Canvas, w: Float, h: Float, s: WidgetState) {
        val pad = d(13f)
        val y = pad + d(10f)
        VaultArt.logo(c, pad + d(10f), y, d(20f), colors.accent)
        c.drawCircle(pad + d(27f), y, d(4f), Paint(Paint.ANTI_ALIAS_FLAG).apply { color = statusColor(s.state) })
        refresh(c, w - pad - d(8f), y)
        val name = text(14f, bold = true)
        c.drawText(fit(s.pc, name, w - 2 * pad), pad, y + d(29f), name)
        val sub = text(12f, soft)
        c.drawText(fit(s.game ?: if (s.state == "online") s.note else s.statusText, sub, w - 2 * pad), pad, y + d(46f), sub)
        val room = h - (y + d(52f)) - pad
        val size = minOf(room, (w - 2 * pad - d(8f)) / 2)
        if (size >= d(34f)) {
            gauge(c, pad, h - pad - size + d(2f), size, "CPU", s.cpu, s.cpuTemp)
            gauge(c, pad + size + d(8f), h - pad - size + d(2f), size, "GPU", s.gpu, s.gpuTemp)
        } else if (room >= d(12f) && s.gpuTemp != null) {
            c.drawText("GPU ${s.gpuTemp}°", pad, h - pad, text(12f, heat(s.gpuTemp), true))
        }
    }

    /** One row of cells. */
    private fun strip(c: Canvas, w: Float, h: Float, s: WidgetState, wide: Boolean) {
        val pad = d(13f)
        val mid = h / 2
        VaultArt.logo(c, pad + d(12f), mid, d(24f), colors.accent)
        val x = pad + d(34f)
        val temps = text(13f, soft, true)
        val t = if (wide) listOfNotNull(s.cpuTemp?.let { "CPU $it°" }, s.gpuTemp?.let { "GPU $it°" }).joinToString("   ") else ""
        refresh(c, w - pad - d(8f), mid)
        val right = w - pad - d(26f) - if (t.isEmpty()) 0f else temps.measureText(t) + d(12f)
        if (t.isNotEmpty()) c.drawText(t, right + d(8f), mid + d(4.5f), temps)
        val name = text(14f, bold = true)
        val sub = text(11.5f, soft)
        c.drawText(fit(s.game ?: s.pc, name, right - x), x, mid - d(1.5f), name)
        c.drawCircle(x + d(3.5f), mid + d(10.5f), d(3.5f), Paint(Paint.ANTI_ALIAS_FLAG).apply { color = statusColor(s.state) })
        c.drawText(fit(if (s.game != null) s.pc else s.statusText, sub, right - x - d(12f)), x + d(12f), mid + d(14.5f), sub)
    }
}
