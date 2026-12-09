import { useCallback, useEffect, useMemo, useState } from "react";
import { AlertTriangle, Check, CloudOff, FolderSearch, Globe, Loader2, RefreshCw, Search, UserRound } from "lucide-react";
import { useLanguage, useT, type TKey } from "../../i18n";
import { api, onEvent } from "../../lib/api";
import { guardDemo } from "../../lib/data";
import { cn, formatBytes, formatPlaytime } from "../../lib/format";
import { useLibrary } from "../../stores/library";
import { useNotifications } from "../../stores/notifications";
import { toast } from "../../stores/toast";
import type { Candidate, DetectStatus, ImportItem, LibraryScanReport, PlatformId, ScanEvent } from "../../types/api";
import { Button } from "../ui/Button";
import { EmptyState } from "../ui/Feedback";
import { Modal } from "../ui/Modal";
import { PlatformBadge } from "./PlatformBadge";

type Mode = "link" | "new";
interface Choice {
  selected: boolean;
  mode: Mode;
}
type InstallFilter = "all" | "installed" | "notInstalled";

const keyOf = (g: Candidate) => `${g.platformId}:${g.externalId}`;

function defaultChoice(g: Candidate): Choice {
  // New games are pre-selected; uncertain matches are never merged without the user.
  return { selected: !g.existing && !g.possibleMatch, mode: "link" };
}

const STATUS_STYLE: Record<DetectStatus, string> = {
  found: "border-success/30 bg-success/10 text-success",
  notInstalled: "border-line text-muted",
  disabled: "border-line text-muted line-through",
  unsupported: "border-warning/30 bg-warning/10 text-warning",
  error: "border-danger/30 bg-danger/10 text-danger",
};

