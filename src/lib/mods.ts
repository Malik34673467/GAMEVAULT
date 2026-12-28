import type { TKey } from "../i18n";
import type { ModEntry } from "../types/api";

/** Loader families whose files have different names but belong together. */
const FAMILIES: [RegExp, string][] = [
  [/^scripthookvdotnet/, "scripthookvdotnet"],
  [/^scripthookrdr2dotnet/, "scripthookrdr2dotnet"],
  [/^reshade/, "reshade"],
  [/^enb(series|local)/, "enb"],
  [/^menyoo/, "menyoo"],
];

/**
 * Key that joins the parts of one mod: "ArchiveXL" (folder in red4ext\plugins),
 * "ArchiveXL" (folder in r6\scripts) and "ArchiveXL.archive" belong together, as do
 * "Trainer.asi" and "Trainer.ini". Nexus download suffixes ("-1234-1-0-1700000000")
 * and ".disabled" are ignored.
 */
export function modKey(name: string): string {
  let n = name.toLowerCase().replace(/\.disabled$/, "");
  const dot = n.indexOf(".");
  if (dot > 0) n = n.slice(0, dot);
  const segs = n.split("-");
  let trailing = 0;
  for (let i = segs.length - 1; i > 0 && /^\d+$/.test(segs[i] ?? ""); i--) trailing++;
  if (trailing >= 3) n = segs.slice(0, segs.length - trailing).join("-");
  const key = n.replace(/[^a-z0-9]/g, "");
  for (const [re, family] of FAMILIES) if (re.test(key)) return family;
  return key || name.toLowerCase();
}

export interface ModGroup {
  key: string;
  name: string;
  parts: ModEntry[];
  /** true = all on, false = all off, null = mixed */
  enabled: boolean | null;
  sizeBytes: number;
  notes: string | null;
  modifiedAt: string | null;
  version: string | null;
  loader: string | null;
  missingDependencies: string[];
  isNew: boolean;
  /** A part overwrote a file of the game: the mod cannot be switched off here. */
  locked: boolean;
}

function displayName(parts: ModEntry[]): string {
  const dir = parts.find((p) => p.isDir);
  const base = dir ?? parts[0]!;
  const n = base.name.replace(/\.disabled$/i, "");
  if (base.isDir) return n;
  const dot = n.indexOf(".");
  return dot > 0 ? n.slice(0, dot) : n;
}

export function groupMods(mods: ModEntry[]): ModGroup[] {
  const map = new Map<string, ModEntry[]>();
  for (const m of mods) {
    const k = modKey(m.name);
    const list = map.get(k);
    if (list) list.push(m);
    else map.set(k, [m]);
  }
  const groups: ModGroup[] = [];
  for (const [key, parts] of map) {
    const on = parts.filter((p) => p.enabled).length;
    groups.push({
      key,
      name: displayName(parts),
      parts,
      enabled: on === parts.length ? true : on === 0 ? false : null,
      sizeBytes: parts.reduce((s, p) => s + p.sizeBytes, 0),
      notes: parts.find((p) => p.notes)?.notes ?? null,
      modifiedAt: parts.map((p) => p.modifiedAt).filter((x): x is string => !!x).sort().at(-1) ?? null,
      version: parts.find((p) => p.version)?.version ?? null,
      loader: parts.find((p) => p.loader)?.loader ?? null,
      missingDependencies: [...new Set(parts.flatMap((p) => p.missingDependencies ?? []))],
      isNew: parts.some((p) => p.isNew),
      locked: parts.some((p) => p.replacesOriginal),
    });
  }
  return groups.sort((a, b) => a.name.localeCompare(b.name, undefined, { sensitivity: "base" }));
}

const MOD_ERRORS = ["mod_conflict", "no_mod_folder", "game_running", "archive_broken", "encrypted", "too_large", "too_many_entries", "empty"] as const;

/** A readable text for mod install errors (falls back to the technical message). */
export function modErrorText(e: unknown, t: (k: TKey) => string): string | null {
  const reason = (e as { reason?: string })?.reason;
  return MOD_ERRORS.find((r) => r === reason) ? t(`modImport.err.${reason as (typeof MOD_ERRORS)[number]}`) : null;
}
