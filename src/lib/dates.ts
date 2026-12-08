// Local calendar days ("YYYY-MM-DD") for statistics and filters.
// The backend groups sessions by the same local days (SQLite 'localtime').

import type { StatsPreset, StatsRange } from "../types/api";

export function toDay(d: Date): string {
  const y = d.getFullYear();
  const m = String(d.getMonth() + 1).padStart(2, "0");
  const day = String(d.getDate()).padStart(2, "0");
  return `${y}-${m}-${day}`;
}

export function parseDay(day: string): Date {
  const [y, m, d] = day.split("-").map(Number);
  return new Date(y!, (m ?? 1) - 1, d ?? 1);
}

export function addDays(day: string, n: number): string {
  const d = parseDay(day);
  d.setDate(d.getDate() + n);
  return toDay(d);
}

export function today(): string {
  return toDay(new Date());
}

export function presetRange(p: StatsPreset, now = new Date()): StatsRange {
  const t = toDay(now);
  switch (p) {
    case "today":
      return { from: t, to: t };
    case "7d":
      return { from: addDays(t, -6), to: t };
    case "30d":
      return { from: addDays(t, -29), to: t };
    case "90d":
      return { from: addDays(t, -89), to: t };
    case "12m": {
      const d = new Date(now);
      d.setFullYear(d.getFullYear() - 1);
      d.setDate(d.getDate() + 1);
      return { from: toDay(d), to: t };
    }
    case "all":
      return { from: null, to: null };
  }
}

/** Monday of the week containing `day` (same rule as the backend). */
export function weekStart(day: string): string {
  const d = parseDay(day);
  const offset = (d.getDay() + 6) % 7;
  d.setDate(d.getDate() - offset);
  return toDay(d);
}

export function daysBetween(from: string, to: string): number {
  return Math.round((parseDay(to).getTime() - parseDay(from).getTime()) / 86_400_000) + 1;
}

/** Every key between two bounds for a granularity, so empty periods show as 0. */
export function keysBetween(from: string, to: string, unit: "day" | "week" | "month"): string[] {
  const out: string[] = [];
  if (unit === "day") {
    for (let d = from; d <= to && out.length < 2000; d = addDays(d, 1)) out.push(d);
  } else if (unit === "week") {
    for (let d = weekStart(from); d <= to && out.length < 600; d = addDays(d, 7)) out.push(d);
  } else {
    const start = parseDay(from);
    const end = parseDay(to);
    const cur = new Date(start.getFullYear(), start.getMonth(), 1);
    while (cur <= end && out.length < 600) {
      out.push(`${cur.getFullYear()}-${String(cur.getMonth() + 1).padStart(2, "0")}`);
      cur.setMonth(cur.getMonth() + 1);
    }
  }
  return out;
}

export function locale(lang: string): string {
  return lang === "de" ? "de-DE" : "en-GB";
}

export function labelFor(key: string, unit: "day" | "week" | "month" | "hour", lang: string): string {
  const loc = locale(lang);
  if (unit === "hour") return `${key}:00`;
  if (unit === "month") {
    const [y, m] = key.split("-").map(Number);
    return new Date(y!, (m ?? 1) - 1, 1).toLocaleDateString(loc, { month: "short", year: "2-digit" });
  }
  return parseDay(key).toLocaleDateString(loc, { day: "numeric", month: "short" });
}
