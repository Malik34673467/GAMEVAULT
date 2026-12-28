import { describe, expect, it } from "vitest";
import { firstVisible } from "../lib/scrollMemory";
import { hoursText, parseHours, pickIndex } from "../lib/pick";
import { fillShelves, spine } from "../lib/shelf";
import { nextTip } from "../lib/tips";
import { changelogPoints, shortPoint } from "../lib/vault";
import { isReviewSeason, reviewYear } from "../stores/year";

describe("scroll memory", () => {
  const rows = [100, 100, 220, 220, 340].map((bottom) => ({ bottom }));
  it("finds the entry at the upper edge", () => {
    expect(firstVisible(rows, 0)).toBe(0);
    expect(firstVisible(rows, 100)).toBe(2);
    expect(firstVisible(rows, 230)).toBe(4);
    expect(firstVisible(rows, 999)).toBe(5);
    expect(firstVisible([], 0)).toBe(0);
  });
});

describe("update screen", () => {
  it("takes the points of the newest version only", () => {
    const md = "# Changelog\n\n## 1.0.0 – Neu\n\n- **Tresor-Intro:** Die Tür geht auf.\n  Weiter in Zeile zwei.\n- `Mods` sofort erkannt\n\n## 0.9.8\n\n- Alt\n";
    expect(changelogPoints(md)).toEqual(["Tresor-Intro: Die Tür geht auf.", "Mods sofort erkannt"]);
    expect(changelogPoints(null)).toEqual([]);
    expect(shortPoint("Tresor-Intro: Die Tür geht auf.")).toBe("Tresor-Intro");
    expect(shortPoint("Mods sofort erkannt")).toBe("Mods sofort erkannt");
  });
  it("never shows the same tip twice in a row", () => {
    for (let r = 0; r < 1; r += 0.09) for (const last of [0, 3, 6]) expect(nextTip(7, last, r)).not.toBe(last);
    expect(nextTip(1, 0)).toBe(0);
  });
});

describe("year in review", () => {
  it("belongs to the year that just ended", () => {
    expect(reviewYear(new Date(2026, 11, 28))).toBe(2026);
    expect(reviewYear(new Date(2027, 0, 5))).toBe(2026);
    expect(reviewYear(new Date(2027, 1, 1))).toBe(2027);
    expect(isReviewSeason(new Date(2026, 11, 28))).toBe(true);
    expect(isReviewSeason(new Date(2027, 0, 11))).toBe(false);
    expect(isReviewSeason(new Date(2026, 5, 1))).toBe(false);
  });
});

describe("what should I play", () => {
  it("does not repeat the last choices while others are left", () => {
    for (let r = 0; r < 1; r += 0.13) expect([2, 3]).toContain(pickIndex([10, 11, 12, 13], [10, 11], r));
    expect(pickIndex([10, 11], [10, 11], 0.99)).toBe(0);
    expect(pickIndex([10], [10], 0.5)).toBe(0);
  });
  it("reads hours", () => {
    expect(parseHours("12")).toBe(720);
    expect(parseHours("12,5")).toBe(750);
    expect(parseHours("1:30")).toBe(90);
    expect(parseHours("40 Std.")).toBe(2400);
    expect(parseHours(" ")).toBeNull();
    expect(parseHours("viel")).toBeUndefined();
    expect(parseHours("0")).toBeUndefined();
    expect(hoursText(750, "de")).toBe("12,5");
  });
});

describe("shelf", () => {
  it("fills shelves in order and never overfills one", () => {
    const games = Array.from({ length: 90 }, (_, i) => ({ title: `Game ${i}` }));
    const rows = fillShelves(games, 700);
    expect(rows.flat()).toEqual(games);
    for (const r of rows) expect(r.reduce((w, g) => w + spine(g.title).depth + 3, 0)).toBeLessThanOrEqual(700);
    expect(fillShelves(games.slice(0, 1), 5)).toHaveLength(1);
  });
});
