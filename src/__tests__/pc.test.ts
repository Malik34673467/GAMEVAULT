import { describe, expect, it } from "vitest";
import { translate } from "../i18n";
import { DEFAULT_SETTINGS } from "../stores/settings";
import { HW_WIDGETS } from "../types/api";

describe("PC section (Phase 10)", () => {
  it("shows every hardware card by default", () => {
    expect(DEFAULT_SETTINGS.hwWidgets).toEqual(HW_WIDGETS);
    expect(DEFAULT_SETTINGS.hwHistory).toBe(false);
  });

  it("has texts for every card, category and cleanup group in both languages", () => {
    const keys = [
      ...HW_WIDGETS.map((w) => `hw.widgets.${w}`),
      ...["games", "programs", "videos", "images", "documents", "downloads", "temp", "other"].map((c) => `storage.cat.${c}`),
      "storage.group.temp",
      "storage.group.thumbs",
      "storage.kind.ssd",
      "storage.kind.hdd",
      "storage.kind.unknown",
    ];
    for (const lang of ["de", "en"] as const) {
      for (const k of keys) expect(translate(lang, k)).not.toBe(k);
    }
  });

  it("says 'not available' instead of inventing a value", () => {
    expect(translate("de", "hw.na")).toBe("nicht verfügbar");
    expect(translate("en", "hw.na")).toBe("not available");
  });
});
