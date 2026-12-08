import { describe, expect, it } from "vitest";
import de from "../i18n/de";
import en from "../i18n/en";
import { allKeys, translate } from "../i18n";

describe("i18n", () => {
  it("German and English have exactly the same keys", () => {
    expect(allKeys(en).sort()).toEqual(allKeys(de).sort());
  });

  it("no text is empty", () => {
    for (const dict of [de, en]) {
      for (const key of allKeys(dict)) expect(translate(dict === de ? "de" : "en", key)).not.toBe("");
    }
  });

  it("placeholders match between languages", () => {
    const ph = (s: string) => (s.match(/\{\w+\}/g) ?? []).sort().join();
    for (const key of allKeys(de)) expect(ph(translate("en", key)), key).toBe(ph(translate("de", key)));
  });

  it("interpolates parameters", () => {
    expect(translate("de", "library.gameCount", { n: 3 })).toBe("3 Spiele");
    expect(translate("en", "form.added", { title: "Hades" })).toBe("“Hades” was added.");
  });

  it("every backend error reason has a text", () => {
    const reasons = ["empty", "too_long", "too_many", "not_absolute", "not_found", "not_a_file", "not_executable",
      "invalid_date", "out_of_range", "already_exists", "unsupported_image", "file_too_large", "missing",
      "not_in_collection", "no_launch_profile", "executable_missing", "working_dir_missing", "spawn_failed",
      "invalid_setting_value", "needs_admin", "bad_executable", "unsupported_uri", "invalid_link", "launcher_unavailable"];
    for (const r of reasons) expect(translate("de", `errors.reasons.${r}`)).not.toBe(`errors.reasons.${r}`);
  });
});
