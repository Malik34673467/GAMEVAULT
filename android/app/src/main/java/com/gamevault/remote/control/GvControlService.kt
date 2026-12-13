package com.gamevault.remote.control

import android.accessibilityservice.AccessibilityService
import android.accessibilityservice.GestureDescription
import android.graphics.Color
import android.graphics.Path
import android.graphics.PixelFormat
import android.graphics.drawable.GradientDrawable
import android.os.Build
import android.os.Bundle
import android.util.DisplayMetrics
import android.view.Gravity
import android.view.View
import android.view.WindowManager
import android.view.accessibility.AccessibilityEvent
import android.view.accessibility.AccessibilityNodeInfo
import android.widget.FrameLayout
import android.widget.LinearLayout
import android.widget.TextView
import com.gamevault.remote.RemoteControl
import com.gamevault.remote.S
import com.gamevault.remote.ui.dp

/**
 * Carries out taps, swipes, keys and text from the PC – only while a session the user
 * allowed in the app is running ([RemoteControl.active]). Reads nothing from other apps,
 * except the focused text field when text is typed.
 */
class GvControlService : AccessibilityService() {
    private val queue = ArrayDeque<GestureDescription>()
    private var busy = false
    private var frame: View? = null
    private var chip: View? = null

    override fun onServiceConnected() {
        instance = this
        RemoteControl.serviceChanged()
    }

    override fun onDestroy() {
        hideOverlay()
        if (instance === this) instance = null
        RemoteControl.serviceChanged()
        super.onDestroy()
    }

    override fun onAccessibilityEvent(event: AccessibilityEvent?) {}
    override fun onInterrupt() {}

    private fun screenSize(): Pair<Int, Int> {
        val wm = getSystemService(WINDOW_SERVICE) as WindowManager
        return if (Build.VERSION.SDK_INT >= 30) {
            val b = wm.currentWindowMetrics.bounds
            b.width() to b.height()
        } else {
            val m = DisplayMetrics()
            @Suppress("DEPRECATION") wm.defaultDisplay.getRealMetrics(m)
            m.widthPixels to m.heightPixels
        }
    }

    /** Runs one event from the PC (only called while a session is active). */
    fun perform(e: Map<String, Any?>) {
        val (w, h) = screenSize()
        when (val a = Gestures.plan(e, w, h) ?: return) {
            is Gestures.Action.Touch -> {
                val b = GestureDescription.Builder()
                for (s in a.strokes) {
                    val path = Path()
                    val first = s.points.first()
                    path.moveTo(first.x, first.y)
                    if (s.points.size == 1) path.lineTo(first.x + 0.5f, first.y + 0.5f)
                    for (p in s.points.drop(1)) path.lineTo(p.x, p.y)
                    b.addStroke(GestureDescription.StrokeDescription(path, s.startMs, s.durationMs.coerceIn(1, GestureDescription.getMaxGestureDuration())))
                }
                enqueue(b.build())
            }
            is Gestures.Action.Key -> when (a.key) {
                "back" -> performGlobalAction(GLOBAL_ACTION_BACK)
                "home" -> performGlobalAction(GLOBAL_ACTION_HOME)
                "recents" -> performGlobalAction(GLOBAL_ACTION_RECENTS)
                "notifications" -> performGlobalAction(GLOBAL_ACTION_NOTIFICATIONS)
                "backspace" -> editFocused { Gestures.backspace(it) }
                "enter" -> enter()
            }
            is Gestures.Action.Text -> editFocused { Gestures.applyText(it, a.text) }
        }
    }

    /** Gestures run one after another (a new one would cancel the running one). */
    private fun enqueue(g: GestureDescription) {
        if (queue.size > 20) queue.clear()
        queue.addLast(g)
        if (!busy) next()
    }

    private fun next() {
        val g = queue.removeFirstOrNull() ?: run { busy = false; return }
        busy = true
        val ok = dispatchGesture(g, object : GestureResultCallback() {
            override fun onCompleted(d: GestureDescription?) = next()
            override fun onCancelled(d: GestureDescription?) = next()
        }, null)
        if (!ok) next()
    }

    private fun focused(): AccessibilityNodeInfo? =
        rootInActiveWindow?.findFocus(AccessibilityNodeInfo.FOCUS_INPUT)?.takeIf { it.isEditable }

