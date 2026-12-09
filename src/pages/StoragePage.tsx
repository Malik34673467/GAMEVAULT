// Storage Manager (Phase 10): drives, folder analysis, game sizes, safe cleanup
// and alerts. The analysis only reads; cleanup shows everything first and only
// moves the confirmed entries into the Recycle Bin.

import { useCallback, useEffect, useMemo, useState } from "react";
import { AlertTriangle, BellRing, Broom, FolderOpen, FolderSearch, Gamepad2, HardDrive, Loader2, Ruler, Square, Usb } from "lucide-react";
import { useLanguage, useT, type TKey } from "../i18n";
import { api, hasBackend, onEvent, pickFolder } from "../lib/api";
import { cn, formatBytes, formatDate } from "../lib/format";
import { useSettings } from "../stores/settings";
import { toast } from "../stores/toast";
import type { CleanupGroup, Drive, GameStorage, ScanProgress, ScanResult, StorageAlert } from "../types/api";
import { Button } from "../components/ui/Button";
import { Badge } from "../components/ui/Feedback";
import { Select, Toggle } from "../components/ui/Form";
import { Modal } from "../components/ui/Modal";

export function StoragePage() {
  const t = useT();
  const [drives, setDrives] = useState<Drive[] | null>(null);
  const [alerts, setAlerts] = useState<StorageAlert[]>([]);
  const [scanPath, setScanPath] = useState<string | null>(null);

  const reloadDrives = useCallback(() => {
    api.storageDrives().then(setDrives).catch(() => setDrives([]));
    api.storageAlerts().then(setAlerts).catch(() => setAlerts([]));
  }, []);
  useEffect(reloadDrives, [reloadDrives]);

  return (
    <div className="mx-auto max-w-6xl space-y-8 pb-12">
      <header>
        <h1 className="text-[26px] font-bold tracking-tight">{t("storage.title")}</h1>
        <p className="mt-1 text-sm text-fg-2">{t("storage.subtitle")}</p>
      </header>

      {alerts.length > 0 && <AlertList alerts={alerts} />}

      <section>
        <h2 className="mb-3 text-[17px] font-semibold">{t("storage.drives")}</h2>
        <div className="grid grid-cols-1 gap-3 md:grid-cols-2 xl:grid-cols-3">
          {drives?.map((d) => <DriveCard key={d.mount} drive={d} onAnalyze={() => setScanPath(d.mount)} />)}
          {drives?.length === 0 && <p className="text-sm text-muted">{t("storage.noDrives")}</p>}
        </div>
      </section>

      <Analysis path={scanPath} setPath={setScanPath} />
      <GameSizes />
      <Cleanup onDone={reloadDrives} />
      <AlertSettings />
    </div>
  );
}

// ----- Drives ------------------------------------------------------------------

function DriveCard({ drive, onAnalyze }: { drive: Drive; onAnalyze: () => void }) {
  const t = useT();
  const lang = useLanguage();
  const values = useSettings((s) => s.values);
  const low = drive.free < values.storageMinFreeGb * 1e9 || 100 - drive.usedPct < values.storageMinFreePct;
  return (
    <div className="rounded-xl border border-line bg-card p-4">
      <div className="mb-3 flex items-center gap-2.5">
        <span className="grid size-9 place-items-center rounded-lg bg-accent/12 text-accent">{drive.removable ? <Usb className="size-4" /> : <HardDrive className="size-4" />}</span>
        <div className="min-w-0 flex-1">
          <p className="truncate text-[15px] font-semibold">
            {drive.mount} {drive.name && drive.name !== drive.mount && <span className="font-normal text-muted">· {drive.name}</span>}
          </p>
          <p className="text-[11px] text-muted">
            {drive.fileSystem || "–"} · {t(`storage.kind.${drive.kind}` as TKey)}
            {drive.removable && ` · ${t("storage.removable")}`}
          </p>
        </div>
        {low && (
          <Badge tone="warning" className="gap-1">
            <AlertTriangle className="size-3" />
            {t("storage.low")}
          </Badge>
        )}
      </div>
      <div
        className="h-2.5 overflow-hidden rounded-full bg-bg-2"
        role="meter"
        aria-valuemin={0}
        aria-valuemax={100}
        aria-valuenow={Math.round(drive.usedPct)}
        aria-label={t("storage.usedOf", { used: formatBytes(drive.used, lang), total: formatBytes(drive.total, lang) })}
      >
        <div className={cn("h-full rounded-full", low ? "bg-warning" : "bg-accent")} style={{ width: `${Math.min(100, drive.usedPct)}%` }} />
      </div>
      <div className="mt-2 flex items-baseline justify-between text-xs">
        <span className="text-fg-2">{t("storage.freeOf", { free: formatBytes(drive.free, lang), total: formatBytes(drive.total, lang) })}</span>
        <span className="text-muted tabular-nums">{drive.usedPct.toFixed(0)} %</span>
      </div>
      <Button size="sm" variant="ghost" className="mt-3 -ml-2" icon={<FolderSearch className="size-4" />} onClick={onAnalyze}>
        {t("storage.analyze")}
      </Button>
    </div>
  );
}

