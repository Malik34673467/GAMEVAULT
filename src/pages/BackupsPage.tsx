import { useCallback, useEffect, useState } from "react";
import { Archive, Clock, FolderOpen, HardDrive, History, Plus, RotateCcw, Save, ShieldCheck, Sparkles, Trash2 } from "lucide-react";
import { useLanguage, useT, type TKey } from "../i18n";
import { api, fileUrl, hasBackend, onEvent } from "../lib/api";
import { cn, formatBytes, formatDate, formatRelative } from "../lib/format";
import { useSettings } from "../stores/settings";
import { toast } from "../stores/toast";
import type { GameFolder, SaveBackup, SaveGameOverview } from "../types/api";
import { BackupList, BackupSettings, useBackups } from "../components/insights/Backups";
import { FolderList } from "../components/insights/FolderList";
import { GamePicker } from "../components/insights/GamePicker";
import { Button } from "../components/ui/Button";
import { Select, Toggle } from "../components/ui/Form";
import { ConfirmDialog, Modal } from "../components/ui/Modal";

export function BackupsPage() {
  const t = useT();
  const lang = useLanguage();
  const { overview, reload } = useBackups();
  const values = useSettings((s) => s.values);
  const setSetting = useSettings((s) => s.set);
  const [games, setGames] = useState<SaveGameOverview[]>([]);
  const [open, setOpen] = useState<number | null>(null);
  const [adding, setAdding] = useState(false);
  const [pick, setPick] = useState<number | null>(null);
  const [busy, setBusy] = useState<number | null>(null);

  const loadGames = useCallback(() => {
    api.savesOverview().then(setGames).catch(() => setGames([]));
  }, []);
  useEffect(() => {
    loadGames();
    let stop: (() => void) | undefined;
    void onEvent("gv://saves-changed", loadGames).then((s) => (stop = s));
    return () => stop?.();
  }, [loadGames]);

  const lastVault = overview?.backups[0] ?? null;
  const savedBytes = games.reduce((s, g) => s + g.totalBytes, 0);
  const openGame = games.find((g) => g.gameId === open);

  const quick = async (id: number) => {
    setBusy(id);
    try {
      const b = await api.saveBackupCreate(id);
      toast.success(t("savesPage.created", { files: b.files }));
      loadGames();
    } catch (e) {
      toast.error(e);
    } finally {
      setBusy(null);
    }
  };

  return (
    <div className="mx-auto max-w-5xl space-y-8 pb-12">
      <header>
        <h1 className="text-[26px] font-bold tracking-tight">{t("savesPage.title")}</h1>
        <p className="mt-1 text-sm text-fg-2">{t("savesPage.subtitle")}</p>
      </header>

      {/* Status at a glance */}
      <div className="grid grid-cols-1 gap-3 sm:grid-cols-3">
        <StatusTile
          icon={<ShieldCheck />}
          label={t("savesPage.tiles.vault")}
          value={lastVault ? formatRelative(lastVault.createdAt, lang) : t("savesPage.tiles.never")}
          good={!!lastVault && Date.now() - new Date(lastVault.createdAt).getTime() < 3 * 86400000}
        />
        <StatusTile icon={<Save />} label={t("savesPage.tiles.games")} value={String(games.length)} good={games.length > 0} />
        <StatusTile icon={<HardDrive />} label={t("savesPage.tiles.space")} value={formatBytes(savedBytes, lang)} />
      </div>

      {/* Save games */}
      <section>
        <div className="mb-3 flex flex-wrap items-center justify-between gap-3">
          <div>
            <h2 className="text-[17px] font-semibold">{t("savesPage.savesTitle")}</h2>
            <p className="text-xs text-muted">{t("savesPage.savesText")}</p>
          </div>
          <Button icon={<Plus className="size-4" />} onClick={() => setAdding(true)}>
            {t("savesPage.addGame")}
          </Button>
        </div>
        {games.length === 0 ? (
          <button
            type="button"
            onClick={() => setAdding(true)}
            className="flex w-full flex-col items-center gap-2 rounded-xl border border-dashed border-line px-6 py-12 text-sm text-muted hover:border-accent/50 hover:text-fg-2"
          >
            <Save className="size-7" />
            {t("savesPage.emptyGames")}
          </button>
        ) : (
          <div className="grid grid-cols-2 gap-4 sm:grid-cols-3 lg:grid-cols-4">
            {games.map((g) => (
              <div key={g.gameId} className="group overflow-hidden rounded-xl border border-line bg-card transition hover:border-accent/40">
                <button type="button" onClick={() => setOpen(g.gameId)} className="block w-full text-left">
                  <div className="relative aspect-[16/9] bg-elevated">
                    {g.coverPath && <img src={fileUrl(g.coverPath) ?? undefined} alt="" className="size-full object-cover" />}
                    <div className="absolute inset-0 bg-gradient-to-t from-black/70 to-transparent" />
                    <p className="absolute inset-x-3 bottom-2 truncate text-[13px] font-semibold text-white">{g.title}</p>
                  </div>
                  <div className="space-y-0.5 px-3 pt-2.5 text-[11.5px]">
                    <p className="flex items-center gap-1.5 text-fg-2">
                      <Clock className="size-3.5 text-muted" />
                      {g.lastBackupAt ? formatRelative(g.lastBackupAt, lang) : t("savesPage.noBackupYet")}
                    </p>
                    <p className="text-muted">
                      {t("savesPage.copiesCount", { n: g.backups })} · {formatBytes(g.totalBytes, lang)}
                      {g.missingFolders > 0 && <span className="text-danger"> · {t("savesPage.folderMissing")}</span>}
                    </p>
                  </div>
                </button>
                <div className="flex gap-2 px-3 pt-2 pb-3">
                  <Button size="sm" variant="primary" className="flex-1" loading={busy === g.gameId} icon={<Save className="size-3.5" />} onClick={() => void quick(g.gameId)}>
                    {t("savesPage.backupNow")}
                  </Button>
                  <Button size="sm" variant="ghost" icon={<History className="size-3.5" />} onClick={() => setOpen(g.gameId)}>
                    {t("savesPage.history")}
                  </Button>
                </div>
              </div>
            ))}
          </div>
        )}
        <div className="mt-4 flex flex-wrap items-center gap-x-8 gap-y-3 rounded-lg bg-bg-2/60 px-4 py-3 text-[13px]">
          <label className="flex items-center gap-3">
            <Toggle label={t("savesPage.auto")} checked={values.saveBackupAuto} onChange={(v) => setSetting("saveBackupAuto", v).catch(toast.error)} />
            <span>{t("savesPage.auto")}</span>
          </label>
          <label className="flex items-center gap-3">
            <span className="text-fg-2">{t("savesPage.keep")}</span>
            <Select value={values.saveBackupKeep} onChange={(e) => setSetting("saveBackupKeep", Number(e.target.value)).catch(toast.error)} className="w-24">
              {[3, 5, 10, 20, 50].map((n) => (
                <option key={n} value={n}>
                  {n}
                </option>
              ))}
            </Select>
          </label>
        </div>
      </section>

      {/* GAMEVAULT data */}
      <section>
        <h2 className="flex items-center gap-2 text-[17px] font-semibold">
          <Archive className="size-4 text-accent" /> {t("savesPage.vaultTitle")}
        </h2>
        <p className="mt-1 mb-4 text-xs text-muted">{t("savesPage.vaultText")}</p>
        <div className="grid grid-cols-1 gap-6 lg:grid-cols-[1fr_320px]">
          <div className="border-l-2 border-accent/30 pl-4">
            {overview ? <BackupList overview={overview} onChanged={reload} /> : <p className="text-sm text-muted">…</p>}
          </div>
          <div className="rounded-xl border border-line bg-card p-4">
            <BackupSettings />
          </div>
        </div>
      </section>

      {openGame && (
        <Modal open onClose={() => setOpen(null)} title={openGame.title} width="lg">
          <SaveGameDetail gameId={openGame.gameId} onChanged={loadGames} />
        </Modal>
      )}
      {adding && (
        <Modal
          open
          onClose={() => setAdding(false)}
          title={t("savesPage.addGame")}
          width="sm"
          footer={
            <Button
              variant="primary"
              disabled={pick == null}
              onClick={() => {
                setAdding(false);
                setOpen(pick);
                setGames((g) => (g.some((x) => x.gameId === pick) || pick == null ? g : [...g, { gameId: pick, title: "…", coverPath: null, folders: 0, missingFolders: 0, backups: 0, lastBackupAt: null, totalBytes: 0 }]));
              }}
            >
              {t("savesPage.next")}
            </Button>
          }
        >
          <p className="mb-3 text-xs text-muted">{t("savesPage.addGameHint")}</p>
          <GamePicker kind="saves" value={pick} onChange={setPick} />
        </Modal>
      )}
    </div>
  );
}

