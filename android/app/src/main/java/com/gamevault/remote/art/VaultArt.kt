package com.gamevault.remote.art

import android.graphics.Canvas
import android.graphics.Color
import android.graphics.LinearGradient
import android.graphics.Paint
import android.graphics.Path
import android.graphics.RadialGradient
import android.graphics.RectF
import android.graphics.Shader
import android.graphics.SweepGradient

/** The GAMEVAULT vault door, drawn in code – the same door as on the PC. */
object VaultArt {
    private fun mix(a: Int, b: Int, t: Float): Int {
        val u = 1 - t
        return Color.rgb(
            (Color.red(a) * u + Color.red(b) * t).toInt(),
            (Color.green(a) * u + Color.green(b) * t).toInt(),
            (Color.blue(a) * u + Color.blue(b) * t).toInt(),
        )
    }

    private fun fill(color: Int = Color.BLACK) = Paint(Paint.ANTI_ALIAS_FLAG).apply { this.color = color }
    private fun line(color: Int, width: Float) = Paint(Paint.ANTI_ALIAS_FLAG).apply {
        style = Paint.Style.STROKE
        strokeCap = Paint.Cap.ROUND
        this.color = color
        strokeWidth = width
    }

    /** Steel wall. [hole]: radius of the round opening in the middle, 0 = closed wall. */
    fun wall(c: Canvas, w: Float, h: Float, hole: Float) {
        c.save()
        if (hole > 0) {
            val p = Path()
            p.fillType = Path.FillType.EVEN_ODD
            p.addRect(0f, 0f, w, h, Path.Direction.CW)
            p.addCircle(w / 2, h / 2, hole, Path.Direction.CW)
            c.clipPath(p)
        }
        val base = fill()
        base.shader = LinearGradient(0f, 0f, 0f, h, intArrayOf(Color.rgb(27, 29, 36), Color.rgb(13, 14, 18), Color.rgb(9, 10, 13)), floatArrayOf(0f, 0.7f, 1f), Shader.TileMode.CLAMP)
        c.drawRect(0f, 0f, w, h, base)
        val glow = fill()
        glow.shader = RadialGradient(w / 2, h * 0.42f, maxOf(w, h) * 0.55f, Color.argb(24, 255, 255, 255), Color.TRANSPARENT, Shader.TileMode.CLAMP)
        c.drawRect(0f, 0f, w, h, glow)
        // Panels.
        val step = minOf(w, h) / 2.5f
        val dark = line(Color.argb(120, 0, 0, 0), 2f)
        val light = line(Color.argb(12, 255, 255, 255), 1.5f)
        var x = w / 2 % step
        while (x < w) { c.drawLine(x, 0f, x, h, dark); c.drawLine(x + 2, 0f, x + 2, h, light); x += step }
        var y = h / 2 % step
        while (y < h) { c.drawLine(0f, y, w, y, dark); c.drawLine(0f, y + 2, w, y + 2, light); y += step }
        c.restore()
    }

    /** Metal ring around the opening. */
    fun frame(c: Canvas, cx: Float, cy: Float, r: Float) {
        val w = r * 0.125f
        val p = line(Color.BLACK, w)
        p.shader = SweepGradient(cx, cy, intArrayOf(
            Color.rgb(74, 78, 91), Color.rgb(35, 38, 46), Color.rgb(62, 66, 78), Color.rgb(28, 30, 37),
            Color.rgb(77, 81, 95), Color.rgb(32, 34, 42), Color.rgb(60, 64, 76), Color.rgb(30, 32, 39), Color.rgb(74, 78, 91),
        ), null)
        c.drawCircle(cx, cy, r + w / 2, p)
        c.drawCircle(cx, cy, r + w, line(Color.argb(140, 0, 0, 0), 2f))
        c.drawCircle(cx, cy, r + w * 0.96f, line(Color.argb(30, 255, 255, 255), 1.5f))
    }

    /** Light that falls out of the open vault. */
    fun light(c: Canvas, cx: Float, cy: Float, r: Float, accent: Int) {
        val p = fill()
        p.shader = RadialGradient(cx, cy, r, intArrayOf(Color.WHITE, mix(accent, Color.WHITE, 0.3f), mix(accent, Color.rgb(11, 12, 16), 0.35f), Color.rgb(11, 12, 16)), floatArrayOf(0f, 0.34f, 0.74f, 1f), Shader.TileMode.CLAMP)
        c.drawCircle(cx, cy, r, p)
    }