function AlertList({ alerts }: { alerts: StorageAlert[] }) {
  const t = useT();
  const lang = useLanguage();
  return (
    <div className="space-y-2">
      {alerts.map((a) => (
        <div key={a.mount + a.kind} className="flex items-start gap-3 rounded-xl border border-warning/30 bg-warning/10 px-4 py-3 text-sm">
          <AlertTriangle className="mt-0.5 size-4 shrink-0 text-warning" />
          <p>
            <span className="font-semibold">{a.mount}</span>{" "}
            {a.kind === "fast_growth"
              ? t("storage.alertGrowth", { size: formatBytes(a.detail, lang), free: formatBytes(a.free, lang) })
              : t("storage.alertLow", { free: formatBytes(a.free, lang) })}
          </p>
        </div>
      ))}
    </div>
  );
}

// ----- Folder analysis ---------------------------------------------------------

function Analysis({ path, setPath }: { path: string | null; setPath: (p: string | null) => void }) {
  const t = useT();
  const lang = useLanguage();
  const [running, setRunning] = useState(false);
  const [progress, setProgress] = useState<ScanProgress | null>(null);
  const [result, setResult] = useState<ScanResult | null>(null);

  useEffect(() => {
    const stops: Array<() => void> = [];
    void onEvent<ScanProgress>("gv://storage-scan", setProgress).then((s) => stops.push(s));
    void onEvent<ScanResult>("gv://storage-scan-done", (r) => {
      setResult(r);
      setRunning(false);
      setProgress(null);
      if (r.cancelled) toast.info(t("storage.scanCancelled"));
    }).then((s) => stops.push(s));
    void onEvent<string>("gv://storage-scan-failed", () => {
      setRunning(false);
      setProgress(null);
      toast.warning(t("storage.scanFailed"));
    }).then((s) => stops.push(s));
    api.storageScanRunning().then(setRunning).catch(() => undefined);
    return () => stops.forEach((s) => s());
  }, [t]);

  const start = useCallback(
    async (p: string) => {
      setResult(null);
      setProgress(null);
      try {
        await api.storageScanStart(p);
        setRunning(true);
      } catch (e) {
        toast.error(e);
      }
    },
    [],
  );

  // A drive card asked for an analysis.
  useEffect(() => {
    if (path && !running) void start(path);
    // Only when the requested path changes.
  }, [path]);

  const choose = async () => {
    const p = await pickFolder();
    if (p) {
      setPath(p);
      if (p === path) void start(p);
    }
  };

  const maxCat = Math.max(1, ...(result?.categories.map((c) => c.bytes) ?? [1]));
  const maxChild = Math.max(1, ...(result?.children.map((c) => c.bytes) ?? [1]));

  return (
    <section className="rounded-xl border border-line bg-card p-5">
      <div className="mb-4 flex flex-wrap items-start justify-between gap-3">
        <div>
          <h2 className="text-[17px] font-semibold">{t("storage.analysis")}</h2>
          <p className="text-xs text-muted">{t("storage.analysisHint")}</p>
        </div>
        <div className="flex gap-2">
          <Button size="sm" icon={<FolderOpen className="size-4" />} onClick={() => void choose()} disabled={running}>
            {t("storage.chooseFolder")}
          </Button>
          {running && (
            <Button size="sm" variant="danger" icon={<Square className="size-3.5" />} onClick={() => api.storageScanCancel().catch(toast.error)}>
              {t("storage.cancel")}
            </Button>
          )}
        </div>
      </div>

      {running && (
        <div className="rounded-lg bg-bg-2 px-4 py-3 text-xs">
          <p className="flex items-center gap-2 font-medium">
            <Loader2 className="size-3.5 animate-spin text-accent" />
            {t("storage.scanning", { path: path ?? "" })}
          </p>
          {progress && (
            <>
              <p className="mt-1 text-fg-2 tabular-nums">{t("storage.progress", { files: progress.files.toLocaleString(lang), size: formatBytes(progress.bytes, lang) })}</p>
              <p className="mt-0.5 truncate text-muted" title={progress.current}>
                {progress.current}
              </p>
            </>
          )}
        </div>
      )}

      {!running && !result && <p className="py-6 text-center text-sm text-muted">{t("storage.analysisEmpty")}</p>}

      {result && !running && (
        <div className="space-y-6">
          <p className="text-xs text-fg-2">
            {t("storage.summary", {
              path: result.root,
              size: formatBytes(result.totalBytes, lang),
              files: result.files.toLocaleString(lang),
              secs: (result.durationMs / 1000).toFixed(1),
            })}
            {result.skipped > 0 && <span className="text-muted"> · {t("storage.skipped", { n: result.skipped })}</span>}
            {result.cancelled && <span className="text-warning"> · {t("storage.partial")}</span>}
          </p>

          <div className="grid grid-cols-1 gap-6 lg:grid-cols-2">
            <div>
              <h3 className="mb-2 text-[13px] font-semibold">{t("storage.categories")}</h3>
              <ul className="space-y-2">
                {result.categories.map((c) => (
                  <li key={c.category}>
                    <div className="mb-1 flex justify-between text-xs">
                      <span>{t(`storage.cat.${c.category}` as TKey)}</span>
                      <span className="text-fg-2 tabular-nums">{formatBytes(c.bytes, lang)}</span>
                    </div>
                    <div className="h-1.5 overflow-hidden rounded-full bg-bg-2">
                      <div className="h-full rounded-full bg-accent" style={{ width: `${(c.bytes / maxCat) * 100}%` }} />
                    </div>
                  </li>
                ))}
              </ul>
            </div>
            <div>
              <h3 className="mb-2 text-[13px] font-semibold">{t("storage.folders")}</h3>
              <ul className="max-h-80 space-y-2 overflow-y-auto pr-1">
                {result.children.slice(0, 30).map((c) => (
                  <li key={c.path}>
                    <button type="button" className="group w-full text-left" onClick={() => api.openInExplorer(c.path).catch(toast.error)} title={t("storage.openInExplorer")}>
                      <div className="mb-1 flex justify-between gap-3 text-xs">
                        <span className="truncate group-hover:text-accent">{baseName(c.path)}</span>
                        <span className="shrink-0 text-fg-2 tabular-nums">{formatBytes(c.bytes, lang)}</span>
                      </div>
                      <div className="h-1.5 overflow-hidden rounded-full bg-bg-2">
                        <div className="h-full rounded-full bg-accent" style={{ width: `${(c.bytes / maxChild) * 100}%` }} />
                      </div>
                    </button>
                  </li>
                ))}
              </ul>
            </div>
          </div>

          <div className="grid grid-cols-1 gap-6 lg:grid-cols-2">
            <PathList title={t("storage.largestFiles")} items={result.largestFiles.slice(0, 20)} />
            <PathList title={t("storage.largestDirs")} items={result.largestDirs.slice(0, 20)} />
          </div>
        </div>
      )}
    </section>
  );
}

