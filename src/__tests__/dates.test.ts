import { describe, expect, it } from "vitest";
import { addDays, daysBetween, keysBetween, presetRange, weekStart } from "../lib/dates";

describe("local day helpers", () => {
  it("builds ranges for presets", () => {
    const now = new Date(2026, 11, 8, 15, 0);
    expect(presetRange("today", now)).toEqual({ from: "2026-12-08", to: "2026-12-08" });
    expect(presetRange("7d", now)).toEqual({ from: "2026-12-02", to: "2026-12-08" });
    expect(presetRange("12m", now)).toEqual({ from: "2025-12-09", to: "2026-12-08" });
    expect(presetRange("all", now)).toEqual({ from: null, to: null });
  });

  it("handles month and year boundaries", () => {
    expect(addDays("2026-12-31", 1)).toBe("2027-01-01");
    expect(addDays("2024-03-01", -1)).toBe("2024-02-29");
    expect(daysBetween("2026-11-01", "2026-11-30")).toBe(30);
  });

  it("uses Monday as start of the week", () => {
    expect(weekStart("2026-11-08")).toBe("2026-11-02"); // Sunday
    expect(weekStart("2026-11-02")).toBe("2026-11-02"); // Monday
  });

  it("fills every period of a range", () => {
    expect(keysBetween("2026-11-29", "2026-12-02", "day")).toEqual(["2026-11-29", "2026-11-30", "2026-12-01", "2026-12-02"]);
    expect(keysBetween("2026-11-01", "2026-11-15", "week")).toEqual(["2026-10-26", "2026-11-02", "2026-11-09"]);
    expect(keysBetween("2026-11-20", "2027-01-05", "month")).toEqual(["2026-11", "2026-12", "2027-01"]);
  });
});
