package com.gamevault.remote.ui

import android.content.Context
import android.content.res.Configuration
import android.graphics.Color
import android.os.Build

/**
 * The look of the app: colour theme, light/dark, sizes, corners, background and
 * animations. Chosen under Mehr → Design, stored in the app's preferences. All
 * screens read their colours from [C], which follows this object.
 */
object Theme {
    // ----- Choices ------------------------------------------------------------------

    /** system · dark · light · amoled */
    var mode = "system"
    /** One of [PRESETS] (key), or "android" for the phone's own colours (Android 12+). */
    var preset = "vault"
    /** Own accent colour; overrides the preset's. */
    var customAccent: Int? = null
    /** compact · normal · large */
    var density = "normal"
    /** 0.9 · 1.0 · 1.1 · 1.2 */
    var textScale = 1f
    /** sharp · round · pill */
    var corners = "round"
    /** grid · list – how games are shown */
    var gameLayout = "grid"
    /** content:// image behind the app, or null */
    var backgroundUri: String? = null
    /** How much the background image is darkened (0..0.9). */
    var backgroundDim = 0.55f
    var backgroundBlur = true
    /** Cards are see-through (looks best with a background image). */
    var glass = false
    var animations = true
    /** Vault door when the app starts. */
    var intro = true

    data class Preset(val key: String, val de: String, val en: String, val accent: Int)

    val PRESETS = listOf(
        Preset("vault", "Vault (Lila)", "Vault (purple)", Color.parseColor("#8B6CFF")),
        Preset("ocean", "Ozean", "Ocean", Color.parseColor("#3B82F6")),
        Preset("neon", "Neon", "Neon", Color.parseColor("#00D1E8")),
        Preset("forest", "Wald", "Forest", Color.parseColor("#22C55E")),
        Preset("gold", "Gold", "Gold", Color.parseColor("#EAB308")),
        Preset("ember", "Glut", "Ember", Color.parseColor("#F97316")),
        Preset("crimson", "Rot", "Crimson", Color.parseColor("#EF4444")),
        Preset("sakura", "Sakura", "Sakura", Color.parseColor("#EC4899")),
        Preset("mono", "Mono", "Mono", Color.parseColor("#9CA3AF")),
    )

    /** Extra colours for "own colour". */
    val SWATCHES = listOf(
        "#8B6CFF", "#6366F1", "#3B82F6", "#0EA5E9", "#00D1E8", "#14B8A6", "#22C55E", "#84CC16",
        "#EAB308", "#F59E0B", "#F97316", "#EF4444", "#F43F5E", "#EC4899", "#D946EF", "#9CA3AF",
    ).map { Color.parseColor(it) }

    // ----- Palette (computed in apply) ----------------------------------------------

    var dark = true; private set
    var bg = 0; private set
    var bg2 = 0; private set
    var card = 0; private set
    var elevated = 0; private set
    var line = 0; private set
    var fg = 0; private set
    var fg2 = 0; private set
    var muted = 0; private set
    var accent = 0; private set
    var accent2 = 0; private set
    var onAccent = Color.WHITE; private set
    var heroA = 0; private set
    var heroB = 0; private set
    var glow = 0; private set
    var ripple = 0; private set

    private const val PREFS = "gamevault"

    fun load(ctx: Context) {
        val p = ctx.getSharedPreferences(PREFS, Context.MODE_PRIVATE)
        mode = p.getString("theme.mode", "system") ?: "system"
        preset = p.getString("theme.preset", "vault") ?: "vault"
        customAccent = if (p.contains("theme.accent")) p.getInt("theme.accent", 0) else null
        density = p.getString("theme.density", "normal") ?: "normal"
        textScale = p.getFloat("theme.text", 1f)
        corners = p.getString("theme.corners", "round") ?: "round"
        gameLayout = p.getString("theme.games", "grid") ?: "grid"
        backgroundUri = p.getString("theme.bg", null)
        backgroundDim = p.getFloat("theme.bgDim", 0.55f)
        backgroundBlur = p.getBoolean("theme.bgBlur", true)
        glass = p.getBoolean("theme.glass", false)
        animations = p.getBoolean("theme.anim", true)
        intro = p.getBoolean("theme.intro", true)
        apply(ctx)
    }

    fun save(ctx: Context) {
        ctx.getSharedPreferences(PREFS, Context.MODE_PRIVATE).edit().apply {
            putString("theme.mode", mode)
            putString("theme.preset", preset)
            if (customAccent != null) putInt("theme.accent", customAccent!!) else remove("theme.accent")
            putString("theme.density", density)
            putFloat("theme.text", textScale)
            putString("theme.corners", corners)
            putString("theme.games", gameLayout)
            if (backgroundUri != null) putString("theme.bg", backgroundUri) else remove("theme.bg")
            putFloat("theme.bgDim", backgroundDim)
            putBoolean("theme.bgBlur", backgroundBlur)
            putBoolean("theme.glass", glass)
            putBoolean("theme.anim", animations)
            putBoolean("theme.intro", intro)
        }.apply()
        apply(ctx)
    }

