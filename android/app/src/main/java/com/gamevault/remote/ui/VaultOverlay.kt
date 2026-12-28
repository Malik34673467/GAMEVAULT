package com.gamevault.remote.ui

import android.animation.Animator
import android.animation.AnimatorListenerAdapter
import android.animation.ObjectAnimator
import android.animation.ValueAnimator
import android.app.Activity
import android.content.Context
import android.graphics.Canvas
import android.graphics.Color
import android.view.Gravity
import android.view.HapticFeedbackConstants
import android.view.View
import android.view.ViewGroup
import android.view.animation.AccelerateDecelerateInterpolator
import android.view.animation.AccelerateInterpolator
import android.view.animation.DecelerateInterpolator
import android.view.animation.LinearInterpolator
import android.widget.FrameLayout
import android.widget.LinearLayout
import android.widget.TextView
import com.gamevault.remote.App
import com.gamevault.remote.MainActivity
import com.gamevault.remote.S
import com.gamevault.remote.Updater
import com.gamevault.remote.art.VaultArt
import com.gamevault.remote.net.Notes

/** May things move? The app's own switch and the phone's setting both count. */
fun motionOn(): Boolean = Theme.animations && ValueAnimator.areAnimatorsEnabled()

/** The vault door as a view: wheel, bolts and ring can move. */
class VaultDoorView(ctx: Context) : View(ctx) {
    var wheel = 0f
        set(v) { field = v; invalidate() }
    /** 1 = locked, 0 = drawn in. */
    var bolts = 1f
        set(v) { field = v; invalidate() }
    var progress: Float? = null
        set(v) { field = v; invalidate() }

    override fun onDraw(canvas: Canvas) = VaultArt.door(canvas, minOf(width, height).toFloat(), C.accent, wheel, bolts, progress)
}

/** Steel wall with a round hole and a metal frame; the hole is see-through. */
private class VaultWallView(ctx: Context, private val closed: Boolean) : View(ctx) {
    var hole = 0f
        set(v) { field = v; invalidate() }

    override fun onDraw(canvas: Canvas) {
        VaultArt.wall(canvas, width.toFloat(), height.toFloat(), if (closed) 0f else hole)
        if (!closed) VaultArt.frame(canvas, width / 2f, height / 2f, hole)
    }
}

private class VaultLightView(ctx: Context) : View(ctx) {
    override fun onDraw(canvas: Canvas) = VaultArt.light(canvas, width / 2f, height / 2f, minOf(width, height) / 2f, C.accent)
}

/**
 * Start animation: the wheel turns, the bolts go in, the door swings open and the camera
 * goes through into the app, which is already there behind it. A tap skips it.
 */
class VaultIntro private constructor(act: Activity, caption: String?) : FrameLayout(act) {
    private val stage = FrameLayout(act)
    private val wall = VaultWallView(act, closed = false)
    private val light = VaultLightView(act)
    private val door = VaultDoorView(act)
    private val title: TextView? = caption?.let { act.text(it, 21f, Color.WHITE, true).apply { gravity = Gravity.CENTER } }
    private val running = ArrayList<Animator>()
    private var over = false

    init {
        clipChildren = false
        stage.clipChildren = false
        stage.addView(light)
        stage.addView(wall, LayoutParams(MATCH, MATCH))
        stage.addView(door)
        addView(stage, LayoutParams(MATCH, MATCH))
        title?.let { addView(it, LayoutParams(MATCH, WRAP, Gravity.BOTTOM).apply { setMargins(dp(24), 0, dp(24), dp(110)) }) }
        isClickable = true
        importantForAccessibility = IMPORTANT_FOR_ACCESSIBILITY_NO_HIDE_DESCENDANTS
        setOnClickListener { finish() }
    }

    override fun onSizeChanged(w: Int, h: Int, oldw: Int, oldh: Int) {
        super.onSizeChanged(w, h, oldw, oldh)
        if (oldw != 0 || w == 0) return
        val size = (minOf(w * 0.72f, h * 0.5f)).toInt()
        wall.hole = size / 2f
        for (v in listOf(light, door)) v.layoutParams = LayoutParams(size, size, Gravity.CENTER)
        door.pivotX = 0f
        door.pivotY = size / 2f
        door.cameraDistance = size * 5f
        post { play() }
    }