    /**
     * The door itself in a square of [size]. [wheel]: turn of the wheel in degrees,
     * [bolts]: 1 = locked, 0 = drawn in, [progress]: 0–1 fills the coloured ring (null = full).
     */
    fun door(c: Canvas, size: Float, accent: Int, wheel: Float = 0f, bolts: Float = 1f, progress: Float? = null) {
        val k = size / 600f
        c.save()
        c.scale(k, k)
        val m = 300f
        val light = mix(accent, Color.WHITE, 0.42f)
        val deep = mix(accent, Color.BLACK, 0.14f)
        val r = RectF()
        // Bolts first: they reach out from behind the plate.
        val bolt = fill(Color.rgb(195, 199, 211))
        for (i in 0 until 8) {
            c.save()
            c.rotate(i * 45f, m, m)
            r.set(283f, 40f - 60f * bolts, 317f, 92f - 60f * bolts)
            c.drawRoundRect(r, 8f, 8f, bolt)
            c.restore()
        }
        val plate = fill()
        plate.shader = SweepGradient(m, m, intArrayOf(
            Color.rgb(52, 56, 69), Color.rgb(32, 35, 43), Color.rgb(58, 62, 75), Color.rgb(29, 32, 39), Color.rgb(52, 56, 69),
            Color.rgb(31, 34, 41), Color.rgb(59, 63, 76), Color.rgb(28, 31, 38), Color.rgb(54, 58, 71), Color.rgb(32, 35, 43), Color.rgb(52, 56, 69),
        ), null)
        c.drawCircle(m, m, 298f, plate)
        val shade = fill()
        shade.shader = RadialGradient(m, m, 298f, intArrayOf(Color.TRANSPARENT, Color.TRANSPARENT, Color.argb(150, 0, 0, 0)), floatArrayOf(0f, 0.78f, 1f), Shader.TileMode.CLAMP)
        c.drawCircle(m, m, 298f, shade)
        val shine = fill()
        shine.shader = RadialGradient(228f, 168f, 260f, Color.argb(42, 255, 255, 255), Color.TRANSPARENT, Shader.TileMode.CLAMP)
        c.drawCircle(m, m, 298f, shine)
        c.drawCircle(m, m, 298f, line(Color.rgb(12, 13, 17), 4f))
        c.drawCircle(m, m, 256f, line(Color.argb(115, 0, 0, 0), 3f))
        c.drawCircle(m, m, 253f, line(Color.argb(26, 255, 255, 255), 2f))
        val rivetDark = fill(Color.rgb(20, 22, 27))
        val rivet = fill(Color.rgb(110, 115, 131))
        val rivetShine = fill(Color.rgb(201, 205, 217))
        for (i in 0 until 24) {
            c.save()
            c.rotate(i * 15f + 7.5f, m, m)
            c.drawCircle(300f, 24f, 7.5f, rivetDark)
            c.drawCircle(300f, 22.6f, 6f, rivet)
            c.drawCircle(298.4f, 20.8f, 2f, rivetShine)
            c.restore()
        }
        // Dial with the coloured ring.
        val inner = fill()
        inner.shader = RadialGradient(270f, 240f, 230f, Color.rgb(44, 42, 58), Color.rgb(20, 20, 27), Shader.TileMode.CLAMP)
        c.drawCircle(m, m, 205f, inner)
        c.drawCircle(m, m, 205f, line(Color.argb(128, 0, 0, 0), 40f))
        c.drawCircle(m, m, 205f, line(mix(accent, Color.rgb(22, 23, 29), 0.76f), 26f))
        val ring = line(accent, 26f)
        ring.shader = LinearGradient(95f, 95f, 505f, 505f, light, deep, Shader.TileMode.CLAMP)
        val part = (progress ?: 1f).coerceIn(0f, 1f)
        if (part >= 0.999f) c.drawCircle(m, m, 205f, ring)
        else if (part > 0.002f) { r.set(95f, 95f, 505f, 505f); c.drawArc(r, -90f, 360f * part, false, ring) }
        for (i in 0 until 60) {
            val big = i % 5 == 0
            c.save()
            c.rotate(i * 6f, m, m)
            c.drawLine(300f, 126f, 300f, if (big) 142f else 134f, line(if (big) Color.rgb(165, 169, 184) else Color.rgb(86, 90, 104), if (big) 3f else 2f))
            c.restore()
        }
        // Wheel.
        c.save()
        c.rotate(wheel, m, m)
        val steel = line(Color.WHITE, 26f)
        steel.shader = LinearGradient(200f, 180f, 400f, 420f, Color.WHITE, Color.rgb(180, 184, 198), Shader.TileMode.CLAMP)
        val shadow = line(Color.argb(100, 0, 0, 0), 30f)
        for ((x, y) in SPOKES) c.drawLine(m + 5, m + 9, x + 5, y + 9, shadow)
        for ((x, y) in SPOKES) c.drawLine(m, m, x, y, steel)
        val knob = fill(Color.rgb(245, 246, 250))
        for ((x, y) in SPOKES) { c.drawCircle(x, y, 23f, knob); c.drawCircle(x, y, 23f, line(Color.rgb(141, 146, 163), 2f)) }
        c.restore()
        val hub = fill()
        hub.shader = LinearGradient(254f, 254f, 346f, 346f, light, deep, Shader.TileMode.CLAMP)
        c.drawCircle(m, m, 46f, hub)
        c.drawCircle(m, m, 46f, line(Color.rgb(245, 246, 250), 10f))
        c.drawCircle(288f, 286f, 12f, fill(Color.argb(90, 255, 255, 255)))
        c.restore()
    }

    /** The small logo: ring, three spokes, hub. */
    fun logo(c: Canvas, cx: Float, cy: Float, size: Float, accent: Int, spokes: Int = Color.WHITE) {
        val k = size / 100f
        c.save()
        c.translate(cx - size / 2, cy - size / 2)
        c.scale(k, k)
        val ring = line(accent, 9f)
        ring.shader = LinearGradient(8f, 8f, 92f, 92f, mix(accent, Color.WHITE, 0.4f), mix(accent, Color.BLACK, 0.12f), Shader.TileMode.CLAMP)
        c.drawCircle(50f, 50f, 43f, ring)
        val s = line(spokes, 8f)
        c.drawLine(50f, 50f, 50f, 25f, s)
        c.drawLine(50f, 50f, 71.7f, 62.5f, s)
        c.drawLine(50f, 50f, 28.3f, 62.5f, s)
        c.drawCircle(50f, 50f, 10f, fill(accent))
        c.drawCircle(50f, 50f, 10f, line(spokes, 3f))
        c.restore()
    }

    private val SPOKES = listOf(300f to 180f, 404f to 360f, 196f to 360f)
}
