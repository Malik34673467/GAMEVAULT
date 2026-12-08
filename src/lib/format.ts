import { translate, type TParams } from "../i18n";
import type { Language } from "../types/api";

type T = (key: string, params?: TParams) => string;
const tFor = (lang: Language): T => (k, p) => translate(lang, k, p);

export function formatPlaytime(seconds: number, lang: Language): string {
  const t = tFor(lang);
  if (seconds <= 0) return t("time.noPlaytime");
  const totalMin = Math.round(seconds / 60);
  const h = Math.floor(totalMin / 60);
  const m = totalMin % 60;
  if (h === 0) return t("time.minutesShort", { m: Math.max(m, 1) });
  if (m === 0 || h >= 100) return t("time.hoursShort", { h: h.toLocaleString(lang) });
  return t("time.hoursMinutes", { h, m });
}

/** Compact hours for stat tiles: "132 h" / "132 Std." */
export function formatHours(seconds: number, lang: Language): string {
  if (seconds > 0 && seconds < 3600) return formatPlaytime(seconds, lang);
  const h = seconds / 3600;
  const value = h >= 10 ? Math.round(h).toLocaleString(lang) : h.toLocaleString(lang, { maximumFractionDigits: 1 });
  return tFor(lang)("time.hoursShort", { h: value });
}

export function formatRelative(iso: string | null, lang: Language, now = Date.now()): string {
  const t = tFor(lang);
  if (!iso) return t("time.never");
  const diff = now - Date.parse(iso);
  const min = Math.floor(diff / 60_000);
  if (min < 1) return t("time.justNow");
  if (min < 60) return t("time.minutesAgo", { n: min });
  const h = Math.floor(min / 60);
  if (h < 24) return t("time.hoursAgo", { n: h });
  const d = Math.floor(h / 24);
  if (d === 1) return t("time.yesterday");
  if (d < 30) return t("time.daysAgo", { n: d });
  return formatDate(iso, lang);
}

export function formatDate(iso: string | null, lang: Language): string {
  if (!iso) return tFor(lang)("common.none");
  // Release dates may be just a year.
  if (/^\d{4}$/.test(iso)) return iso;
  const d = new Date(iso.length === 10 ? `${iso}T00:00:00` : iso);
  if (Number.isNaN(d.getTime())) return iso;
  return d.toLocaleDateString(lang === "de" ? "de-DE" : "en-GB", { day: "numeric", month: "short", year: "numeric" });
}

export function formatBytes(bytes: number | null, lang: Language): string {
  if (bytes == null) return tFor(lang)("common.none");
  const units = ["B", "KB", "MB", "GB", "TB"];
  let v = bytes;
  let i = 0;
  while (v >= 1024 && i < units.length - 1) {
    v /= 1024;
    i++;
  }
  return `${v.toLocaleString(lang, { maximumFractionDigits: v >= 100 ? 0 : 1 })} ${units[i]}`;
}

/** Stable pseudo-random hue for a title (used for cover placeholders). */
export function hueFor(text: string): number {
  let h = 0;
  for (let i = 0; i < text.length; i++) h = (h * 31 + text.charCodeAt(i)) >>> 0;
  return h % 360;
}

export function initials(title: string): string {
  const words = title.replace(/[^\p{L}\p{N}\s]/gu, " ").split(/\s+/).filter(Boolean);
  if (words.length === 0) return "?";
  if (words.length === 1) return words[0]!.slice(0, 2).toUpperCase();
  return (words[0]![0]! + words[1]![0]!).toUpperCase();
}

export function cn(...parts: Array<string | false | null | undefined>): string {
  return parts.filter(Boolean).join(" ");
}