    private fun run(a: ValueAnimator, delay: Long, ms: Long, ip: android.animation.TimeInterpolator) {
        a.startDelay = delay
        a.duration = ms
        a.interpolator = ip
        running.add(a)
        a.start()
    }

    private fun play() {
        if (over) return
        run(ObjectAnimator.ofFloat(door, "wheel", 0f, -26f, 360f), 90, 820, AccelerateDecelerateInterpolator())
        run(ObjectAnimator.ofFloat(door, "bolts", 1f, 0f).apply {
            addListener(object : AnimatorListenerAdapter() {
                override fun onAnimationStart(a: Animator) { performHapticFeedback(HapticFeedbackConstants.CLOCK_TICK) }
            })
        }, 900, 190, DecelerateInterpolator())
        // Enough time to read the greeting.
        val open = 1080L + if (title != null) 1300L else 0L
        run(ObjectAnimator.ofFloat(door, "rotationY", 0f, -87f), open, 640, AccelerateDecelerateInterpolator())
        run(ObjectAnimator.ofFloat(light, "alpha", 1f, 0f), open + 150, 520, DecelerateInterpolator())
        title?.let { run(ObjectAnimator.ofFloat(it, "alpha", 1f, 0f), open + 100, 240, LinearInterpolator()) }
        run(ObjectAnimator.ofFloat(stage, "scaleX", 1f, 4.4f), open + 400, 620, AccelerateInterpolator(1.4f))
        run(ObjectAnimator.ofFloat(stage, "scaleY", 1f, 4.4f), open + 400, 620, AccelerateInterpolator(1.4f))
        run(ObjectAnimator.ofFloat(stage, "alpha", 1f, 0f).apply {
            addListener(object : AnimatorListenerAdapter() {
                override fun onAnimationEnd(a: Animator) = remove()
            })
        }, open + 740, 280, LinearInterpolator())
    }

    /** Tap: straight into the app. */
    private fun finish() {
        if (over) return
        isClickable = false
        animate().alpha(0f).setDuration(150).withEndAction { remove() }.start()
    }

    private fun remove() {
        if (over) return
        over = true
        running.forEach { it.cancel() }
        (parent as? ViewGroup)?.let { p -> post { p.removeView(this) } }
    }

    companion object {
        private const val KEY = "lastVersion"

        /** Shows the door at a fresh start of the app; after an update it also says hello. */
        fun atStart(act: MainActivity) {
            val prefs = act.getSharedPreferences("gamevault", Context.MODE_PRIVATE)
            val now = Updater.currentVersion(act)
            val before = prefs.getString(KEY, null)
            if (before != now) prefs.edit().putString(KEY, now).apply()
            // The very first start has nothing to compare with.
            val updated = before != now && (before != null || App.instance.store.hasStoredPairing)
            if (!motionOn() || (!Theme.intro && !updated)) return
            show(act, if (updated) S.t("Willkommen in Version $now", "Welcome to version $now") else null)
        }

        fun show(act: Activity, caption: String? = null) {
            val root = act.window.decorView as? ViewGroup ?: return
            root.addView(VaultIntro(act, caption), LayoutParams(MATCH, MATCH))
        }
    }
}

/** Full-screen update: the vault fills up while the new version comes in. */
class UpdateOverlay private constructor(private val act: MainActivity) : FrameLayout(act) {
    private val door = VaultDoorView(act)
    private val percent = act.text("0 %", 44f, Color.WHITE, true)
    private val status = act.text("", 14.5f, Color.argb(190, 255, 255, 255))
    private val away: View
    private var spin: ObjectAnimator? = null
    private var fast = false
    private val rel = Updater.latest

