import { clear } from "../lib/canvas";
import { describe, expect, it } from "vitest";
import { moonPhase, skyAt, sunTimes } from "../lib/sky";

describe("sky", () => {
  // Berlin: 21 June 04:43–21:33 (summer time), 21 December 08:15–15:54.
  it("knows long summer and short winter days", () => {
    const june = sunTimes(new Date(2026, 5, 21), 120, 60);
    expect(Math.abs(june.rise - 4.72)).toBeLessThan(0.35);
    expect(Math.abs(june.set - 21.55)).toBeLessThan(0.35);
    const dec = sunTimes(new Date(2026, 11, 21), 60, 60);
    expect(Math.abs(dec.rise - 8.25)).toBeLessThan(0.35);
    expect(Math.abs(dec.set - 15.9)).toBeLessThan(0.35);
  });

  it("has stars at night, a sun by day and red light in between", () => {
    const sun = { rise: 7, set: 17 };
    expect(skyAt(1, sun)).toMatchObject({ stars: 1, sun: null, glow: 0 });
    expect(skyAt(1, sun).moon).toBeCloseTo(8 / 14);
    expect(skyAt(12, sun)).toMatchObject({ stars: 0, sun: 0.5, moon: null, glow: 0 });
    expect(skyAt(17, sun).glow).toBe(1);
  });

  it("changes without jumps", () => {
    const sun = { rise: 7, set: 17 };
    const red = (h: number) => parseInt(skyAt(h, sun).bottom.slice(1, 3), 16);
    for (let h = 0; h < 24; h += 0.05) expect(Math.abs(red(h + 0.05) - red(h))).toBeLessThan(14);
  });

  it("calculates the moon", () => {
    expect(Math.abs(moonPhase(new Date(Date.UTC(2024, 0, 25, 17, 54))) - 0.5)).toBeLessThan(0.03);
  });
});

describe("see-through colours", () => {
  it("keeps the colour", () => {
    expect(clear("#fff3cf")).toBe("#fff3cf00");
    expect(clear("rgb(240 130 40 / 0.5)")).toBe("rgb(240 130 40 / 0)");
    expect(clear("red")).toBe("transparent");
  });
});
