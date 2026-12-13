package com.gamevault.remote.ui

import android.content.Context
import android.content.res.ColorStateList
import android.graphics.Canvas
import android.graphics.Color
import android.graphics.Paint
import android.graphics.RectF
import android.graphics.Typeface
import android.graphics.drawable.GradientDrawable
import android.graphics.drawable.RippleDrawable
import android.text.InputType
import android.util.TypedValue
import android.view.Gravity
import android.view.View
import android.view.ViewGroup
import android.widget.EditText
import android.widget.FrameLayout
import android.widget.LinearLayout
import android.widget.Switch
import android.widget.TextView

/** GAMEVAULT colours (same as the desktop app's dark theme). */
object C {
    val bg = Color.parseColor("#101114")
    val bg2 = Color.parseColor("#17191E")
    val card = Color.parseColor("#1C1F25")
    val elevated = Color.parseColor("#222630")
    val line = Color.parseColor("#262A33")
    val fg = Color.parseColor("#F3F3F5")
    val fg2 = Color.parseColor("#A1A4AE")
    val muted = Color.parseColor("#707581")
    val accent = Color.parseColor("#8B6CFF")
    val accent2 = Color.parseColor("#B8A2FF")
    val success = Color.parseColor("#3ECF8E")
    val warning = Color.parseColor("#F5B547")
    val danger = Color.parseColor("#F2555A")
}

fun Context.dp(v: Number): Int = TypedValue.applyDimension(TypedValue.COMPLEX_UNIT_DIP, v.toFloat(), resources.displayMetrics).toInt()
fun View.dp(v: Number): Int = context.dp(v)

fun rounded(color: Int, radius: Float, stroke: Int? = null, strokeW: Int = 0) = GradientDrawable().apply {
    setColor(color)
    cornerRadius = radius
    if (stroke != null) setStroke(strokeW, stroke)
}

val MATCH = ViewGroup.LayoutParams.MATCH_PARENT
val WRAP = ViewGroup.LayoutParams.WRAP_CONTENT

fun lp(w: Int = MATCH, h: Int = WRAP, top: Int = 0, weight: Float = 0f) =
    LinearLayout.LayoutParams(w, h, weight).apply { topMargin = top }

fun Context.vbox(pad: Int = 0, block: LinearLayout.() -> Unit = {}) = LinearLayout(this).apply {
    orientation = LinearLayout.VERTICAL
    setPadding(dp(pad), dp(pad), dp(pad), dp(pad))
    block()
}

fun Context.hbox(block: LinearLayout.() -> Unit = {}) = LinearLayout(this).apply {
    orientation = LinearLayout.HORIZONTAL
    gravity = Gravity.CENTER_VERTICAL
    block()
}

fun Context.text(s: CharSequence, size: Float = 14f, color: Int = C.fg, bold: Boolean = false) = TextView(this).apply {
    text = s
    textSize = size
    setTextColor(color)
    if (bold) typeface = Typeface.create(Typeface.DEFAULT, Typeface.BOLD)
    setLineSpacing(0f, 1.15f)
}

fun Context.title(s: String) = text(s, 24f, C.fg, true)
fun Context.section(s: String) = text(s, 16f, C.fg, true).apply { setPadding(0, dp(18), 0, dp(8)) }
fun Context.hint(s: String) = text(s, 12.5f, C.muted)

fun Context.card(block: LinearLayout.() -> Unit) = vbox(14) {
    background = rounded(C.card, dp(16).toFloat(), C.line, dp(1))
    block()
}

enum class Style { PRIMARY, SECONDARY, DANGER, GHOST }

fun Context.button(label: String, style: Style = Style.SECONDARY, onClick: (View) -> Unit) = TextView(this).apply {
    text = label
    textSize = 14f
    gravity = Gravity.CENTER
    typeface = Typeface.create(Typeface.DEFAULT, Typeface.BOLD)
    minHeight = dp(44)
    setPadding(dp(16), dp(10), dp(16), dp(10))
    val (bgc, fgc, stroke) = when (style) {
        Style.PRIMARY -> Triple(C.accent, Color.WHITE, null)
        Style.SECONDARY -> Triple(C.elevated, C.fg, C.line)
        Style.DANGER -> Triple(Color.argb(40, 242, 85, 90), C.danger, Color.argb(90, 242, 85, 90))
        Style.GHOST -> Triple(Color.TRANSPARENT, C.fg2, null)
    }
    setTextColor(fgc)
    background = RippleDrawable(ColorStateList.valueOf(Color.argb(60, 255, 255, 255)), rounded(bgc, dp(12).toFloat(), stroke, dp(1)), null)
    isClickable = true
    isFocusable = true
    setOnClickListener { if (isEnabled) onClick(it) }
}

