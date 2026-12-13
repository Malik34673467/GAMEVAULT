package com.gamevault.remote.ui

import android.graphics.Canvas
import android.graphics.ColorFilter
import android.graphics.Paint
import android.graphics.Path
import android.graphics.PixelFormat
import android.graphics.RectF
import android.graphics.drawable.Drawable

/** Line icons drawn in code (24 × 24 grid), so the app needs no image files. */
enum class Ic { HOME, GAMEPAD, DOWNLOAD, SCREEN, MORE, POWER, RESTART, CLIPBOARD, PLAY, PAUSE, CLOSE, BELL, SEARCH, SEND, CHECK, PHONE, WIFI, VOLUME, MUTE, STAR, LINK, TRASH, BOLT }

class IconDrawable(private val ic: Ic, color: Int, private val sizePx: Int) : Drawable() {
    private val stroke = Paint(Paint.ANTI_ALIAS_FLAG).apply {
        style = Paint.Style.STROKE
        strokeCap = Paint.Cap.ROUND
        strokeJoin = Paint.Join.ROUND
        this.color = color
    }
    private val fill = Paint(Paint.ANTI_ALIAS_FLAG).apply {
        style = Paint.Style.FILL
        this.color = color
    }
    private val p = Path()
    private val r = RectF()

    fun setColor(c: Int) {
        stroke.color = c
        fill.color = c
        invalidateSelf()
    }

    override fun getIntrinsicWidth() = sizePx
    override fun getIntrinsicHeight() = sizePx

