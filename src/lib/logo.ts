// The vault logo in the colours of Settings → Appearance → App icon. The files for
// Windows (window, taskbar, tray, shortcut) come from scripts/app-icons.py – same colours.

import { useSettings } from "../stores/settings";
import type { AppIcon } from "../types/api";

interface LogoColors {
  light: string;
  dark: string;
  tick: string;
  top: string;
  bottom: string;
  dial: string;
  inner: string;
  spoke: string;
}

const ON_DARK = { top: "#22232c", bottom: "#111217", dial: "#1b1a24", inner: "#2c2a3b", spoke: "#ffffff" };

export const LOGOS: Record<AppIcon, LogoColors> = {
  violet: { light: "#B8A2FF", dark: "#6A47F0", tick: "#8B6CFF", ...ON_DARK },
  blue: { light: "#A6CBFF", dark: "#2C66F5", tick: "#5B8CFF", ...ON_DARK },
  cyan: { light: "#9AF3EC", dark: "#0FA39C", tick: "#2EC4B6", ...ON_DARK },
  green: { light: "#A5F2CB", dark: "#159F63", tick: "#3ECF8E", ...ON_DARK },
  gold: { light: "#FFE7A8", dark: "#D68F08", tick: "#F5B547", ...ON_DARK },
  orange: { light: "#FFC9AE", dark: "#EE5A24", tick: "#FF7A59", ...ON_DARK },
  red: { light: "#FFB0B2", dark: "#CF2229", tick: "#F2555A", ...ON_DARK },
  pink: { light: "#FFC3EE", dark: "#CC36AB", tick: "#E86BD0", ...ON_DARK },
  dark: { light: "#C3C7D3", dark: "#565B69", tick: "#8A90A0", top: "#1b1c21", bottom: "#08080a", dial: "#101115", inner: "#26282f", spoke: "#ffffff" },
  light: { light: "#B8A2FF", dark: "#6A47F0", tick: "#8B6CFF", top: "#ffffff", bottom: "#dfe1ea", dial: "#ffffff", inner: "#e3e0f2", spoke: "#2a2838" },
};

export const APP_ICONS = Object.keys(LOGOS) as AppIcon[];

function svg(c: LogoColors): string {
  return `<svg xmlns="http://www.w3.org/2000/svg" viewBox="0 0 512 512"><defs><linearGradient id="b" x1="0" y1="0" x2="0" y2="1"><stop offset="0" stop-color="${c.top}"/><stop offset="1" stop-color="${c.bottom}"/></linearGradient><linearGradient id="r" x1="0" y1="0" x2="1" y2="1"><stop offset="0" stop-color="${c.light}"/><stop offset="1" stop-color="${c.dark}"/></linearGradient></defs><rect width="512" height="512" rx="116" fill="url(#b)"/><circle cx="256" cy="256" r="168" fill="${c.dial}" stroke="url(#r)" stroke-width="28"/><g fill="${c.tick}"><rect x="248" y="70" width="16" height="30" rx="6"/><rect x="248" y="412" width="16" height="30" rx="6"/><rect x="70" y="248" width="30" height="16" rx="6"/><rect x="412" y="248" width="30" height="16" rx="6"/></g><circle cx="256" cy="256" r="112" fill="none" stroke="${c.inner}" stroke-width="10"/><g stroke="${c.spoke}" stroke-width="22" stroke-linecap="round"><path d="M256 256V160M256 256L339 304M256 256L173 304"/></g><g fill="${c.spoke}"><circle cx="256" cy="160" r="18"/><circle cx="339" cy="304" r="18"/><circle cx="173" cy="304" r="18"/></g><circle cx="256" cy="256" r="34" fill="url(#r)" stroke="${c.spoke}" stroke-width="8"/></svg>`;
}

const cache = new Map<AppIcon, string>();

/** The logo as an address for `<img>`. */
export function logoUrl(icon: AppIcon): string {
  const known = LOGOS[icon] ? icon : "violet";
  let url = cache.get(known);
  if (!url) {
    url = `data:image/svg+xml,${encodeURIComponent(svg(LOGOS[known]))}`;
    cache.set(known, url);
  }
  return url;
}

/** The logo in the colour the user picked. */
export const useLogo = () => useSettings((s) => logoUrl(s.values.appIcon));
