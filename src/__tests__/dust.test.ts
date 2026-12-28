import { describe, expect, it } from "vitest";
import { dustLevel, WipeGrid } from "../lib/dust";

const now = Date.parse("2026-12-28T12:00:00Z");
const ago = (days: number) => new Date(now - days * 86_400_000).toISOString();

describe("dust", () => {
  it("settles after two months and gets thicker", () => {
    expect(dustLevel({ lastPlayedAt: ago(10), addedAt: ago(900) }, now)).toBe(0);
    const some = dustLevel({ lastPlayedAt: ago(90), addedAt: ago(900) }, now);
    const more = dustLevel({ lastPlayedAt: ago(300), addedAt: ago(900) }, now);
    expect(some).toBeGreaterThan(0);
    expect(more).toBeGreaterThan(some);
    expect(dustLevel({ lastPlayedAt: ago(4000), addedAt: ago(4000) }, now)).toBe(1);
  });
  it("counts from the day a game was added if it was never played", () => {
    expect(dustLevel({ lastPlayedAt: null, addedAt: ago(5) }, now)).toBe(0);
    expect(dustLevel({ lastPlayedAt: null, addedAt: ago(200) }, now)).toBeGreaterThan(0);
  });
  it("is gone after a few strokes, not after crossing once", () => {
    const g = new WipeGrid();
    expect(g.touch([0, 0.5], [1, 0.5])).toBe(false);
    let done = false;
    for (const y of [0.05, 0.2, 0.35, 0.65, 0.8]) done = g.touch([0, y], [0.99, y]);
    expect(done).toBe(true);
  });
});