function baseName(p: string): string {
  const parts = p.split(/[\\/]/).filter(Boolean);
  return parts[parts.length - 1] ?? p;
}

function PathList({ title, items }: { title: string; items: Array<{ path: string; bytes: number }> }) {
  const t = useT();
  const lang = useLanguage();
  return (
    <div>
      <h3 className="mb-2 text-[13px] font-semibold">{title}</h3>
      <ul className="max-h-72 divide-y divide-line/70 overflow-y-auto rounded-lg border border-line text-xs">
        {items.map((i) => (
          <li key={i.path} className="flex items-center gap-3 px-3 py-1.5">
            <span className="min-w-0 flex-1 truncate" title={i.path}>
              {i.path}
            </span>
            <span className="shrink-0 text-fg-2 tabular-nums">{formatBytes(i.bytes, lang)}</span>
            <button type="button" className="shrink-0 text-muted hover:text-fg" onClick={() => api.openInExplorer(i.path).catch(toast.error)} aria-label={t("storage.openInExplorer")} title={t("storage.openInExplorer")}>
              <FolderOpen className="size-3.5" />
            </button>
          </li>
        ))}
        {items.length === 0 && <li className="px-3 py-3 text-center text-muted">–</li>}
      </ul>
    </div>
  );
}

// ----- Games -------------------------------------------------------------------

