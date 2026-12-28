// Which season decoration is shown (Settings → Appearance → Seasons).

import type { Settings } from "../types/api";

export type Season = "winter" | "newyear" | "halloween";

const day = (d: Date) => (d.getMonth() + 1) * 100 + d.getDate();

/** Snow from December to February, fireworks around New Year, bats in late October. */
export function seasonFor(setting: Settings["season"], date = new Date()): Season | null {
  if (setting === "off") return null;
  if (setting !== "auto") return setting;
  const d = day(date);
  if (d >= 1231 || d <= 102) return "newyear";
  if (d >= 1201 || d < 301) return "winter";
  if (d >= 1020 && d <= 1101) return "halloween";
  return null;
}

/** A greeting for the vault door on the days themselves. */
export function greetingFor(setting: Settings["season"], date = new Date()): "newYearEve" | "newYear" | "halloween" | null {
  if (setting === "off") return null;
  const d = day(date);
  if (d === 1231) return "newYearEve";
  if (d === 101 || d === 102) return "newYear";
  return d === 1031 ? "halloween" : null;
}

const KEY = "gv.greeting";

/** Each greeting only comes with the first start that year. */
export function takeGreeting(setting: Settings["season"], date = new Date()): ReturnType<typeof greetingFor> {
  const g = greetingFor(setting, date);
  if (!g) return null;
  const id = `${g}-${date.getFullYear()}`;
  try {
    if (localStorage.getItem(KEY) === id) return null;
    localStorage.setItem(KEY, id);
  } catch {
    return null;
  }
  return g;
}