    init {
        isClickable = true
        addView(VaultWallView(act, closed = true), LayoutParams(MATCH, MATCH))
        val size = (minOf(resources.displayMetrics.widthPixels * 0.6f, resources.displayMetrics.heightPixels * 0.32f)).toInt()
        val news = Notes.points(rel?.notes)
        away = act.button(S.t("Ausblenden", "Hide"), Style.GHOST) { hidden = Updater.phase; sync(act) }.apply { visibility = View.INVISIBLE }
        val column = act.vbox {
            gravity = Gravity.CENTER_HORIZONTAL
            setPadding(act.dp(28), act.dp(40), act.dp(28), act.dp(28))
            addView(View(context), LinearLayout.LayoutParams(1, 0, 1f))
            addView(door, LinearLayout.LayoutParams(size, size))
            addView(act.text(S.t("Version ${rel?.version ?: ""}", "Version ${rel?.version ?: ""}"), 18f, Color.WHITE, true).apply { gravity = Gravity.CENTER }, lp(top = act.dp(26)))
            addView(percent.apply { gravity = Gravity.CENTER }, lp(top = act.dp(2)))
            addView(status.apply { gravity = Gravity.CENTER }, lp(top = act.dp(2)))
            if (news.isNotEmpty()) addView(act.vbox(16) {
                background = rounded(Color.argb(20, 255, 255, 255), act.rad(20))
                addView(act.text(S.t("Das ist neu", "What is new"), 13f, Color.WHITE, true))
                for (n in news) addView(act.hbox {
                    gravity = Gravity.TOP
                    addView(act.dot(C.accent2, 6), LinearLayout.LayoutParams(act.dp(6), act.dp(6)).apply { topMargin = act.dp(8); rightMargin = act.dp(10) })
                    addView(act.text(n, 13.5f, Color.argb(210, 255, 255, 255)), lp(0, WRAP, weight = 1f))
                }, lp(top = act.dp(8)))
            }, lp(top = act.dp(26)))
            addView(View(context), LinearLayout.LayoutParams(1, 0, 1f))
            addView(away, LinearLayout.LayoutParams(WRAP, WRAP))
        }
        addView(column, LayoutParams(MATCH, MATCH))
        turn(false)
        refresh()
    }

    private fun turn(quick: Boolean) {
        if (!motionOn()) return
        val from = door.wheel % 360f
        spin?.cancel()
        spin = ObjectAnimator.ofFloat(door, "wheel", from, from + 360f).apply {
            duration = if (quick) 1500 else 4600
            interpolator = LinearInterpolator()
            repeatCount = ValueAnimator.INFINITE
            start()
        }
    }

    private fun refresh() {
        val installing = Updater.phase == Updater.Phase.INSTALLING
        val p = if (installing) 1f else Updater.progress.toFloat().coerceIn(0f, 1f)
        door.progress = p
        percent.text = "${(p * 100).toInt()} %"
        status.text = if (installing) S.t("Wird installiert. Android fragt vielleicht noch einmal nach.", "Installing. Android may ask once more.")
        else S.t("Neue Version wird geladen …", "Downloading the new version …")
        if (installing && !fast) {
            fast = true
            turn(true)
            // Android's question can be closed without an answer – then there must be a way out.
            postDelayed({ away.visibility = View.VISIBLE }, 6000)
        }
    }

    private fun leave() {
        spin?.cancel()
        val p = parent as? ViewGroup ?: return
        if (!motionOn()) { p.removeView(this); return }
        animate().alpha(0f).setDuration(200).withEndAction { p.removeView(this) }.start()
    }

    companion object {
        private var shown: UpdateOverlay? = null
        /** The user hid the screen during this phase. */
        private var hidden: Updater.Phase? = null

        /** Shows, refreshes or removes the screen – whatever the updater is doing now. */
        fun sync(act: MainActivity) {
            val phase = Updater.phase
            val busy = phase == Updater.Phase.DOWNLOADING || phase == Updater.Phase.INSTALLING
            if (hidden != null && hidden != phase) hidden = null
            val cur = shown
            if (!busy || hidden != null) {
                cur?.leave()
                shown = null
                return
            }
            if (cur != null && cur.act === act && cur.parent != null) { cur.refresh(); return }
            cur?.leave()
            val root = act.window.decorView as? ViewGroup ?: return
            shown = UpdateOverlay(act).also {
                root.addView(it, LayoutParams(MATCH, MATCH))
                it.fadeIn()
            }
        }
    }
}
