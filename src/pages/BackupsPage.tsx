import { useCallback, useEffect, useState } from "react";
import { Archive, FolderOpen, FolderPlus, History, Plus, RotateCcw, Save, Sparkles, Trash2, X } from "lucide-react";
import { useLanguage, useT, type TKey } from "../i18n";
import { api, hasBackend, onEvent, pickFolder } from "../lib/api";
import { cn, formatBytes, formatDate, formatRelative } from "../lib/format";
import { useSettings } from "../stores/settings";
import { toast } from "../stores/toast";
import type { GameFolder, SaveBackup } from "../types/api";
import { BackupList, BackupSettings, useBackups } from "../components/insights/Backups";
import { GamePicker } from "../components/insights/GamePicker";
import { Button } from "../components/ui/Button";
import { Select, Toggle } from "../components/ui/Form";
import { ConfirmDialog } from "../components/ui/Modal";

export function BackupsPage() {
  const t = useT();
  const { overview, reload } = useBackups();
  return (
    <div className="mx-auto max-w-4xl space-y-6 pb-12">
      <header>
        <h1 className="text-[26px] font-bold tracking-tight">{t("savesPage.title")}</h1>
        <p className="mt-1 text-sm text-fg-2">{t("savesPage.subtitle")}</p>
      </header>
      <SaveBackups />
      <section className="rounded-xl border border-line bg-card p-5">
        <h2 className="flex items-center gap-2 text-[15px] font-semibold">
          <Archive className="size-4 text-accent" /> {t("savesPage.vaultTitle")}
        </h2>
        <p className="mt-1 mb-4 text-xs text-muted">{t("savesPage.vaultText")}</p>
        {overview ? <BackupList overview={overview} onChanged={reload} /> : <p className="text-sm text-muted">…</p>}
        <div className="mt-4 border-t border-line pt-2">
          <BackupSettings />
        </div>
      </section>
    </div>
  );
}

function FolderList({ gameId, kind, folders, onChanged }: { gameId: number; kind: "saves" | "mods"; folders: GameFolder[]; onChanged: () => void }) {
  const t = useT();
  const add = async (path?: string) => {
    const dir = path ?? (await pickFolder());
    if (!dir) return;
    try {
      await api.folderAdd(gameId, kind, dir);
      onChanged();
    } catch (e) {
      toast.error(e);
    }
  };
  return (
    <div className="space-y-2">
      {folders.map((f) => (
        <div key={f.id} className="flex items-center gap-2 rounded-lg border border-line bg-bg-2/60 px-3 py-2">
          <FolderOpen className={cn("size-4 shrink-0", f.exists ? "text-accent" : "text-danger")} />
          <div className="min-w-0 flex-1">
            <p className="truncate font-mono text-[12px]" title={f.path}>
              {f.path}
            </p>
            {(f.label || f.pattern) && (
              <p className="truncate text-[11px] text-muted" title={f.pattern ?? undefined}>
                {f.label}
                {f.pattern && ` · ${t("folders.onlyFiles", { files: f.pattern.split(";").join(", ") })}`}
              </p>
            )}
          </div>
          {!f.exists && <span className="text-[11px] text-danger">{t("folders.missing")}</span>}
          <button type="button" className="rounded p-1 text-muted hover:bg-elevated hover:text-fg" title={t("settings.openFolder")} onClick={() => api.folderOpen(f.id).catch(toast.error)}>
            <FolderOpen className="size-3.5" />
          </button>
          <button
            type="button"
            className="rounded p-1 text-muted hover:bg-elevated hover:text-danger"
            title={t("folders.remove")}
            onClick={() => api.folderRemove(f.id).then(onChanged).catch(toast.error)}
          >
            <X className="size-3.5" />
          </button>
        </div>
      ))}
      <Button size="sm" icon={<FolderPlus className="size-4" />} onClick={() => void add()}>
        {t("folders.add")}
      </Button>
    </div>
  );
}

export { FolderList };

function SaveBackups() {
  const t = useT();
  const lang = useLanguage();
  const values = useSettings((s) => s.values);
  const setSetting = useSettings((s) => s.set);
  const [gameId, setGameId] = useState<number | null>(null);
  const [folders, setFolders] = useState<GameFolder[]>([]);
  const [suggestions, setSuggestions] = useState<string[]>([]);
  const [backups, setBackups] = useState<SaveBackup[]>([]);
  const [busy, setBusy] = useState(false);
  const [restore, setRestore] = useState<SaveBackup | null>(null);

  const reload = useCallback(() => {
    if (gameId == null) return;
    api.foldersList(gameId, "saves").then(setFolders).catch(() => setFolders([]));
    api.saveBackupsList(gameId).then(setBackups).catch(() => setBackups([]));
    api.saveSuggestions(gameId).then(setSuggestions).catch(() => setSuggestions([]));
  }, [gameId]);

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
    if (gameId == null) return;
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
    if (gameId == null || !restore) return;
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
    <section className="rounded-xl border border-line bg-card p-5">
      <div className="flex flex-wrap items-center justify-between gap-3">
        <h2 className="flex items-center gap-2 text-[15px] font-semibold">
          <Save className="size-4 text-accent" /> {t("savesPage.savesTitle")}
        </h2>
        <GamePicker kind="saves" value={gameId} onChange={setGameId} />
      </div>
      <p className="mt-1 text-xs text-muted">{t("savesPage.savesText")}</p>

      {gameId == null ? (
        <p className="py-8 text-center text-sm text-muted">{t("savesPage.pickGame")}</p>
      ) : (
        <div className="mt-5 grid grid-cols-1 gap-6 lg:grid-cols-2">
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

      <div className="mt-6 flex flex-wrap items-center gap-x-8 gap-y-3 border-t border-line pt-4 text-[13px]">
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

      <ConfirmDialog
        open={restore != null}
        title={t("savesPage.restoreTitle")}
        text={t("savesPage.restoreText", { when: restore ? formatDate(restore.createdAt, lang) : "" })}
        confirmLabel={t("savesPage.restore")}
        busy={busy}
        onConfirm={() => void doRestore()}
        onClose={() => setRestore(null)}
      />
    </section>
  );
}