/** Scan all launchers + review + import. Used in the import dialog and the setup wizard. */
export function ImportPanel({ onImported, listHeight = "max-h-[44vh]" }: { onImported?: () => void; listHeight?: string }) {
  const t = useT();
  const lang = useLanguage();
  const [report, setReport] = useState<LibraryScanReport | null>(null);
  const [progress, setProgress] = useState<ScanEvent | null>(null);
  const [scanning, setScanning] = useState(false);
  const [importing, setImporting] = useState(false);
  const [choices, setChoices] = useState<Record<string, Choice>>({});
  const [installFilter, setInstallFilter] = useState<InstallFilter>("all");
  const [platform, setPlatform] = useState<PlatformId | null>(null);
  const [search, setSearch] = useState("");

  const scan = useCallback(async () => {
    setScanning(true);
    setProgress(null);
    const stop = await onEvent<ScanEvent>("gv://library-scan", setProgress);
    try {
      const r = await api.libraryScan();
      setReport(r);
      setChoices(Object.fromEntries(r.games.map((g) => [keyOf(g), defaultChoice(g)])));
      if (r.cancelled) toast.info(t("import.cancelled"));
    } catch (e) {
      toast.error(e);
    } finally {
      stop();
      setScanning(false);
    }
  }, [t]);

  useEffect(() => {
    void scan();
  }, [scan]);

  const all = report?.games ?? [];
  const importable = useMemo(() => all.filter((g) => !g.existing), [all]);
  const visible = useMemo(() => {
    const q = search.trim().toLowerCase();
    return all.filter(
      (g) =>
        (installFilter === "all" || (installFilter === "installed") === g.installed) &&
        (!platform || g.platformId === platform) &&
        (!q || g.title.toLowerCase().includes(q)),
    );
  }, [all, installFilter, platform, search]);
  const selected = importable.filter((g) => choices[keyOf(g)]?.selected);
  const notInstalledCount = all.filter((g) => !g.installed).length;

  const setVisible = (value: boolean) =>
    setChoices((c) => {
      const next = { ...c };
      for (const g of visible) if (!g.existing) next[keyOf(g)] = { ...(next[keyOf(g)] ?? defaultChoice(g)), selected: value };
      return next;
    });

  const doImport = async () => {
    const items: ImportItem[] = selected.map((g) => ({
      platformId: g.platformId,
      externalId: g.externalId,
      linkToGameId: g.possibleMatch && choices[keyOf(g)]?.mode === "link" ? g.possibleMatch.gameId : null,
    }));
    setImporting(true);
    try {
      guardDemo();
      const r = await api.libraryImport(items);
      toast.success(t("import.done", { imported: r.imported, linked: r.linked }));
      useLibrary.getState().bump();
      void useNotifications.getState().reload();
      if (onImported) onImported();
      else await scan();
    } catch (e) {
      toast.error(e);
    } finally {
      setImporting(false);
    }
  };

  if (scanning && !report) {
    return (
      <div className="flex flex-col items-center justify-center py-14 text-center">
        <Loader2 className="size-7 animate-spin text-accent" />
        <p className="mt-4 text-sm font-medium">{t("import.scanning")}</p>
        {progress && (
          <>
            <p className="mt-1 text-xs text-muted">{t("import.scanningPlatform", { platform: t(`platforms.${progress.platformId}` as TKey) })}</p>
            <div className="mt-4 h-1.5 w-64 overflow-hidden rounded-full bg-elevated">
              <div
                className="h-full rounded-full bg-accent transition-[width] duration-300"
                style={{ width: `${((progress.index + 1) / Math.max(progress.count, 1)) * 100}%` }}
              />
            </div>
          </>
        )}
        <Button className="mt-6" size="sm" variant="ghost" onClick={() => void api.libraryScanCancel()}>
          {t("import.cancel")}
        </Button>
      </div>
    );
  }

  if (!report) return null;
  const steam = report.steam;

  return (
    <div>
      <div className="mb-3 flex flex-wrap items-center gap-1.5">
        {report.platforms.map((p) => (
          <button
            key={p.platformId}
            type="button"
            onClick={() => setPlatform((cur) => (cur === p.platformId || p.found === 0 ? null : p.platformId))}
            title={t(`import.status.${p.status}` as TKey)}
            className={cn(
              "inline-flex items-center gap-1.5 rounded-md border px-2 py-0.5 text-[11px] transition-colors",
              STATUS_STYLE[p.status],
              platform === p.platformId && "ring-2 ring-accent/60",
            )}
          >
            {t(`platforms.${p.platformId}` as TKey)}
            <span className="opacity-80">{p.status === "found" ? p.found : t(`import.statusShort.${p.status}` as TKey)}</span>
          </button>
        ))}
        <button type="button" onClick={() => void scan()} disabled={scanning} className="ml-auto inline-flex items-center gap-1 text-xs text-muted hover:text-fg">
          <RefreshCw className={cn("size-3.5", scanning && "animate-spin")} /> {t("import.rescan")}
        </button>
      </div>

      {steam && (
        <div className="mb-3 space-y-1.5 rounded-lg border border-line bg-bg-2/60 px-3 py-2 text-[11.5px] text-fg-2">
          <p className="flex flex-wrap items-center gap-x-3 gap-y-1">
            {steam.user && (
              <span className="inline-flex items-center gap-1">
                <UserRound className="size-3.5 text-muted" /> {t("import.steamUser", { name: steam.user.personaName || steam.user.steamId64 })}
              </span>
            )}
            <span className="inline-flex items-center gap-1">
              {steam.ownedSource === "webApi" ? <Globe className="size-3.5 text-success" /> : <CloudOff className="size-3.5 text-muted" />}
              {t(`import.owned.${steam.ownedSource}` as TKey)}
            </span>
          </p>
          {steam.ownedSource !== "webApi" && <p className="text-muted">{t("import.ownedHint")}</p>}
          {steam.webError && (
            <p className="flex items-center gap-1.5 text-warning">
              <AlertTriangle className="size-3.5 shrink-0" /> {t(`import.webError.${steam.webError}` as TKey)}
            </p>
          )}
          {steam.libraries
            .filter((l) => !l.accessible)
            .map((l) => (
              <p key={l.path} className="flex items-center gap-1.5 text-warning">
                <AlertTriangle className="size-3.5 shrink-0" /> {t("import.libraryInaccessible", { path: l.path })}
              </p>
            ))}
          {steam.appinfoUnsupported && <p className="text-warning">{t("import.appinfoUnsupported")}</p>}
          {steam.unreadableManifests > 0 && <p className="text-warning">{t("import.unreadable", { n: steam.unreadableManifests })}</p>}
        </div>
      )}

      {all.length === 0 ? (
        <EmptyState
          compact
          icon={<FolderSearch />}
          title={t("import.noGames")}
          text={t("import.noGamesHint")}
          action={<Button icon={<RefreshCw className="size-4" />} onClick={() => void scan()}>{t("import.rescan")}</Button>}
        />
      ) : (
        <>
          <div className="mb-2 flex flex-wrap items-center gap-2 text-xs">
            <div className="flex rounded-lg border border-line p-0.5">
              {(["all", "installed", "notInstalled"] as const).map((f) => (
                <button
                  key={f}
                  type="button"
                  onClick={() => setInstallFilter(f)}
                  className={cn("rounded-md px-2.5 py-1", installFilter === f ? "bg-elevated text-fg" : "text-muted hover:text-fg")}
                >
                  {t(`import.filter.${f}` as TKey)}
                  {f === "notInstalled" && notInstalledCount > 0 && <span className="ml-1 opacity-70">{notInstalledCount}</span>}
                </button>
              ))}
            </div>
            <label className="relative flex-1">
              <Search className="pointer-events-none absolute top-1/2 left-2.5 size-3.5 -translate-y-1/2 text-muted" />
              <input
                value={search}
                onChange={(e) => setSearch(e.target.value)}
                placeholder={t("import.search")}
                className="h-8 w-full rounded-lg border border-line bg-bg-2 pr-2 pl-8 text-xs outline-none focus:border-accent/60"
              />
            </label>
            <button type="button" className="text-accent-2 hover:underline" onClick={() => setVisible(true)}>
              {t("import.selectAll")}
            </button>
            <button type="button" className="text-muted hover:text-fg" onClick={() => setVisible(false)}>
              {t("import.selectNone")}
            </button>
          </div>
          <ul className={cn("-mx-1 space-y-1 overflow-y-auto px-1", listHeight)}>
            {visible.map((g) => {
              const k = keyOf(g);
              const c = choices[k] ?? defaultChoice(g);
              const disabled = !!g.existing;
              return (
                <li
                  key={k}
                  style={{ contentVisibility: "auto", containIntrinsicSize: "52px" }}
                  className={cn(
                    "flex items-center gap-3 rounded-lg border px-3 py-2",
                    c.selected && !disabled ? "border-accent/40 bg-accent/8" : "border-line bg-bg-2/50",
                  )}
                >
                  <input
                    type="checkbox"
                    aria-label={g.title}
                    disabled={disabled}
                    checked={disabled || c.selected}
                    onChange={(e) => setChoices((s) => ({ ...s, [k]: { ...c, selected: e.target.checked } }))}
                    className="size-4 shrink-0 accent-[var(--gv-accent)]"
                  />
                  <PlatformBadge platform={g.platformId} />
                  <div className="min-w-0 flex-1">
                    <p className="truncate text-[13px] font-medium">{g.title}</p>
                    <p className="truncate text-[11px] text-muted" title={g.installDir ?? undefined}>
                      {g.installed ? t("status.installed") : t("status.notInstalled")}
                      {g.sizeBytes ? ` · ${formatBytes(g.sizeBytes, lang)}` : ""}
                      {g.playtimeMinutes ? ` · ${t("import.playtime", { time: formatPlaytime(g.playtimeMinutes * 60, lang) })}` : ""}
                      {g.installDir ? ` · ${g.installDir}` : ""}
                    </p>
                  </div>
                  {g.existing && (
                    <span className="inline-flex shrink-0 items-center gap-1 text-[11px] text-success">
                      <Check className="size-3.5" /> {t("import.alreadyImported")}
                    </span>
                  )}
                  {g.possibleMatch && (
                    <div className="flex shrink-0 flex-col items-end gap-1">
                      <span className="text-[11px] text-warning">{t("import.possibleMatch", { title: g.possibleMatch.title })}</span>
                      {c.selected && (
                        <select
                          value={c.mode}
                          onChange={(e) => setChoices((s) => ({ ...s, [k]: { ...c, mode: e.target.value as Mode } }))}
                          className="rounded-md border border-line bg-bg-2 px-2 py-0.5 text-[11px]"
                        >
                          <option value="link">{t("import.linkTo", { title: g.possibleMatch.title })}</option>
                          <option value="new">{t("import.createNew")}</option>
                        </select>
                      )}
                    </div>
                  )}
                </li>
              );
            })}
            {visible.length === 0 && <li className="py-6 text-center text-xs text-muted">{t("import.nothingVisible")}</li>}
          </ul>
          <p className="mt-3 text-[11px] text-muted">{t("import.rescanHint")}</p>
          <div className="mt-4 flex justify-end">
            <Button variant="primary" loading={importing} disabled={selected.length === 0 || scanning} onClick={() => void doImport()}>
              {selected.length === 0
                ? t("import.nothingSelected")
                : selected.length === 1
                  ? t("import.importOne")
                  : t("import.importN", { n: selected.length })}
            </Button>
          </div>
        </>
      )}
    </div>
  );
}

