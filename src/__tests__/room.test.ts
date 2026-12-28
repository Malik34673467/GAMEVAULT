import { describe, expect, it } from "vitest";
import { columnsFor, endZ, letterSigns, PER_COLUMN, slot, walkRange } from "../lib/roomLayout";

describe("vault room", () => {
  it("gives every game its own box in front of the end wall", () => {
    const n = 400;
    const seen = new Set<string>();
    for (let i = 0; i < n; i++) {
      const s = slot(i);
      seen.add(`${s.x}|${s.y}|${s.z}`);
      expect(s.z).toBeGreaterThan(endZ(columnsFor(n)) + 1);
    }
    expect(seen.size).toBe(n);
  });
  it("always leaves room to walk", () => {
    const r = walkRange(columnsFor(0));
    expect(r.near).toBeGreaterThan(r.far);
    expect(columnsFor(PER_COLUMN * 10 + 1)).toBe(11);
  });
  it("puts up one sign per letter and never two at the same place", () => {
    expect(letterSigns(["7 Days", "Alan Wake", "Ark", "Älter", "Baldur", "The Witcher"]).map((s) => s.letter)).toEqual(["#", "B"]);
    expect(letterSigns(["A1", "A2", "A3", "A4", "B1", "B2", "C1"]).map((s) => [s.letter, s.index])).toEqual([["A", 0], ["B", 4], ["C", 6]]);
  });
});