    override fun draw(c: Canvas) {
        val b = bounds
        val s = minOf(b.width(), b.height()) / 24f
        c.save()
        c.translate(b.left + (b.width() - 24 * s) / 2, b.top + (b.height() - 24 * s) / 2)
        c.scale(s, s)
        stroke.strokeWidth = 2f
        p.reset()
        when (ic) {
            Ic.HOME -> {
                p.moveTo(3f, 11f); p.lineTo(12f, 3.5f); p.lineTo(21f, 11f)
                p.moveTo(5.5f, 9.5f); p.lineTo(5.5f, 20f); p.lineTo(18.5f, 20f); p.lineTo(18.5f, 9.5f)
                p.moveTo(10f, 20f); p.lineTo(10f, 14.5f); p.lineTo(14f, 14.5f); p.lineTo(14f, 20f)
                c.drawPath(p, stroke)
            }
            Ic.GAMEPAD -> {
                r.set(2.5f, 7f, 21.5f, 18f); c.drawRoundRect(r, 5.5f, 5.5f, stroke)
                p.moveTo(7.5f, 10.5f); p.lineTo(7.5f, 14.5f); p.moveTo(5.5f, 12.5f); p.lineTo(9.5f, 12.5f)
                c.drawPath(p, stroke)
                c.drawCircle(15.5f, 11f, 1.3f, fill)
                c.drawCircle(18f, 13.8f, 1.3f, fill)
            }
            Ic.DOWNLOAD -> {
                p.moveTo(12f, 4f); p.lineTo(12f, 15f)
                p.moveTo(7f, 10.5f); p.lineTo(12f, 15.5f); p.lineTo(17f, 10.5f)
                p.moveTo(5f, 20f); p.lineTo(19f, 20f)
                c.drawPath(p, stroke)
            }
            Ic.SCREEN -> {
                r.set(3f, 4.5f, 21f, 16f); c.drawRoundRect(r, 2.5f, 2.5f, stroke)
                p.moveTo(12f, 16f); p.lineTo(12f, 20f); p.moveTo(8.5f, 20f); p.lineTo(15.5f, 20f)
                c.drawPath(p, stroke)
                c.drawCircle(12f, 10.25f, 2f, fill)
            }
            Ic.MORE -> {
                c.drawCircle(5.5f, 12f, 1.8f, fill); c.drawCircle(12f, 12f, 1.8f, fill); c.drawCircle(18.5f, 12f, 1.8f, fill)
            }
            Ic.POWER -> {
                r.set(5f, 5.5f, 19f, 19.5f); c.drawArc(r, 300f, 300f, false, stroke)
                p.moveTo(12f, 3f); p.lineTo(12f, 11.5f); c.drawPath(p, stroke)
            }
            Ic.RESTART -> {
                r.set(5f, 5f, 19f, 19f); c.drawArc(r, 345f, 285f, false, stroke)
                // Arrow head at the start of the arc, pointing back along it.
                p.moveTo(15.9f, 6.6f); p.lineTo(21.4f, 4.6f); p.lineTo(20.2f, 10.4f); p.close(); c.drawPath(p, fill)
            }
            Ic.CLIPBOARD -> {
                r.set(5.5f, 5f, 18.5f, 21f); c.drawRoundRect(r, 2.5f, 2.5f, stroke)
                r.set(9f, 3f, 15f, 7f); c.drawRoundRect(r, 1.2f, 1.2f, stroke)
                p.moveTo(9f, 12f); p.lineTo(15f, 12f); p.moveTo(9f, 16f); p.lineTo(13f, 16f); c.drawPath(p, stroke)
            }
            Ic.PLAY -> {
                p.moveTo(8f, 5f); p.lineTo(19f, 12f); p.lineTo(8f, 19f); p.close(); c.drawPath(p, fill)
            }
            Ic.PAUSE -> {
                r.set(6.5f, 5f, 10f, 19f); c.drawRoundRect(r, 1f, 1f, fill)
                r.set(14f, 5f, 17.5f, 19f); c.drawRoundRect(r, 1f, 1f, fill)
            }
            Ic.CLOSE -> {
                p.moveTo(6f, 6f); p.lineTo(18f, 18f); p.moveTo(18f, 6f); p.lineTo(6f, 18f); c.drawPath(p, stroke)
            }
            Ic.BELL -> {
                p.moveTo(6f, 16.5f); p.lineTo(6f, 11f)
                r.set(6f, 5f, 18f, 17f); p.arcTo(r, 180f, 180f, false)
                p.lineTo(18f, 16.5f); p.lineTo(19.5f, 18f); p.lineTo(4.5f, 18f); p.close()
                p.moveTo(10f, 21f); p.lineTo(14f, 21f)
                c.drawPath(p, stroke)
            }
            Ic.SEARCH -> {
                c.drawCircle(10.5f, 10.5f, 6f, stroke)
                p.moveTo(15f, 15f); p.lineTo(20f, 20f); c.drawPath(p, stroke)
            }
            Ic.SEND -> {
                p.moveTo(3.5f, 11.5f); p.lineTo(20.5f, 3.5f); p.lineTo(14f, 20.5f); p.lineTo(11f, 13f); p.close()
                p.moveTo(11f, 13f); p.lineTo(20.5f, 3.5f)
                c.drawPath(p, stroke)
            }
            Ic.CHECK -> {
                p.moveTo(5f, 12.5f); p.lineTo(10f, 17.5f); p.lineTo(19f, 7f); c.drawPath(p, stroke)
            }
            Ic.PHONE -> {
                r.set(7f, 2.5f, 17f, 21.5f); c.drawRoundRect(r, 2.5f, 2.5f, stroke)
                p.moveTo(11f, 18.5f); p.lineTo(13f, 18.5f); c.drawPath(p, stroke)
            }
            Ic.WIFI -> {
                r.set(2f, 6f, 22f, 26f); c.drawArc(r, 225f, 90f, false, stroke)
                r.set(5.5f, 9.5f, 18.5f, 22.5f); c.drawArc(r, 225f, 90f, false, stroke)
                c.drawCircle(12f, 18.5f, 1.6f, fill)
            }
            Ic.VOLUME, Ic.MUTE -> {
                p.moveTo(4f, 9.5f); p.lineTo(7.5f, 9.5f); p.lineTo(12f, 5.5f); p.lineTo(12f, 18.5f); p.lineTo(7.5f, 14.5f); p.lineTo(4f, 14.5f); p.close()
                c.drawPath(p, stroke)
                p.reset()
                if (ic == Ic.VOLUME) {
                    r.set(11f, 8f, 19f, 16f); c.drawArc(r, -50f, 100f, false, stroke)
                } else {
                    p.moveTo(15.5f, 9.5f); p.lineTo(20.5f, 14.5f); p.moveTo(20.5f, 9.5f); p.lineTo(15.5f, 14.5f); c.drawPath(p, stroke)
                }
            }
            Ic.STAR -> {
                for (i in 0 until 10) {
                    val a = Math.toRadians((-90 + i * 36).toDouble())
                    val rad = if (i % 2 == 0) 9f else 4f
                    val x = 12f + (rad * Math.cos(a)).toFloat()
                    val y = 12.5f + (rad * Math.sin(a)).toFloat()
                    if (i == 0) p.moveTo(x, y) else p.lineTo(x, y)
                }
                p.close(); c.drawPath(p, fill)
            }
            Ic.LINK -> {
                r.set(3f, 8f, 13f, 16f); c.drawRoundRect(r, 4f, 4f, stroke)
                r.set(11f, 8f, 21f, 16f); c.drawRoundRect(r, 4f, 4f, stroke)
            }
            Ic.TRASH -> {
                p.moveTo(4f, 7f); p.lineTo(20f, 7f); p.moveTo(9.5f, 7f); p.lineTo(10f, 4f); p.lineTo(14f, 4f); p.lineTo(14.5f, 7f)
                p.moveTo(6f, 7f); p.lineTo(7f, 20f); p.lineTo(17f, 20f); p.lineTo(18f, 7f)
                c.drawPath(p, stroke)
            }
            Ic.BOLT -> {
                p.moveTo(13f, 2.5f); p.lineTo(5.5f, 13.5f); p.lineTo(11.5f, 13.5f); p.lineTo(10.5f, 21.5f); p.lineTo(18.5f, 10f); p.lineTo(12.5f, 10f); p.close()
                c.drawPath(p, fill)
            }
        }
        c.restore()
    }

    override fun setAlpha(alpha: Int) {
        stroke.alpha = alpha
        fill.alpha = alpha
    }

    override fun setColorFilter(cf: ColorFilter?) {
        stroke.colorFilter = cf
        fill.colorFilter = cf
    }

    @Deprecated("Deprecated in Java")
    override fun getOpacity() = PixelFormat.TRANSLUCENT
}
