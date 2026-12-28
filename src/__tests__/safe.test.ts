import { describe, expect, it } from "vitest";
import { dialDistance, newCombination, NUMBERS, tremble } from "../lib/safe";
import { clickCounter, codeStep, CODE_LENGTH, isFriday13, secretWord, ShakeMeter } from "../stores/secrets";

describe("safe cracker", () => {
  it("measures the short way round", () => {
    expect(dialDistance(58, 2)).toBe(4);
    expect(dialDistance(0, 30)).toBe(30);
    expect(dialDistance(7, 7)).toBe(0);
  });
  it("trembles more the closer it gets", () => {
    const row = [12, 9, 6, 3, 1, 0].map((d) => tremble(20 + d, 20));
    expect(row[0]).toBe(0);
    expect(row.at(-1)).toBe(1);
    expect([...row].sort((a, b) => a - b)).toEqual(row);
  });
  it("never puts two numbers next to each other", () => {
    for (let i = 0; i < 200; i++) {
      const [a, b, c] = newCombination();
      for (const n of [a, b, c]) expect(n).toBeLessThan(NUMBERS);
      expect(dialDistance(0, a)).toBeGreaterThanOrEqual(10);
      expect(dialDistance(a, b)).toBeGreaterThanOrEqual(10);
      expect(dialDistance(b, c)).toBeGreaterThanOrEqual(10);
    }
  });
});

describe("hidden extras", () => {
  const type = (keys: string[]) => keys.reduce(codeStep, 0);
  const code = ["ArrowUp", "ArrowUp", "ArrowDown", "ArrowDown", "ArrowLeft", "ArrowRight", "ArrowLeft", "ArrowRight", "b", "a"];
  it("know the code", () => {
    expect(type(code)).toBe(CODE_LENGTH);
    expect(type(["ArrowUp", ...code])).toBe(CODE_LENGTH);
    expect(type([...code.slice(0, 8), "B", "A"])).toBe(CODE_LENGTH);
    expect(type([...code.slice(0, 8), "x", "b", "a"])).toBe(0);
    expect(type(["ArrowUp", "ArrowDown", ...code])).toBe(CODE_LENGTH);
  });
  it("count only quick clicks", () => {
    let hits = 0;
    const click = clickCounter(3, () => hits++);
    click();
    click();
    expect(hits).toBe(0);
    click();
    expect(hits).toBe(1);
    click();
    expect(hits).toBe(1);
  });
  it("listen for the weather", () => {
    expect(secretWord(" Regen ")).toBe("rain");
    expect(secretWord("Gravity")).toBe("gravity");
    expect(secretWord("1985")).toBe("crt");
    expect(secretWord("Forza 1985")).toBeNull();
    expect(secretWord("Regenbogen")).toBeNull();
  });
});

describe("window movements", () => {
  const run = (way: (ms: number) => number, ms: number) => {
    const m = new ShakeMeter();
    let hits = 0;
    for (let t = 0; t <= ms; t += 16) if (m.push(way(t), t)) hits++;
    return hits;
  };
  it("notices shaking, but not moving, trembling or slow swinging", () => {
    expect(run((t) => 400 + 160 * Math.sin((t / 1000) * 2 * Math.PI * 3), 2000)).toBeGreaterThan(0);
    expect(run((t) => 100 + t, 2000)).toBe(0);
    expect(run((t) => 400 + 12 * Math.sin((t / 1000) * 2 * Math.PI * 5), 3000)).toBe(0);
    expect(run((t) => 400 + 300 * Math.sin((t / 1000) * 2 * Math.PI * 0.8), 6000)).toBe(0);
  });
  it("knows the day", () => {
    expect(isFriday13(new Date(2026, 1, 13))).toBe(true);
    expect(isFriday13(new Date(2026, 1, 12))).toBe(false);
    expect(isFriday13(new Date(2026, 0, 13))).toBe(false);
  });
});
