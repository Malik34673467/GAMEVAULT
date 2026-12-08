import { useCallback, useEffect, useMemo, useState } from "react";
import { AlertTriangle, Check, FolderSearch, Loader2, RefreshCw } from "lucide-react";
import { useLanguage, useT } from "../../i18n";
import { api, onEvent } from "../../lib/api";
import { guardDemo } from "../../lib/data";
import { cn, formatBytes } from "../../lib/format";
import { useLibrary } from "../../stores/library";
import { useNotifications } from "../../stores/notifications";
import { toast } from "../../stores/toast";
import type { DiscoveredGame, ImportItem, ScanProgress, ScanReport } from "../../types/api";
import { Button } from "../ui/Button";
import { EmptyState } from "../ui/Feedback";
import { Modal } from "../ui/Modal";
import { GameCover } from "./GameCover";

type Mode = "link" | "new";
interface Choice {
  selected: boolean;
  mode: Mode;
}

function defaultChoice(g: DiscoveredGame): Choice {
  // New games are pre-selected; uncertain matches are never merged without the user.
  return { selected: !g.existing && !g.possibleMatch, mode: "link" };
}

/** Scan + selection + import. Used in the import dialog and in the setup wizard. */
export function SteamImportPanel({ onImported, listHeight = "max-h-[46vh]" }: { onImported?: () => void; listHeight?: string }) {
  const t = useT();
  const lang = useLanguage();
  const [report, setReport] = useState<ScanReport | null>(null);
  const [progress, setProgress] = useState<ScanProgress | null>(null);
  const [scanning, setScanning] = useState(false);
  const [importing, setImporting] = useState(false);
  const [choices, setChoices] = useState<Record<string, Choice>>({});

  const scan = useCallback(async () => {
    setScanning(true);
    setProgress(null);
    const stop = await onEvent<ScanProgress>("gv://steam-scan", setProgress);
    try {
      const r = await api.steamScan();
      setReport(r);
      setChoices(Object.fromEntries(r.games.map((g) => [g.appId, defaultChoice(g)])));
      if (r.cancelled) toast.info(t("steam.cancelled"));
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

  const importable = useMemo(() => (report?.games ?? []).filter((g) => !g.existing), [report]);
  const selected = importable.filter((g) => choices[g.appId]?.selected);

  const setAll = (value: boolean) =>
    setChoices((c) => {
      const next = { ...c };
      for (const g of importable) next[g.appId] = { ...next[g.appId]!, selected: value };
      return next;
    });

  const doImport = async () => {
    const items: ImportItem[] = selected.map((g) => ({
      appId: g.appId,
      linkToGameId: g.possibleMatch && choices[g.appId]?.mode === "link" ? g.possibleMatch.gameId : null,
    }));
    setImporting(true);
    try {
      guardDemo();
      const r = await api.steamImport(items);
      toast.success(t("steam.done", { imported: r.imported, linked: r.linked }));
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
        <p className="mt-4 text-sm font-medium">{t("steam.scanning")}</p>
        {progress && (
          <>
            <p className="mt-1 max-w-md truncate text-xs text-muted">{t("steam.scanningLibrary", { path: progress.library })}</p>
            <div className="mt-4 h-1.5 w-64 overflow-hidden rounded-full bg-elevated">
              <div
                className="h-full rounded-full bg-accent transition-[width] duration-300"
                style={{ width: `${((progress.libraryIndex + 1) / Math.max(progress.libraryCount, 1)) * 100}%` }}
              />
            </div>
          </>
        )}
        <Button className="mt-6" size="sm" variant="ghost" onClick={() => void api.steamScanCancel()}>
          {t("steam.cancel")}
        </Button>
      </div>
    );
  }

  if (!report) return null;

  if (!report.steamRoot && report.libraries.length === 0) {
    return (
      <EmptyState
        compact
        icon={<FolderSearch />}
        title={t("steam.notFound")}
        text={t("steam.notFoundHint")}
        action={<Button icon={<RefreshCw className="size-4" />} onClick={() => void scan()}>{t("steam.rescan")}</Button>}
      />
    );
  }

  return (
    <div>
      <div className="mb-3 flex flex-wrap items-center gap-2 text-xs text-fg-2">
        <span className="font-medium text-fg">{t("steam.found", { n: report.games.length })}</span>
        {report.libraries.map((l) => (
          <span
            key={l.path}
            title={l.path}
            className={cn(
              "max-w-72 truncate rounded-md border px-2 py-0.5",
              l.accessible ? "border-line text-muted" : "border-warning/30 bg-warning/10 text-warning",
            )}
          >
            {l.accessible ? l.path : t("steam.libraryInaccessible", { path: l.path })}
          </span>
        ))}
        <button type="button" onClick={() => void scan()} disabled={scanning} className="ml-auto inline-flex items-center gap-1 text-muted hover:text-fg">
          <RefreshCw className={cn("size-3.5", scanning && "animate-spin")} /> {t("steam.rescan")}
        </button>
      </div>
      {report.unreadableManifests > 0 && (
        <p className="mb-3 flex items-center gap-2 text-xs text-warning">
          <AlertTriangle className="size-3.5" /> {t("steam.unreadable", { n: report.unreadableManifests })}
        </p>
      )}

      {report.games.length === 0 ? (
        <EmptyState compact icon={<FolderSearch />} title={t("steam.noGames")} />
      ) : (
        <>
          <div className="mb-2 flex items-center gap-3 text-xs">
            <button type="button" className="text-accent-2 hover:underline" onClick={() => setAll(true)}>
              {t("steam.selectAll")}
            </button>
            <button type="button" className="text-muted hover:text-fg" onClick={() => setAll(false)}>
              {t("steam.selectNone")}
            </button>
          </div>
          <ul className={cn("-mx-1 space-y-1 overflow-y-auto px-1", listHeight)}>
            {report.games.map((g) => {
              const c = choices[g.appId] ?? defaultChoice(g);
              const disabled = !!g.existing;
              return (
                <li
                  key={g.appId}
                  className={cn(
                    "flex items-center gap-3 rounded-lg border px-3 py-2",
                    c.selected && !disabled ? "border-accent/40 bg-accent/8" : "border-line bg-bg-2/50",
                  )}
                >
                  <input
                    type="checkbox"
                    aria-label={g.name}
                    disabled={disabled}
                    checked={disabled || c.selected}
                    onChange={(e) => setChoices((s) => ({ ...s, [g.appId]: { ...c, selected: e.target.checked } }))}
                    className="size-4 shrink-0 accent-[var(--gv-accent)]"
                  />
                  <div className="w-8 shrink-0">
                    <GameCover title={g.name} path={null} rounded="rounded" showTitle={false} className="text-[6px]" />
                  </div>
                  <div className="min-w-0 flex-1">
                    <p className="truncate text-[13px] font-medium">{g.name}</p>
                    <p className="truncate text-[11px] text-muted" title={g.installDir}>
                      {g.sizeBytes ? `${formatBytes(g.sizeBytes, lang)} · ` : ""}
                      {g.library}
                    </p>
                  </div>
                  {g.existing && (
                    <span className="inline-flex shrink-0 items-center gap-1 text-[11px] text-success">
                      <Check className="size-3.5" /> {t("steam.alreadyImported")}
                    </span>
                  )}
                  {g.possibleMatch && (
                    <div className="flex shrink-0 flex-col items-end gap-1">
                      <span className="text-[11px] text-warning">{t("steam.possibleMatch", { title: g.possibleMatch.title })}</span>
                      {c.selected && (
                        <select
                          value={c.mode}
                          onChange={(e) => setChoices((s) => ({ ...s, [g.appId]: { ...c, mode: e.target.value as Mode } }))}
                          className="rounded-md border border-line bg-bg-2 px-2 py-0.5 text-[11px]"
                        >
                          <option value="link">{t("steam.linkTo", { title: g.possibleMatch.title })}</option>
                          <option value="new">{t("steam.createNew")}</option>
                        </select>
                      )}
                    </div>
                  )}
                </li>
              );
            })}
          </ul>
          <p className="mt-3 text-[11px] text-muted">{t("steam.rescanHint")}</p>
          <div className="mt-4 flex justify-end">
            <Button variant="primary" loading={importing} disabled={selected.length === 0 || scanning} onClick={() => void doImport()}>
              {selected.length === 0
                ? t("steam.nothingSelected")
                : selected.length === 1
                  ? t("steam.importOne")
                  : t("steam.importN", { n: selected.length })}
            </Button>
          </div>
        </>
      )}
    </div>
  );
}

export function SteamImportDialog({ onClose }: { onClose: () => void }) {
  const t = useT();
  return (
    <Modal open onClose={onClose} title={t("steam.title")} width="lg">
      <SteamImportPanel onImported={onClose} />
    </Modal>
  );
}
