import { describe, expect, it } from "vitest";
import { groupMods, modKey } from "../lib/mods";
import type { ModEntry } from "../types/api";

const m = (name: string, folderId: number, enabled = true, isDir = false): ModEntry => ({
  folderId,
  folder: `F${folderId}`,
  name,
  enabled,
  isDir,
  sizeBytes: 10,
  modifiedAt: null,
  notes: null,
  version: null,
  loader: null,
  modId: null,
  dependencies: [],
  missingDependencies: [], isNew: false, replacesOriginal: false,
});

describe("mod grouping", () => {
  it("joins parts of one mod across folders", () => {
    expect(modKey("ArchiveXL")).toBe(modKey("ArchiveXL.archive"));
    expect(modKey("Trainer.asi")).toBe(modKey("Trainer.ini"));
    expect(modKey("Better Horses-1234-1-0-1700000000.zip")).toBe(modKey("Better Horses"));
    expect(modKey("ScriptHookVDotNet3.dll")).toBe(modKey("ScriptHookVDotNet.asi"));
    expect(modKey("audioware.disabled")).toBe(modKey("Audioware"));
    expect(modKey("GTA5-2")).not.toBe(modKey("GTA5"));
  });

  it("builds groups with a combined state", () => {
    const groups = groupMods([
      m("ArchiveXL", 1, true, true),
      m("ArchiveXL", 2, false, true),
      m("ArchiveXL.archive", 3),
      m("Codeware", 1, true, true),
    ]);
    expect(groups).toHaveLength(2);
    const axl = groups.find((g) => g.name === "ArchiveXL")!;
    expect(axl.parts).toHaveLength(3);
    expect(axl.enabled).toBeNull();
    expect(groups.find((g) => g.name === "Codeware")!.enabled).toBe(true);
  });
});