function GameSizes() {
  const t = useT();
  const lang = useLanguage();
  const [games, setGames] = useState<GameStorage[]>([]);
  const [measuring, setMeasuring] = useState<{ done: number; total: number } | null>(null);
  const [drive, setDrive] = useState<string>("all");

  const load = useCallback(() => {
    api.storageGames().then(setGames).catch(() => setGames([]));
  }, []);
  useEffect(() => {
    load();
    let stop: (() => void) | undefined;
    void onEvent<{ done: number; total: number; finished: boolean }>("gv://game-sizes", (p) => {
      if (p.finished) {
        setMeasuring(null);
        load();
      } else setMeasuring({ done: p.done, total: p.total });
    }).then((s) => (stop = s));
    return () => stop?.();
  }, [load]);

  const measure = async (gameId: number | null) => {
    try {
      await api.storageMeasureGames(gameId);
      setMeasuring({ done: 0, total: 0 });
    } catch (e) {
      toast.error(e);
    }
  };

  const drives = useMemo(() => [...new Set(games.map((g) => g.drive).filter((d): d is string => !!d))].sort(), [games]);
  const shown = games.filter((g) => drive === "all" || g.drive === drive);
  const total = shown.reduce((s, g) => s + (g.bytes ?? 0), 0);

  return (
    <section className="rounded-xl border border-line bg-card p-5">
      <div className="mb-4 flex flex-wrap items-start justify-between gap-3">
        <div className="flex items-start gap-2.5">
          <span className="grid size-8 place-items-center rounded-lg bg-accent/12 text-accent">
            <Gamepad2 className="size-4" />
          </span>
          <div>
            <h2 className="text-[17px] font-semibold">{t("storage.games")}</h2>
            <p className="text-xs text-muted">{t("storage.gamesHint", { size: formatBytes(total, lang), n: shown.length })}</p>
          </div>
        </div>
        <div className="flex flex-wrap items-center gap-2">
          {drives.length > 1 && (
            <Select value={drive} onChange={(e) => setDrive(e.target.value)} aria-label={t("storage.drive")}>
              <option value="all">{t("storage.allDrives")}</option>
              {drives.map((d) => (
                <option key={d} value={d}>
                  {d}
                </option>
              ))}
            </Select>
          )}
          {measuring ? (
            <Button size="sm" variant="danger" icon={<Square className="size-3.5" />} onClick={() => api.storageMeasureCancel().catch(toast.error)}>
              {measuring.total > 0 ? t("storage.measuring", { done: measuring.done, total: measuring.total }) : t("storage.cancel")}
            </Button>
          ) : (
            <Button size="sm" icon={<Ruler className="size-4" />} onClick={() => void measure(null)} disabled={games.length === 0}>
              {t("storage.measureAll")}
            </Button>
          )}
        </div>
      </div>
      {shown.length === 0 ? (
        <p className="py-6 text-center text-sm text-muted">{t("storage.gamesEmpty")}</p>
      ) : (
        <div className="max-h-[420px] overflow-y-auto rounded-lg border border-line">
          <table className="w-full text-left text-xs">
            <thead className="sticky top-0 bg-elevated text-muted">
              <tr>
                <th className="px-3 py-2 font-medium">{t("storage.game")}</th>
                <th className="px-3 py-2 font-medium">{t("storage.drive")}</th>
                <th className="px-3 py-2 text-right font-medium">{t("storage.size")}</th>
                <th className="px-3 py-2 font-medium">{t("storage.measured")}</th>
                <th className="w-16 px-3 py-2" />
              </tr>
            </thead>
            <tbody>
              {shown.map((g) => (
                <tr key={g.gameId} className="border-t border-line/70">
                  <td className="max-w-64 truncate px-3 py-2 font-medium" title={g.installPath ?? undefined}>
                    {g.title}
                    {!g.installed && <span className="ml-2 font-normal text-muted">({t("storage.notInstalled")})</span>}
                  </td>
                  <td className="px-3 py-2 text-fg-2">{g.drive ?? "–"}</td>
                  <td className="px-3 py-2 text-right tabular-nums">{g.bytes != null ? formatBytes(g.bytes, lang) : <span className="text-muted">{t("storage.unknownSize")}</span>}</td>
                  <td className="px-3 py-2 text-muted">{g.measuredAt ? formatDate(g.measuredAt, lang) : t("storage.fromLauncher")}</td>
                  <td className="px-3 py-2 text-right">
                    <div className="flex justify-end gap-2">
                      {g.installed && (
                        <button type="button" className="text-muted hover:text-fg disabled:opacity-40" disabled={!!measuring} onClick={() => void measure(g.gameId)} aria-label={t("storage.measureOne")} title={t("storage.measureOne")}>
                          <Ruler className="size-3.5" />
                        </button>
                      )}
                      {g.installPath && (
                        <button type="button" className="text-muted hover:text-fg" onClick={() => api.openInExplorer(g.installPath!).catch(toast.error)} aria-label={t("storage.openInExplorer")} title={t("storage.openInExplorer")}>
                          <FolderOpen className="size-3.5" />
                        </button>
                      )}
                    </div>
                  </td>
                </tr>
              ))}
            </tbody>
          </table>
        </div>
      )}
    </section>
  );
}