function StatusTile({ icon, label, value, good }: { icon: React.ReactNode; label: string; value: string; good?: boolean }) {
  return (
    <div className="flex items-center gap-3 rounded-xl border border-line bg-card px-4 py-3">
      <div className={cn("grid size-9 place-items-center rounded-lg [&>svg]:size-4.5", good ? "bg-success/12 text-success" : "bg-elevated text-fg-2")}>{icon}</div>
      <div className="min-w-0">
        <p className="text-[11px] text-muted">{label}</p>
        <p className="truncate text-[15px] font-semibold">{value}</p>
      </div>
    </div>
  );
}

function SaveGameDetail({ gameId, onChanged }: { gameId: number; onChanged: () => void }) {
  const t = useT();
  const lang = useLanguage();
  const [folders, setFolders] = useState<GameFolder[]>([]);
  const [suggestions, setSuggestions] = useState<string[]>([]);
  const [backups, setBackups] = useState<SaveBackup[]>([]);
  const [busy, setBusy] = useState(false);
  const [restore, setRestore] = useState<SaveBackup | null>(null);

  const reload = useCallback(() => {
    onChanged();
    api.foldersList(gameId, "saves").then(setFolders).catch(() => setFolders([]));
    api.saveBackupsList(gameId).then(setBackups).catch(() => setBackups([]));
    api.saveSuggestions(gameId).then(setSuggestions).catch(() => setSuggestions([]));
  }, [gameId]); // eslint-disable-line react-hooks/exhaustive-deps

  useEffect(() => {
    setFolders([]);
    setBackups([]);
    setSuggestions([]);
    reload();
  }, [reload]);

  useEffect(() => {
    let stop: (() => void) | undefined;
    void onEvent<number>("gv://saves-changed", (id) => id === gameId && reload()).then((s) => (stop = s));
    return () => stop?.();
  }, [gameId, reload]);

  const fresh = suggestions.filter((s) => !folders.some((f) => f.path.toLowerCase() === s.toLowerCase()));

  const create = async () => {
    setBusy(true);
    try {
      const b = await api.saveBackupCreate(gameId);
      toast.success(t("savesPage.created", { files: b.files }));
      reload();
    } catch (e) {
      toast.error(e);
    } finally {
      setBusy(false);
    }
  };

  const doRestore = async () => {
    if (!restore) return;
    setBusy(true);
    try {
      const n = await api.saveBackupRestore(gameId, restore.fileName);
      toast.success(t("savesPage.restored", { files: n }));
      setRestore(null);
      reload();
    } catch (e) {
      toast.error(e);
    } finally {
      setBusy(false);
    }
  };

  return (
    <div>
      {(
        <div className="grid grid-cols-1 gap-6 lg:grid-cols-2">
          <div>
            <h3 className="mb-2 text-[13px] font-medium">{t("savesPage.folders")}</h3>
            <FolderList gameId={gameId} kind="saves" folders={folders} onChanged={reload} />
            {fresh.length > 0 && (
              <div className="mt-4">
                <p className="mb-1.5 flex items-center gap-1.5 text-[12px] text-fg-2">
                  <Sparkles className="size-3.5 text-accent" /> {t("savesPage.suggestions")}
                </p>
                <ul className="space-y-1">
                  {fresh.map((s) => (
                    <li key={s} className="flex items-center gap-2">
                      <span className="min-w-0 flex-1 truncate font-mono text-[11.5px] text-muted" title={s}>
                        {s}
                      </span>
                      <Button size="sm" variant="ghost" icon={<Plus className="size-3.5" />} onClick={() => api.folderAdd(gameId, "saves", s).then(reload).catch(toast.error)}>
                        {t("folders.use")}
                      </Button>
                    </li>
                  ))}
                </ul>
                <p className="mt-1.5 text-[11px] text-muted">{t("savesPage.suggestionsHint")}</p>
              </div>
            )}
          </div>
          <div>
            <div className="mb-2 flex items-center justify-between gap-2">
              <h3 className="text-[13px] font-medium">{t("savesPage.copies")}</h3>
              <div className="flex gap-2">
                <Button size="sm" variant="ghost" icon={<FolderOpen className="size-4" />} disabled={!hasBackend} onClick={() => api.saveBackupsOpen(gameId).catch(toast.error)}>
                  {t("settings.openFolder")}
                </Button>
                <Button size="sm" variant="primary" icon={<Save className="size-4" />} loading={busy} disabled={folders.length === 0} onClick={() => void create()}>
                  {t("savesPage.backupNow")}
                </Button>
              </div>
            </div>
            {backups.length === 0 ? (
              <p className="rounded-lg border border-dashed border-line px-4 py-6 text-center text-xs text-muted">{t("savesPage.none")}</p>
            ) : (
              <ul className="max-h-80 space-y-1.5 overflow-auto pr-1">
                {backups.map((b) => (
                  <li key={b.fileName} className="flex items-center gap-3 rounded-lg border border-line px-3 py-2">
                    <History className="size-4 shrink-0 text-muted" />
                    <div className="min-w-0 flex-1">
                      <p className="truncate text-[13px]">
                        {formatDate(b.createdAt, lang)} · {formatRelative(b.createdAt, lang)}
                      </p>
                      <p className="text-[11px] text-muted">
                        {t(`savesPage.kinds.${b.kind}` as TKey)} · {t("savesPage.files", { n: b.files })} · {formatBytes(b.sizeBytes, lang)}
                      </p>
                    </div>
                    <button type="button" title={t("savesPage.restore")} className="rounded p-1.5 text-muted hover:bg-elevated hover:text-fg" onClick={() => setRestore(b)}>
                      <RotateCcw className="size-4" />
                    </button>
                    <button
                      type="button"
                      title={t("common.delete")}
                      className="rounded p-1.5 text-muted hover:bg-elevated hover:text-danger"
                      onClick={() => api.saveBackupDelete(gameId, b.fileName).then(reload).catch(toast.error)}
                    >
                      <Trash2 className="size-4" />
                    </button>
                  </li>
                ))}
              </ul>
            )}
          </div>
        </div>
      )}

      <ConfirmDialog
        open={restore != null}
        title={t("savesPage.restoreTitle")}
        text={t("savesPage.restoreText", { when: restore ? formatDate(restore.createdAt, lang) : "" })}
        confirmLabel={t("savesPage.restore")}
        busy={busy}
        onConfirm={() => void doRestore()}
        onClose={() => setRestore(null)}
      />
    </div>
  );
}
