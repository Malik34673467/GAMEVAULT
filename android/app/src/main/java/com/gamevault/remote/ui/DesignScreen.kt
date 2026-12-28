package com.gamevault.remote.ui

import android.graphics.Color
import android.graphics.drawable.GradientDrawable
import android.os.Build
import android.view.Gravity
import android.view.View
import android.widget.FrameLayout
import android.widget.LinearLayout
import android.widget.SeekBar
import com.gamevault.remote.MainActivity
import com.gamevault.remote.S

/** Mehr → Design: colours, light/dark, sizes, corners, background image, animations. */
class DesignScreen(act: MainActivity) : Screen(act) {
    override val needsPc = false

    /** Saves the choice and builds the app again in the new look. */
    private fun change(block: () -> Unit) {
        block()
        Theme.save(act)
        act.restyle()
    }

    override fun build() = with(act) {
        body.addView(backHeader(S.t("Design", "Design")))

        // Preview of the current look.
        body.addView(vbox(18) {
            background = gradient(C.heroA, C.heroB, radius = rad(24))
            addView(text(S.t("Vorschau", "Preview").uppercase(), 11f, C.onHero2, true).apply { letterSpacing = 0.12f })
            addView(text("GAMEVAULT", 22f, C.onHero, true), lp(top = dp(2)))
            addView(hbox {
                addView(statusPill(S.t("Verbunden", "Connected"), C.success))
                addView(spacer(1), LinearLayout.LayoutParams(dp(8), 1))
                addView(badge(S.t("Akzent", "Accent"), C.onHero))
            }, lp(top = dp(10)))
        }, lp(top = dp(14)))
        body.addView(card {
            addView(text(S.t("So sehen Karten und Knöpfe aus.", "This is how cards and buttons look."), 14f))
            addView(hbox {
                addView(button(S.t("Haupt", "Primary"), Style.PRIMARY) {}, lp(0, WRAP, weight = 1f))
                addView(spacer(1), LinearLayout.LayoutParams(dp(8), 1))
                addView(button(S.t("Normal", "Normal")) {}, lp(0, WRAP, weight = 1f))
            }, lp(top = dp(10)))
        }, lp(top = dp(10)))

        body.addView(section(S.t("Hell oder dunkel", "Light or dark")))
        body.addView(segmented(
            listOf("system" to S.t("System", "System"), "dark" to S.t("Dunkel", "Dark"), "light" to S.t("Hell", "Light"), "amoled" to "AMOLED"),
            Theme.mode,
        ) { v -> change { Theme.mode = v } })

        body.addView(section(S.t("Farbthema", "Colour theme")))
        val presets = FlowLayout(this)
        val all = Theme.PRESETS.map { Triple(it.key, S.t(it.de, it.en), it.accent) }.toMutableList()
        if (Build.VERSION.SDK_INT >= 31) {
            val sys = try { getColor(android.R.color.system_accent1_400) } catch (_: Exception) { C.accent }
            all.add(0, Triple("android", S.t("Wie Android", "Like Android"), sys))
        }
        for ((key, label, color) in all) {
            val on = Theme.customAccent == null && Theme.preset == key
            presets.addView(swatchChip(label, color, on) { change { Theme.preset = key; Theme.customAccent = null } })
        }
        body.addView(presets)

        body.addView(section(S.t("Eigene Akzentfarbe", "Own accent colour")))
        val sw = FlowLayout(this)
        for (c in Theme.SWATCHES) {
            sw.addView(circle(c, Theme.customAccent == c) { change { Theme.customAccent = c } })
        }
        body.addView(card {
            addView(sw)
            if (Theme.customAccent != null) addView(button(S.t("Farbe des Themas nehmen", "Use the theme's colour"), Style.GHOST) { change { Theme.customAccent = null } }, lp(top = dp(6)))
        })

        body.addView(section(S.t("Größen", "Sizes")))
        body.addView(card {
            addView(text(S.t("Abstände", "Spacing"), 13.5f, C.fg2, true))
            addView(segmented(listOf("compact" to S.t("Kompakt", "Compact"), "normal" to "Normal", "large" to S.t("Groß", "Large")), Theme.density) { v -> change { Theme.density = v } }, lp(top = dp(6)))
            addView(text(S.t("Schrift", "Text"), 13.5f, C.fg2, true), lp(top = dp(14)))
            val sizes = listOf("0.9" to "S", "1.0" to "M", "1.1" to "L", "1.2" to "XL")
            val cur = sizes.minByOrNull { kotlin.math.abs(it.first.toFloat() - Theme.textScale) }?.first ?: "1.0"
            addView(segmented(sizes, cur) { v -> change { Theme.textScale = v.toFloat() } }, lp(top = dp(6)))
            addView(text(S.t("Ecken", "Corners"), 13.5f, C.fg2, true), lp(top = dp(14)))
            addView(segmented(listOf("sharp" to S.t("Kantig", "Sharp"), "round" to S.t("Rund", "Round"), "pill" to S.t("Sehr rund", "Pill")), Theme.corners) { v -> change { Theme.corners = v } }, lp(top = dp(6)))
            addView(text(S.t("Spiele anzeigen als", "Show games as"), 13.5f, C.fg2, true), lp(top = dp(14)))
            addView(segmented(listOf("grid" to S.t("Kacheln", "Tiles"), "list" to S.t("Liste", "List")), Theme.gameLayout) { v -> change { Theme.gameLayout = v } }, lp(top = dp(6)))
        })

        body.addView(section(S.t("Hintergrund", "Background")))
        body.addView(card {
            addView(hbox {
                addView(button(if (Theme.backgroundUri == null) S.t("Bild wählen", "Choose image") else S.t("Anderes Bild", "Other image"), Style.PRIMARY) {
                    act.pickBackground()
                }, lp(0, WRAP, weight = 1f))
                if (Theme.backgroundUri != null) {
                    addView(spacer(1), LinearLayout.LayoutParams(dp(8), 1))
                    addView(button(S.t("Entfernen", "Remove"), Style.DANGER) { change { Theme.backgroundUri = null } }, lp(0, WRAP, weight = 1f))
                }
            })
            if (Theme.backgroundUri != null) {
                addView(text(S.t("Abdunkeln", "Darken"), 13.5f, C.fg2, true), lp(top = dp(14)))
                addView(SeekBar(context).apply {
                    max = 90
                    progress = (Theme.backgroundDim * 100).toInt()
                    progressTintList = android.content.res.ColorStateList.valueOf(C.accent)
                    thumbTintList = android.content.res.ColorStateList.valueOf(C.accent)
                    setOnSeekBarChangeListener(object : SeekBar.OnSeekBarChangeListener {
                        override fun onProgressChanged(s: SeekBar?, p: Int, user: Boolean) {}
                        override fun onStartTrackingTouch(s: SeekBar?) {}
                        override fun onStopTrackingTouch(s: SeekBar?) { change { Theme.backgroundDim = progress / 100f } }
                    })
                }, lp(top = dp(4)))
                addView(switchRow(
                    S.t("Weichzeichnen", "Blur"),
                    if (Build.VERSION.SDK_INT >= 31) null else S.t("Erst ab Android 12", "Android 12 or newer"),
                    Theme.backgroundBlur,
                ) { v -> change { Theme.backgroundBlur = v } })
            }
            addView(switchRow(
                S.t("Glas-Effekt", "Glass effect"),
                S.t("Karten werden durchscheinend – schön mit Hintergrundbild.", "Cards become see-through – nice with a background image."),
                Theme.glass,
            ) { v -> change { Theme.glass = v } })
        })

        body.addView(section(S.t("Bewegung", "Motion")))
        body.addView(card {
            addView(switchRow(
                S.t("Animationen", "Animations"),
                S.t("Übergänge, gleitende Navigation, Knöpfe geben beim Tippen nach.", "Transitions, sliding navigation, buttons react when tapped."),
                Theme.animations,
            ) { v -> change { Theme.animations = v } })
            addView(switchRow(
                S.t("Tresor-Intro", "Vault intro"),
                S.t("Beim Öffnen der App geht die Tresortür auf. Antippen überspringt sie.", "The vault door opens when the app starts. A tap skips it."),
                Theme.intro,
            ) { v -> Theme.intro = v; Theme.save(act) })
            if (Theme.animations) addView(button(S.t("Intro ansehen", "Watch intro"), Style.GHOST) { VaultIntro.show(act) }, lp(top = dp(4)))
        })

        body.addView(button(S.t("Alles zurücksetzen", "Reset everything"), Style.GHOST) {
            confirm(S.t("Design zurücksetzen?", "Reset design?"), S.t("Alle Design-Einstellungen gehen auf Standard.", "All design settings go back to default."), S.t("Zurücksetzen", "Reset")) {
                Theme.reset(act)
                act.restyle()
            }
        }, lp(top = dp(18)))
        Unit
    }

