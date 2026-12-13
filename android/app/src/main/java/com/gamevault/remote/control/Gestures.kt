package com.gamevault.remote.control

import com.gamevault.remote.net.asList
import com.gamevault.remote.net.dbl
import com.gamevault.remote.net.long
import com.gamevault.remote.net.str

/**
 * Turns an input event from the PC (coordinates 0..1 of the shared picture) into finger
 * strokes in screen pixels. No Android classes – tested on a JVM.
 */
object Gestures {
    data class Point(val x: Float, val y: Float)
    /** One finger: its path, when it starts and how long it moves (ms). */
    data class Stroke(val points: List<Point>, val startMs: Long, val durationMs: Long)

    sealed class Action {
        data class Touch(val strokes: List<Stroke>) : Action()
        data class Key(val key: String) : Action()
        data class Text(val text: String) : Action()
    }

    const val MAX_DURATION = 10_000L
    private val KEYS = setOf("back", "home", "recents", "notifications", "enter", "backspace")

    private fun px(v: Double?, size: Int) = ((v ?: 0.5).coerceIn(0.0, 1.0) * (size - 1)).toFloat()

    fun plan(e: Map<String, Any?>, w: Int, h: Int): Action? {
        if (w <= 0 || h <= 0) return null
        val p = Point(px(e.dbl("x"), w), px(e.dbl("y"), h))
        return when (e.str("type")) {
            "tap" -> Action.Touch(listOf(Stroke(listOf(p), 0, 40)))
            "long" -> Action.Touch(listOf(Stroke(listOf(p), 0, (e.long("ms") ?: 700).coerceIn(500, 3000))))
            "swipe" -> {
                val pts = e["points"].asList().mapNotNull { q ->
                    val a = q.asList()
                    if (a.size < 3) null else Triple(px((a[0] as? Number)?.toDouble(), w), px((a[1] as? Number)?.toDouble(), h), (a[2] as? Number)?.toLong() ?: 0L)
                }
                if (pts.size < 2) return null
                // Keep the shape, at most 60 points (Android draws a smooth path through them).
                val step = maxOf(1, (pts.size + 59) / 60)
                val kept = pts.filterIndexed { i, _ -> i % step == 0 || i == pts.size - 1 }
                val dur = (kept.last().third - kept.first().third).coerceIn(60, MAX_DURATION)
                Action.Touch(listOf(Stroke(kept.map { Point(it.first, it.second) }, 0, dur)))
            }
            "scroll" -> {
                // Mouse wheel: the finger moves against the scroll direction.
                val dy = (e.dbl("dy") ?: 0.0).coerceIn(-3.0, 3.0)
                if (dy == 0.0) return null
                val dist = (h * 0.18 * kotlin.math.abs(dy)).toFloat().coerceAtMost(h * 0.45f)
                val sign = if (dy > 0) -1 else 1
                val end = Point(p.x, (p.y + sign * dist).coerceIn(1f, h - 2f))
                Action.Touch(listOf(Stroke(listOf(p, end), 0, 140)))
            }
            "pinch" -> {
                // Two fingers move apart (zoom in) or together (zoom out) around the pointer.
                val scale = (e.dbl("scale") ?: 1.0).coerceIn(0.3, 3.0)
                if (scale == 1.0) return null
                val r0 = minOf(w, h) * 0.12f
                val r1 = (r0 * scale).toFloat().coerceIn(8f, minOf(w, h) * 0.45f)
                fun at(r: Float, dir: Int) = Point((p.x + dir * r).coerceIn(1f, w - 2f), p.y)
                Action.Touch(listOf(
                    Stroke(listOf(at(r0, -1), at(r1, -1)), 0, 250),
                    Stroke(listOf(at(r0, 1), at(r1, 1)), 0, 250),
                ))
            }
            "key" -> e.str("key")?.takeIf { it in KEYS }?.let { Action.Key(it) }
            "text" -> e.str("text")?.take(500)?.takeIf { it.isNotEmpty() }?.let { Action.Text(it) }
            else -> null
        }
    }

    /** New text of an input field after typing `typed` (backspace removes the last character). */
    fun applyText(current: String, typed: String): String = current + typed

    fun backspace(current: String): String {
        if (current.isEmpty()) return current
        // Do not split a surrogate pair (emoji).
        val cut = if (current.length >= 2 && Character.isSurrogatePair(current[current.length - 2], current[current.length - 1])) 2 else 1
        return current.substring(0, current.length - cut)
    }
}
