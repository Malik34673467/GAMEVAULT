import type { TKey } from "../i18n";

/** Built-in loading tips (translated); own ones come from the settings. */
export const TIPS = Array.from({ length: 16 }, (_, i) => `tips.t${i + 1}` as TKey);

/** Next index, never the same twice in a row. */
export function nextTip(count: number, last: number, random = Math.random()): number {
  if (count <= 1) return 0;
  const step = 1 + Math.floor(random * (count - 1));
  return (last + step + count) % count;
}
