import { beforeEach, describe, expect, it } from "vitest";
import { greetingFor, seasonFor, takeGreeting } from "../lib/seasons";

const on = (m: number, d: number, y = 2026) => new Date(y, m - 1, d, 12);

describe("seasons", () => {
  it("go by the date", () => {
    expect(seasonFor("auto", on(12, 1))).toBe("winter");
    expect(seasonFor("auto", on(12, 30))).toBe("winter");
    expect(seasonFor("auto", on(12, 31))).toBe("newyear");
    expect(seasonFor("auto", on(1, 2))).toBe("newyear");
    expect(seasonFor("auto", on(1, 3))).toBe("winter");
    expect(seasonFor("auto", on(2, 29, 2028))).toBe("winter");
    expect(seasonFor("auto", on(3, 1))).toBeNull();
    expect(seasonFor("auto", on(10, 19))).toBeNull();
    expect(seasonFor("auto", on(10, 31))).toBe("halloween");
    expect(seasonFor("auto", on(11, 2))).toBeNull();
  });
  it("can be fixed or switched off", () => {
    expect(seasonFor("halloween", on(7, 1))).toBe("halloween");
    expect(seasonFor("off", on(12, 31))).toBeNull();
    expect(greetingFor("off", on(12, 31))).toBeNull();
  });
  describe("greetings", () => {
    const store = new Map<string, string>();
    beforeEach(() => {
      store.clear();
      globalThis.localStorage = { getItem: (k: string) => store.get(k) ?? null, setItem: (k: string, v: string) => void store.set(k, v) } as unknown as Storage;
    });
    it("come once a year", () => {
      expect(takeGreeting("auto", on(12, 31))).toBe("newYearEve");
      expect(takeGreeting("auto", on(12, 31))).toBeNull();
      expect(takeGreeting("auto", on(1, 1, 2027))).toBe("newYear");
      expect(takeGreeting("auto", on(1, 2, 2027))).toBeNull();
      expect(takeGreeting("auto", on(5, 5))).toBeNull();
      expect(takeGreeting("auto", on(12, 31, 2027))).toBe("newYearEve");
    });
  });
});
