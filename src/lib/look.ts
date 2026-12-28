import type { CSSProperties } from "react";
import { fileUrl } from "./api";
import { useSettings } from "../stores/settings";
import type { Settings } from "../types/api";

/** Colours the user can set (Settings → Appearance → Colours) and the CSS variables they change. */
export const UI_COLORS = [
  { key: "bg", vars: ["--gv-bg-solid"] },
  { key: "bg2", vars: ["--gv-bg-2-solid"] },
  { key: "sidebar", vars: ["--gv-sidebar-solid"] },
  { key: "card", vars: ["--gv-card-solid"] },
  { key: "elevated", vars: ["--gv-elevated-solid"] },
  { key: "line", vars: ["--gv-line", "--gv-line-strong"] },
  { key: "fg", vars: ["--gv-fg"] },
  { key: "fg2", vars: ["--gv-fg-2"] },
  { key: "muted", vars: ["--gv-muted"] },
  { key: "accent2", vars: ["--gv-accent-2"] },
  { key: "success", vars: ["--gv-success"] },
  { key: "warning", vars: ["--gv-warning"] },
  { key: "danger", vars: ["--gv-danger"] },
  { key: "info", vars: ["--gv-info"] },
] as const;

export type UiColorKey = (typeof UI_COLORS)[number]["key"];

/** Places that can show an own picture. */
export const UI_IMAGE_SLOTS = ["sidebar", "topbar", "home", "dialogs"] as const;
export type UiImageSlot = (typeof UI_IMAGE_SLOTS)[number];

export const UI_FONTS = ["inter", "system", "rounded", "grotesk", "gaming", "scifi", "mono", "serif"] as const;

/** Base colours of the themes, for small previews (the real ones are in index.css). */
const THEME_COLORS: Record<"dark" | "light" | "amoled", Record<"bg" | "bg2" | "sidebar" | "card" | "line" | "fg" | "muted", string>> = {
  dark: { bg: "#101114", bg2: "#17191e", sidebar: "#131519", card: "#1c1f25", line: "#262a33", fg: "#f3f3f5", muted: "#707581" },
  light: { bg: "#f4f4f7", bg2: "#ebecf0", sidebar: "#e8e9ee", card: "#ffffff", line: "#dcdee5", fg: "#17181c", muted: "#7a7f8c" },
  amoled: { bg: "#000000", bg2: "#08080a", sidebar: "#050506", card: "#0f1013", line: "#1d1f26", fg: "#f3f3f5", muted: "#6c717d" },
};

/** The colours a look would have. */
export function previewColors(look: Partial<Settings>) {
  const theme = look.theme === "light" || look.theme === "amoled" ? look.theme : "dark";
  const own = look.uiColors ?? {};
  const accent = look.accentColor ?? "#8B6CFF";
  const base = THEME_COLORS[theme];
  const mix = (c: string, percent: number) => (look.uiTint ? `color-mix(in oklab, ${c} ${percent}%, ${accent})` : c);
  return {
    accent,
    bg: mix(own.bg ?? base.bg, 91),
    sidebar: mix(own.sidebar ?? base.sidebar, 89),
    card: mix(own.card ?? base.card, 93),
    line: own.line ?? base.line,
    fg: own.fg ?? base.fg,
    muted: own.muted ?? base.muted,
  };
}

/** Writes the own colours onto <html> (and removes the ones that were reset). */
export function applyColors(colors: Partial<Record<UiColorKey, string>> | undefined) {
  const style = document.documentElement.style;
  for (const c of UI_COLORS) {
    const v = colors?.[c.key];
    for (const name of c.vars) {
      if (v) style.setProperty(name, name === "--gv-line-strong" ? `color-mix(in oklab, ${v} 80%, white)` : v);
      else style.removeProperty(name);
    }
  }
}

const SURFACE: Record<UiImageSlot, string> = {
  sidebar: "var(--gv-sidebar-solid)",
  topbar: "var(--gv-bg-solid)",
  home: "var(--gv-bg-solid)",
  dialogs: "var(--gv-card-solid)",
};

/** Style with the own picture of a place (darkened towards the surface colour so text stays readable). */
export function useSlotImage(slot: UiImageSlot, dimOverride?: number): CSSProperties | undefined {
  const path = useSettings((s) => s.values.uiImages?.[slot]);
  const dim = useSettings((s) => s.values.uiImageDim);
  const url = fileUrl(path ?? null);
  if (!url) return undefined;
  const d = Math.max(0, Math.min(90, dimOverride ?? dim ?? 55));
  const veil = `color-mix(in oklab, ${SURFACE[slot]} ${d}%, transparent)`;
  return {
    backgroundImage: `linear-gradient(${veil}, ${veil}), url("${url.replace(/"/g, "%22")}")`,
    backgroundSize: "cover",
    backgroundPosition: "center",
  };
}