    private fun editFocused(change: (String) -> String) {
        val node = focused() ?: return
        val showingHint = Build.VERSION.SDK_INT >= 26 && node.isShowingHintText
        val current = if (showingHint) "" else node.text?.toString().orEmpty()
        val next = change(current)
        val args = Bundle().apply { putCharSequence(AccessibilityNodeInfo.ACTION_ARGUMENT_SET_TEXT_CHARSEQUENCE, next) }
        node.performAction(AccessibilityNodeInfo.ACTION_SET_TEXT, args)
        val sel = Bundle().apply {
            putInt(AccessibilityNodeInfo.ACTION_ARGUMENT_SELECTION_START_INT, next.length)
            putInt(AccessibilityNodeInfo.ACTION_ARGUMENT_SELECTION_END_INT, next.length)
        }
        node.performAction(AccessibilityNodeInfo.ACTION_SET_SELECTION, sel)
    }

    private fun enter() {
        val node = focused() ?: return
        if (Build.VERSION.SDK_INT >= 30) {
            node.performAction(AccessibilityNodeInfo.AccessibilityAction.ACTION_IME_ENTER.id)
        } else if (node.isMultiLine) {
            editFocused { it + "\n" }
        }
    }

    // ----- visible marker while a session runs -----

    fun showOverlay(pcName: String) {
        if (frame != null) return
        val wm = getSystemService(WINDOW_SERVICE) as WindowManager
        val type = WindowManager.LayoutParams.TYPE_ACCESSIBILITY_OVERLAY
        frame = FrameLayout(this).apply {
            background = GradientDrawable().apply {
                setStroke(dp(4), Color.parseColor("#8B6CFF"))
                setColor(Color.TRANSPARENT)
            }
        }
        wm.addView(frame, WindowManager.LayoutParams(
            WindowManager.LayoutParams.MATCH_PARENT, WindowManager.LayoutParams.MATCH_PARENT, type,
            WindowManager.LayoutParams.FLAG_NOT_TOUCHABLE or WindowManager.LayoutParams.FLAG_NOT_FOCUSABLE or WindowManager.LayoutParams.FLAG_LAYOUT_IN_SCREEN,
            PixelFormat.TRANSLUCENT,
        ))
        chip = LinearLayout(this).apply {
            orientation = LinearLayout.HORIZONTAL
            gravity = Gravity.CENTER_VERTICAL
            setPadding(dp(14), dp(8), dp(8), dp(8))
            background = GradientDrawable().apply { setColor(Color.parseColor("#E6221A3D")); cornerRadius = dp(20).toFloat() }
            addView(TextView(context).apply {
                text = S.t("$pcName steuert dieses Handy", "$pcName controls this phone")
                setTextColor(Color.WHITE)
                textSize = 13f
            })
            addView(TextView(context).apply {
                text = S.t("Beenden", "Stop")
                setTextColor(Color.WHITE)
                textSize = 13f
                setPadding(dp(12), dp(6), dp(12), dp(6))
                background = GradientDrawable().apply { setColor(Color.parseColor("#F2555A")); cornerRadius = dp(14).toFloat() }
                setOnClickListener { RemoteControl.end("phone") }
            }, LinearLayout.LayoutParams(LinearLayout.LayoutParams.WRAP_CONTENT, LinearLayout.LayoutParams.WRAP_CONTENT).apply { leftMargin = dp(10) })
        }
        wm.addView(chip, WindowManager.LayoutParams(
            WindowManager.LayoutParams.WRAP_CONTENT, WindowManager.LayoutParams.WRAP_CONTENT, type,
            WindowManager.LayoutParams.FLAG_NOT_FOCUSABLE or WindowManager.LayoutParams.FLAG_LAYOUT_IN_SCREEN,
            PixelFormat.TRANSLUCENT,
        ).apply {
            gravity = Gravity.TOP or Gravity.CENTER_HORIZONTAL
            y = dp(36)
        })
    }

    fun hideOverlay() {
        val wm = getSystemService(WINDOW_SERVICE) as WindowManager
        listOfNotNull(frame, chip).forEach { v -> try { wm.removeView(v) } catch (_: Exception) {} }
        frame = null
        chip = null
        queue.clear()
        busy = false
    }

    companion object {
        @Volatile var instance: GvControlService? = null
            private set
    }
}

private fun View.dp(v: Number) = context.dp(v)
