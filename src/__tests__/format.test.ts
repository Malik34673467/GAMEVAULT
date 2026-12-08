import { describe, expect, it } from "vitest";
import { formatBytes, formatPlaytime, formatRelative, initials } from "../lib/format";

describe("formatting", () => {
  it("formats playtime", () => {
    expect(formatPlaytime(0, "de")).toBe("Noch nicht gespielt");
    expect(formatPlaytime(20, "en")).toBe("1 min");
    expect(formatPlaytime(5400, "de")).toBe("1 Std. 30 Min.");
    expect(formatPlaytime(7200, "en")).toBe("2 h");
  });

  it("formats relative dates", () => {
    const now = Date.parse("2026-12-08T12:00:00Z");
    expect(formatRelative(null, "de", now)).toBe("Nie");
    expect(formatRelative("2026-12-08T11:30:00Z", "en", now)).toBe("30 min ago");
    expect(formatRelative("2026-12-07T10:00:00Z", "de", now)).toBe("Gestern");
  });

  it("formats sizes and initials", () => {
    expect(formatBytes(1536, "en")).toBe("1.5 KB");
    expect(formatBytes(null, "en")).toBe("—");
    expect(initials("The Witcher 3")).toBe("TW");
    expect(initials("Celeste")).toBe("CE");
  });
});