fun View.enabled(on: Boolean): View {
    isEnabled = on
    alpha = if (on) 1f else 0.45f
    return this
}

fun Context.input(hintText: String, singleLine: Boolean = true, type: Int = InputType.TYPE_CLASS_TEXT) = EditText(this).apply {
    hint = hintText
    setHintTextColor(C.muted)
    setTextColor(C.fg)
    textSize = 15f
    inputType = if (singleLine) type else type or InputType.TYPE_TEXT_FLAG_MULTI_LINE
    isSingleLine = singleLine
    background = rounded(C.bg2, dp(12).toFloat(), C.line, dp(1))
    setPadding(dp(14), dp(12), dp(14), dp(12))
}

/** One row with a label, an optional hint and a switch. */
fun Context.switchRow(label: String, hintText: String?, checked: Boolean, onChange: (Boolean) -> Unit) = hbox {
    setPadding(0, dp(8), 0, dp(8))
    addView(vbox {
        addView(text(label, 14.5f))
        if (hintText != null) addView(hint(hintText))
    }, lp(0, WRAP, weight = 1f))
    addView(Switch(context).apply {
        isChecked = checked
        thumbTintList = ColorStateList(arrayOf(intArrayOf(android.R.attr.state_checked), intArrayOf()), intArrayOf(Color.WHITE, C.fg2))
        trackTintList = ColorStateList(arrayOf(intArrayOf(android.R.attr.state_checked), intArrayOf()), intArrayOf(C.accent, C.elevated))
        setOnCheckedChangeListener { _, v -> onChange(v) }
    })
}

/** A row of choices, one selected (quality, fps …). */
fun Context.segmented(options: List<Pair<String, String>>, selected: String, onSelect: (String) -> Unit): LinearLayout {
    val row = hbox { background = rounded(C.bg2, dp(12).toFloat(), C.line, dp(1)); setPadding(dp(3), dp(3), dp(3), dp(3)) }
    var current = selected
    fun paint() {
        for (i in 0 until row.childCount) {
            val v = row.getChildAt(i) as TextView
            val on = v.tag == current
            v.setTextColor(if (on) C.fg else C.muted)
            v.background = if (on) rounded(C.elevated, dp(10).toFloat()) else null
        }
    }
    for ((id, label) in options) {
        row.addView(text(label, 13.5f, C.muted, true).apply {
            tag = id
            gravity = Gravity.CENTER
            setPadding(dp(8), dp(9), dp(8), dp(9))
            setOnClickListener {
                current = id
                paint()
                onSelect(id)
            }
        }, lp(0, WRAP, weight = 1f))
    }
    paint()
    return row
}

/** Thin progress bar (0..1; null = unknown). */
class Bar(ctx: Context, var color: Int = C.accent) : View(ctx) {
    var value: Float? = 0f
        set(v) { field = v; invalidate() }
    private val p = Paint(Paint.ANTI_ALIAS_FLAG)
    private val r = RectF()

    init { minimumHeight = ctx.dp(6) }

    override fun onDraw(canvas: Canvas) {
        val h = height.toFloat()
        p.color = C.bg2
        r.set(0f, 0f, width.toFloat(), h)
        canvas.drawRoundRect(r, h / 2, h / 2, p)
        val v = value ?: return
        p.color = color
        r.set(0f, 0f, width * v.coerceIn(0f, 1f), h)
        if (r.width() > 0) canvas.drawRoundRect(r, h / 2, h / 2, p)
    }
}

fun Context.bar(color: Int = C.accent) = Bar(this, color)

/** Small coloured dot (online/offline). */
fun Context.dot(color: Int, size: Int = 10) = View(this).apply {
    background = GradientDrawable().apply { shape = GradientDrawable.OVAL; setColor(color) }
    layoutParams = LinearLayout.LayoutParams(dp(size), dp(size))
}

fun Context.spacer(h: Int) = View(this).apply { layoutParams = LinearLayout.LayoutParams(1, dp(h)) }

