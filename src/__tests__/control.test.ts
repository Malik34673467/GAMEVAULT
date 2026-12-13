import { describe, expect, it } from "vitest";
import { classify } from "../components/mirror/PhoneControl";
import { modErrorText } from "../lib/mods";

const size = { w: 400, h: 800 };

describe("phone control gestures", () => {
  it("short click without movement is a tap", () => {
    expect(classify([[0.5, 0.5, 0], [0.501, 0.5, 90]], size)).toEqual({ type: "tap", x: 0.5, y: 0.5 });
  });
  it("holding still is a long press", () => {
    expect(classify([[0.2, 0.3, 0], [0.2, 0.3, 800]], size)).toMatchObject({ type: "long", ms: 800 });
  });
  it("moving is a swipe with relative times", () => {
    const g = classify([[0.5, 0.8, 1000], [0.5, 0.6, 1100], [0.5, 0.2, 1300]], size);
    expect(g?.type).toBe("swipe");
    expect((g as unknown as { points: number[][] }).points.map((p) => p[2])).toEqual([0, 100, 300]);
  });
});

describe("mod errors", () => {
  it("known reasons get a text, unknown ones none", () => {
    const t = (k: string) => `T:${k}`;
    expect(modErrorText({ reason: "mod_conflict" }, t as never)).toBe("T:modImport.err.mod_conflict");
    expect(modErrorText({ reason: "something" }, t as never)).toBeNull();
  });
});