    private fun swatchChip(label: String, color: Int, on: Boolean, onClick: () -> Unit) = act.hbox {
        setPadding(act.dp(10), act.dp(8), act.dp(14), act.dp(8))
        background = rounded(if (on) Theme.soft(color, 60) else C.card, act.rad(20), if (on) color else C.line, act.dp(if (on) 2 else 1))
        addView(View(context).apply {
            background = GradientDrawable().apply { shape = GradientDrawable.OVAL; setColor(color) }
        }, LinearLayout.LayoutParams(act.dp(18), act.dp(18)))
        addView(act.text(label, 13f, C.fg, true).apply { setPadding(act.dp(8), 0, 0, 0) })
        isClickable = true
        pressScale()
        setOnClickListener { onClick() }
    }

    private fun circle(color: Int, on: Boolean, onClick: () -> Unit) = FrameLayout(act).apply {
        val size = act.dp(38)
        layoutParams = LinearLayout.LayoutParams(size, size)
        background = GradientDrawable().apply {
            shape = GradientDrawable.OVAL
            setColor(color)
            if (on) setStroke(act.dp(3), C.fg)
        }
        if (on) addView(act.icon(Ic.CHECK, if (Theme.luminance(color) > 0.6) Color.BLACK else Color.WHITE, 18), FrameLayout.LayoutParams(act.dp(18), act.dp(18), Gravity.CENTER))
        isClickable = true
        pressScale()
        setOnClickListener { onClick() }
    }
}