fun Context.badge(s: String, color: Int) = text(s, 11.5f, color, true).apply {
    setPadding(dp(8), dp(3), dp(8), dp(3))
    background = rounded(Color.argb(36, Color.red(color), Color.green(color), Color.blue(color)), dp(8).toFloat())
}

fun Context.frame(block: FrameLayout.() -> Unit) = FrameLayout(this).apply(block)

fun formatBytes(b: Long?): String {
    if (b == null) return "–"
    val units = listOf("B", "KB", "MB", "GB", "TB")
    var v = b.toDouble()
    var i = 0
    while (v >= 1024 && i < units.size - 1) { v /= 1024; i++ }
    return if (i == 0) "$b B" else String.format(java.util.Locale.getDefault(), if (v < 10) "%.1f %s" else "%.0f %s", v, units[i])
}

fun formatDuration(secs: Long): String {
    val d = secs / 86400
    val h = (secs % 86400) / 3600
    val m = (secs % 3600) / 60
    return when {
        d > 0 -> "${d}d ${h}h"
        h > 0 -> "${h}h ${m}min"
        else -> "${m}min"
    }
}

// ----- Gaming look: icons, rings, hero cards, tiles ---------------------------------

fun Context.icon(ic: Ic, color: Int = C.fg, size: Int = 22) = android.widget.ImageView(this).apply {
    setImageDrawable(IconDrawable(ic, color, dp(size)))
    layoutParams = LinearLayout.LayoutParams(dp(size), dp(size))
}

/** Icon inside a soft coloured circle. */
fun Context.iconBubble(ic: Ic, color: Int, size: Int = 44) = FrameLayout(this).apply {
    background = GradientDrawable().apply { shape = GradientDrawable.OVAL; setColor(Color.argb(46, Color.red(color), Color.green(color), Color.blue(color))) }
    addView(icon(ic, color, size / 2), FrameLayout.LayoutParams(dp(size / 2), dp(size / 2), Gravity.CENTER))
    layoutParams = LinearLayout.LayoutParams(dp(size), dp(size))
}

fun gradient(vararg colors: Int, radius: Float, orientation: GradientDrawable.Orientation = GradientDrawable.Orientation.TL_BR) =
    GradientDrawable(orientation, colors).apply { cornerRadius = radius }

/** Circular gauge (0..100) with value and label – used for CPU/GPU/RAM. */
class RingView(ctx: Context, private val label: String) : View(ctx) {
    private val track = Paint(Paint.ANTI_ALIAS_FLAG).apply { style = Paint.Style.STROKE; strokeCap = Paint.Cap.ROUND; color = Color.argb(40, 255, 255, 255) }
    private val arc = Paint(Paint.ANTI_ALIAS_FLAG).apply { style = Paint.Style.STROKE; strokeCap = Paint.Cap.ROUND }
    private val big = Paint(Paint.ANTI_ALIAS_FLAG).apply { color = Color.WHITE; textAlign = Paint.Align.CENTER; typeface = Typeface.create(Typeface.DEFAULT, Typeface.BOLD) }
    private val small = Paint(Paint.ANTI_ALIAS_FLAG).apply { color = Color.argb(190, 255, 255, 255); textAlign = Paint.Align.CENTER }
    private val oval = RectF()
    private var shown = 0f
    private var target: Float? = null
    var text: String? = null

    fun set(value: Double?, overrideText: String? = null) {
        target = value?.toFloat()?.coerceIn(0f, 100f)
        text = overrideText
        arc.color = when {
            value == null -> C.muted
            value >= 90 -> C.danger
            value >= 75 -> C.warning
            else -> C.accent2
        }
        invalidate()
    }

    override fun onMeasure(w: Int, h: Int) {
        val size = MeasureSpec.getSize(w).coerceAtMost(context.dp(96))
        setMeasuredDimension(size, size)
    }

    override fun onDraw(canvas: Canvas) {
        val sw = width * 0.09f
        track.strokeWidth = sw
        arc.strokeWidth = sw
        oval.set(sw, sw, width - sw, height - sw)
        canvas.drawArc(oval, 135f, 270f, false, track)
        val t = target
        if (t != null) {
            // Smooth movement towards the new value.
            shown += (t - shown) * 0.25f
            if (kotlin.math.abs(t - shown) > 0.3f) postInvalidateOnAnimation() else shown = t
            canvas.drawArc(oval, 135f, 270f * shown / 100f, false, arc)
        }
        big.textSize = width * 0.22f
        small.textSize = width * 0.12f
        val value = text ?: t?.let { "${it.toInt()}%" } ?: "–"
        canvas.drawText(value, width / 2f, height / 2f + big.textSize * 0.32f, big)
        canvas.drawText(label, width / 2f, height * 0.86f, small)
    }
}