    fun reset(ctx: Context) {
        mode = "system"; preset = "vault"; customAccent = null; density = "normal"; textScale = 1f
        corners = "round"; gameLayout = "grid"; backgroundUri = null; backgroundDim = 0.55f
        backgroundBlur = true; glass = false; animations = true; intro = true
        save(ctx)
    }

    /** Computes the colours from the choices (and the phone's dark mode for "system"). */
    fun apply(ctx: Context) {
        val night = (ctx.resources.configuration.uiMode and Configuration.UI_MODE_NIGHT_MASK) == Configuration.UI_MODE_NIGHT_YES
        val m = if (mode == "system") (if (night) "dark" else "light") else mode
        dark = m != "light"
        val base = customAccent ?: systemAccent(ctx) ?: PRESETS.firstOrNull { it.key == preset }?.accent ?: PRESETS[0].accent
        when (m) {
            "light" -> {
                bg = Color.parseColor("#F4F5F9"); bg2 = Color.parseColor("#EBEDF3"); card = Color.WHITE
                elevated = Color.parseColor("#F1F2F7"); line = Color.parseColor("#DFE2EA")
                fg = Color.parseColor("#14161B"); fg2 = Color.parseColor("#4A4F5C"); muted = Color.parseColor("#858A97")
            }
            "amoled" -> {
                bg = Color.BLACK; bg2 = Color.parseColor("#0A0A0C"); card = Color.parseColor("#0F1013")
                elevated = Color.parseColor("#17181D"); line = Color.parseColor("#1E2027")
                fg = Color.parseColor("#F3F3F5"); fg2 = Color.parseColor("#A1A4AE"); muted = Color.parseColor("#6C717D")
            }
            else -> {
                bg = Color.parseColor("#101114"); bg2 = Color.parseColor("#17191E"); card = Color.parseColor("#1C1F25")
                elevated = Color.parseColor("#222630"); line = Color.parseColor("#262A33")
                fg = Color.parseColor("#F3F3F5"); fg2 = Color.parseColor("#A1A4AE"); muted = Color.parseColor("#707581")
            }
        }
        if (glass) {
            card = withAlpha(card, if (dark) 0xB8 else 0xD0)
            elevated = withAlpha(elevated, if (dark) 0xC8 else 0xE0)
        }
        accent = base
        accent2 = if (dark) mix(base, Color.WHITE, 0.38f) else mix(base, Color.BLACK, 0.22f)
        onAccent = if (luminance(base) > 0.6) Color.parseColor("#111216") else Color.WHITE
        // Calm, dark accent surface like the desktop app (white text stays readable).
        heroA = mix(base, Color.parseColor("#101114"), 0.55f)
        heroB = mix(base, Color.parseColor("#101114"), 0.86f)
        glow = mix(base, bg, if (dark) 0.78f else 0.86f)
        ripple = if (dark) Color.argb(60, 255, 255, 255) else Color.argb(40, 0, 0, 0)
    }

    private fun systemAccent(ctx: Context): Int? {
        if (preset != "android" || Build.VERSION.SDK_INT < 31) return null
        return try { ctx.getColor(android.R.color.system_accent1_400) } catch (_: Exception) { null }
    }

    // ----- Sizes --------------------------------------------------------------------

    /** Spacing factor (compact 0.8 · normal 1 · large 1.2). */
    val space: Float get() = when (density) { "compact" -> 0.8f; "large" -> 1.2f; else -> 1f }

    /** Corner radius in dp for a base value of the normal look. */
    fun radius(base: Int): Float = when (corners) { "sharp" -> base * 0.3f; "pill" -> base * 1.0f; else -> base * 0.58f }

    // ----- Colour helpers -----------------------------------------------------------

    fun withAlpha(c: Int, a: Int) = Color.argb(a, Color.red(c), Color.green(c), Color.blue(c))

    fun mix(a: Int, b: Int, t: Float): Int {
        val u = 1 - t
        return Color.rgb(
            (Color.red(a) * u + Color.red(b) * t).toInt(),
            (Color.green(a) * u + Color.green(b) * t).toInt(),
            (Color.blue(a) * u + Color.blue(b) * t).toInt(),
        )
    }

    fun luminance(c: Int): Double = (0.299 * Color.red(c) + 0.587 * Color.green(c) + 0.114 * Color.blue(c)) / 255.0

    /** Soft tint of a colour for icon bubbles and badges. */
    fun soft(c: Int, alpha: Int = 46) = withAlpha(c, alpha)
}