/** Adds a Roblox experience by link – Roblox itself has no list of games. */
export function RobloxAdd({ onAdded }: { onAdded?: () => void }) {
  const t = useT();
  const [value, setValue] = useState("");
  const [busy, setBusy] = useState(false);
  const add = async () => {
    if (!value.trim()) return;
    setBusy(true);
    try {
      guardDemo();
      await api.robloxAdd(value.trim());
      setValue("");
      useLibrary.getState().bump();
      toast.success(t("import.robloxAdded"));
      onAdded?.();
    } catch (e) {
      toast.error(e);
    } finally {
      setBusy(false);
    }
  };
  return (
    <div className="mt-5 rounded-lg border border-line bg-bg-2/60 p-3">
      <div className="mb-2 flex items-center gap-2 text-[13px] font-medium">
        <PlatformBadge platform="roblox" /> {t("import.robloxTitle")}
      </div>
      <p className="mb-2 text-[11.5px] text-muted">{t("import.robloxHint")}</p>
      <div className="flex gap-2">
        <input
          value={value}
          onChange={(e) => setValue(e.target.value)}
          onKeyDown={(e) => {
            if (e.key === "Enter") void add();
          }}
          placeholder="https://www.roblox.com/games/…"
          className="h-9 min-w-0 flex-1 rounded-lg border border-line bg-bg px-3 text-[13px] outline-none focus:border-accent"
        />
        <Button loading={busy} disabled={!value.trim()} onClick={() => void add()}>
          {t("import.robloxAdd")}
        </Button>
      </div>
    </div>
  );
}

export function ImportDialog({ onClose }: { onClose: () => void }) {
  const t = useT();
  return (
    <Modal open onClose={onClose} title={t("import.title")} width="lg">
      <ImportPanel onImported={onClose} />
      <RobloxAdd />
    </Modal>
  );
}