// ----- Cleanup -----------------------------------------------------------------

function Cleanup({ onDone }: { onDone: () => void }) {
  const t = useT();
  const lang = useLanguage();
  const [groups, setGroups] = useState<CleanupGroup[] | null>(null);
  const [loading, setLoading] = useState(false);
  const [selected, setSelected] = useState<Set<string>>(new Set());
  const [busy, setBusy] = useState(false);
  const [expanded, setExpanded] = useState<string | null>(null);

  const preview = async () => {
    setLoading(true);
    try {
      const g = await api.storageCleanupPreview();
      setGroups(g);
      setSelected(new Set(g.flatMap((x) => x.items.map((i) => i.path))));
    } catch (e) {
      toast.error(e);
    } finally {
      setLoading(false);
    }
  };

  const all = groups?.flatMap((g) => g.items) ?? [];
  const chosenBytes = all.filter((i) => selected.has(i.path)).reduce((s, i) => s + i.bytes, 0);

  const toggleGroup = (g: CleanupGroup, on: boolean) =>
    setSelected((s) => {
      const n = new Set(s);
      g.items.forEach((i) => (on ? n.add(i.path) : n.delete(i.path)));
      return n;
    });
  const toggleItem = (p: string) =>
    setSelected((s) => {
      const n = new Set(s);
      if (n.has(p)) n.delete(p);
      else n.add(p);
      return n;
    });

  const run = async () => {
    setBusy(true);
    try {
      const r = await api.storageCleanup([...selected]);
      toast.success(t("storage.cleanupDone", { n: r.moved, size: formatBytes(r.bytes, lang) }));
      if (r.skipped > 0) toast.info(t("storage.cleanupSkipped", { n: r.skipped }));
      setGroups(null);
      onDone();
    } catch (e) {
      toast.error(e);
    } finally {
      setBusy(false);
    }
  };

  return (
    <section className="rounded-xl border border-line bg-card p-5">
      <div className="flex flex-wrap items-start justify-between gap-3">
        <div className="flex items-start gap-2.5">
          <span className="grid size-8 place-items-center rounded-lg bg-accent/12 text-accent">
            <Broom className="size-4" />
          </span>
          <div>
            <h2 className="text-[17px] font-semibold">{t("storage.cleanup")}</h2>
            <p className="max-w-xl text-xs text-muted">{t("storage.cleanupHint")}</p>
          </div>
        </div>
        <Button size="sm" loading={loading} onClick={() => void preview()}>
          {t("storage.cleanupCheck")}
        </Button>
      </div>

      <Modal
        open={groups != null}
        onClose={() => !busy && setGroups(null)}
        title={t("storage.cleanupTitle")}
        width="lg"
        footer={
          <>
            <Button variant="ghost" onClick={() => setGroups(null)} disabled={busy}>
              {t("common.cancel")}
            </Button>
            <Button variant="danger" loading={busy} disabled={selected.size === 0 || !hasBackend} onClick={() => void run()}>
              {t("storage.cleanupConfirm", { size: formatBytes(chosenBytes, lang) })}
            </Button>
          </>
        }
      >
        <p className="mb-4 text-sm leading-relaxed text-fg-2">{t("storage.cleanupText")}</p>
        {all.length === 0 ? (
          <p className="py-6 text-center text-sm text-muted">{t("storage.cleanupNothing")}</p>
        ) : (
          <div className="space-y-3">
            {groups?.filter((g) => g.items.length > 0).map((g) => {
              const on = g.items.every((i) => selected.has(i.path));
              return (
                <div key={g.id} className="rounded-lg border border-line">
                  <div className="flex items-center gap-3 px-3 py-2.5">
                    <input type="checkbox" className="size-4 accent-[var(--gv-accent)]" checked={on} onChange={(e) => toggleGroup(g, e.target.checked)} aria-label={t(`storage.group.${g.id}` as TKey)} />
                    <div className="min-w-0 flex-1">
                      <p className="text-sm font-medium">{t(`storage.group.${g.id}` as TKey)}</p>
                      <p className="truncate text-[11px] text-muted" title={g.root}>
                        {g.root} · {t("storage.entries", { n: g.items.length })}
                      </p>
                    </div>
                    <span className="text-sm text-fg-2 tabular-nums">{formatBytes(g.bytes, lang)}</span>
                    <button type="button" className="text-xs text-muted hover:text-fg" onClick={() => setExpanded(expanded === g.id ? null : g.id)}>
                      {expanded === g.id ? t("storage.hideFiles") : t("storage.showFiles")}
                    </button>
                  </div>
                  {expanded === g.id && (
                    <ul className="max-h-64 overflow-y-auto border-t border-line text-xs">
                      {g.items.map((i) => (
                        <li key={i.path} className="flex items-center gap-3 px-3 py-1.5">
                          <input type="checkbox" className="size-3.5 accent-[var(--gv-accent)]" checked={selected.has(i.path)} onChange={() => toggleItem(i.path)} aria-label={i.path} />
                          <span className="min-w-0 flex-1 truncate" title={i.path}>
                            {baseName(i.path)}
                            {i.isDir && "\\"}
                          </span>
                          <span className="text-fg-2 tabular-nums">{formatBytes(i.bytes, lang)}</span>
                        </li>
                      ))}
                    </ul>
                  )}
                </div>
              );
            })}
          </div>
        )}
      </Modal>
    </section>
  );
}