/** Image with a fixed 2:3 (cover) shape and rounded corners. */
class CoverView(ctx: Context) : android.widget.ImageView(ctx) {
    init {
        scaleType = ScaleType.CENTER_CROP
        clipToOutline = true
        background = rounded(C.elevated, ctx.dp(14).toFloat())
    }

    override fun onMeasure(w: Int, h: Int) {
        val width = MeasureSpec.getSize(w)
        setMeasuredDimension(width, width * 3 / 2)
    }
}

/** Placeholder cover: gradient with the game's initials. */
fun placeholderCover(title: String, radius: Float): android.graphics.drawable.Drawable {
    val hue = (title.hashCode() and 0x7fffffff) % 360
    val a = Color.HSVToColor(floatArrayOf(hue.toFloat(), 0.55f, 0.55f))
    val b = Color.HSVToColor(floatArrayOf(((hue + 40) % 360).toFloat(), 0.6f, 0.25f))
    val bg = gradient(a, b, radius = radius)
    val initials = title.split(' ', ':', '-').filter { it.isNotBlank() }.take(2).joinToString("") { it.take(1).uppercase() }
    return object : android.graphics.drawable.LayerDrawable(arrayOf(bg)) {
        private val tp = Paint(Paint.ANTI_ALIAS_FLAG).apply { color = Color.argb(220, 255, 255, 255); textAlign = Paint.Align.CENTER; typeface = Typeface.create(Typeface.DEFAULT, Typeface.BOLD) }
        override fun draw(canvas: Canvas) {
            super.draw(canvas)
            tp.textSize = bounds.width() * 0.3f
            canvas.drawText(initials, bounds.exactCenterX(), bounds.exactCenterY() + tp.textSize * 0.35f, tp)
        }
    }
}

/** Round, pressable action tile with icon and label (Home screen). */
fun Context.tile(ic: Ic, label: String, color: Int, onClick: () -> Unit) = vbox {
    gravity = Gravity.CENTER_HORIZONTAL
    setPadding(dp(6), dp(14), dp(6), dp(12))
    background = RippleDrawable(ColorStateList.valueOf(Color.argb(50, 255, 255, 255)), rounded(C.card, dp(20).toFloat(), C.line, dp(1)), null)
    isClickable = true
    setOnClickListener { onClick() }
    addView(iconBubble(ic, color, 44))
    addView(text(label, 12f, C.fg2, true).apply { gravity = Gravity.CENTER; maxLines = 2 }, lp(top = dp(8)))
}

/** Small rounded label with a dot (status). */
fun Context.statusPill(textValue: String, color: Int) = hbox {
    setPadding(dp(10), dp(5), dp(12), dp(5))
    background = rounded(Color.argb(38, Color.red(color), Color.green(color), Color.blue(color)), dp(20).toFloat())
    addView(dot(color, 8))
    addView(text(textValue, 12f, color, true).apply { setPadding(dp(6), 0, 0, 0) })
}

/** A plain settings row with an icon on the left (More screen). */
fun Context.iconRow(ic: Ic, title: String, sub: String?, color: Int = C.accent2, trailing: View? = null, onClick: (() -> Unit)? = null) = hbox {
    setPadding(dp(4), dp(10), dp(4), dp(10))
    if (onClick != null) {
        background = RippleDrawable(ColorStateList.valueOf(Color.argb(40, 255, 255, 255)), null, rounded(Color.WHITE, dp(12).toFloat()))
        isClickable = true
        setOnClickListener { onClick() }
    }
    addView(iconBubble(ic, color, 38))
    addView(vbox {
        setPadding(dp(12), 0, dp(8), 0)
        addView(text(title, 14.5f, C.fg, true))
        if (sub != null) addView(hint(sub))
    }, lp(0, WRAP, weight = 1f))
    if (trailing != null) addView(trailing)
}

fun View.fadeIn() {
    alpha = 0f
    translationY = dp(10).toFloat()
    animate().alpha(1f).translationY(0f).setDuration(180).start()
}
