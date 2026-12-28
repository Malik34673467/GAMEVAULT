/** Random position in `ids`, avoiding the recently chosen ones as long as others are left. */
export function pickIndex(ids: number[], recent: number[], random = Math.random()): number {
  const fresh = ids.map((id, i) => ({ id, i })).filter((x) => !recent.includes(x.id));
  const from = fresh.length > 0 ? fresh : ids.map((id, i) => ({ id, i })).filter((x) => ids.length === 1 || x.id !== recent.at(-1));
  return from[Math.min(from.length - 1, Math.floor(random * from.length))]?.i ?? 0;
}

/** "12", "12,5" or "12:30" hours → minutes. Empty → null, nonsense → undefined. */
export function parseHours(text: string): number | null | undefined {
  const s = text.trim().replace(",", ".").replace(/\s*(h|std\.?|stunden|hours)$/i, "");
  if (!s) return null;
  const clock = /^(\d{1,4}):([0-5]?\d)$/.exec(s);
  const minutes = clock ? Number(clock[1]) * 60 + Number(clock[2]) : /^\d{1,4}(\.\d{1,2})?$/.test(s) ? Math.round(Number(s) * 60) : NaN;
  return minutes >= 1 && minutes <= 600_000 ? minutes : undefined;
}

export function hoursText(minutes: number | null, lang: string): string {
  return minutes == null ? "" : (minutes / 60).toLocaleString(lang, { maximumFractionDigits: 1, useGrouping: false });
}