// ----- Alert settings ----------------------------------------------------------

function AlertSettings() {
  const t = useT();
  const values = useSettings((s) => s.values);
  const setSetting = useSettings((s) => s.set);
  return (
    <section className="rounded-xl border border-line bg-card p-5">
      <div className="flex flex-wrap items-start justify-between gap-3">
        <div className="flex items-start gap-2.5">
          <span className="grid size-8 place-items-center rounded-lg bg-accent/12 text-accent">
            <BellRing className="size-4" />
          </span>
          <div>
            <h2 className="text-[17px] font-semibold">{t("storage.alerts")}</h2>
            <p className="max-w-xl text-xs text-muted">{t("storage.alertsHint")}</p>
          </div>
        </div>
        <Toggle checked={values.storageAlerts} onChange={(v) => setSetting("storageAlerts", v).catch(toast.error)} label={t("storage.alerts")} />
      </div>
      <div className="mt-4 flex flex-wrap items-center gap-3 text-sm">
        <span className="text-fg-2">{t("storage.minFree")}</span>
        <Select value={values.storageMinFreeGb} onChange={(e) => setSetting("storageMinFreeGb", Number(e.target.value)).catch(toast.error)} aria-label={t("storage.minFree")} disabled={!values.storageAlerts}>
          {[5, 10, 20, 50, 100, 200].map((n) => (
            <option key={n} value={n}>
              {n} GB
            </option>
          ))}
        </Select>
        <span className="ml-2 text-fg-2">{t("storage.minFreePct")}</span>
        <Select value={values.storageMinFreePct} onChange={(e) => setSetting("storageMinFreePct", Number(e.target.value)).catch(toast.error)} aria-label={t("storage.minFreePct")} disabled={!values.storageAlerts}>
          {[5, 10, 15, 20, 25].map((n) => (
            <option key={n} value={n}>
              {n} %
            </option>
          ))}
        </Select>
      </div>
    </section>
  );
}
