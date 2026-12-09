import { useCallback, useEffect, useMemo, useState } from "react";
import { Check, FileArchive, FilePlus2, Folder, FolderPlus, Puzzle, Radar, Search, StickyNote, Trash2 } from "lucide-react";
import { useLanguage, useT } from "../i18n";
import { api, pickPaths } from "../lib/api";
import { cn, formatBytes, formatDate } from "../lib/format";
import { toast } from "../stores/toast";
import type { GameFolder, GameModSuggestions, ModEntry, ModSuggestion } from "../types/api";
import { GamePicker } from "../components/insights/GamePicker";
import { FolderList } from "./BackupsPage";
import { Button } from "../components/ui/Button";
import { Toggle } from "../components/ui/Form";
import { ConfirmDialog, PromptDialog } from "../components/ui/Modal";

export function ModsPage() {
  const t = useT();
  const lang = useLanguage();
  const [gameId, setGameId] = useState<number | null>(null);
  const [folders, setFolders] = useState<GameFolder[]>([]);
  const [mods, setMods] = useState<ModEntry[]>([]);
  const [filter, setFilter] = useState("");
  const [busy, setBusy] = useState<string | null>(null);
  const [remove, setRemove] = useState<ModEntry | null>(null);
  const [notes, setNotes] = useState<ModEntry | null>(null);

  const [found, setFound] = useState<GameModSuggestions[] | null>(null);
  const [scanning, setScanning] = useState(false);
  const [gameFound, setGameFound] = useState<ModSuggestion[]>([]);

  const reload = useCallback(() => {
    if (gameId == null) return;
    api.foldersList(gameId, "mods").then(setFolders).catch(() => setFolders([]));
    api.modsList(gameId).then(setMods).catch(() => setMods([]));
    api
      .modsDetect(gameId)
      .then((r) => setGameFound(r[0]?.suggestions.filter((s) => !s.alreadyAdded) ?? []))
      .catch(() => setGameFound([]));
  }, [gameId]);

  const scanAll = async () => {
    setScanning(true);
    try {
      setFound(await api.modsDetect(null));
    } catch (e) {
      toast.error(e);
    } finally {
      setScanning(false);
    }
  };

  const take = async (id: number, s: ModSuggestion) => {
    try {
      await api.folderAdd(id, "mods", s.path, s.pattern, s.label);
      toast.success(t("modsPage.detect.added", { n: s.mods }));
      setFound((f) => f?.map((g) => (g.gameId !== id ? g : { ...g, suggestions: g.suggestions.map((x) => (x.path === s.path ? { ...x, alreadyAdded: true } : x)) })) ?? null);
      if (gameId === id) reload();
      else setGameId(id);
    } catch (e) {
      toast.error(e);
    }
  };

  useEffect(() => {
    setFolders([]);
    setMods([]);
    reload();
  }, [reload]);

  const visible = useMemo(() => {
    const q = filter.trim().toLowerCase();
    return q ? mods.filter((m) => m.name.toLowerCase().includes(q) || m.notes?.toLowerCase().includes(q)) : mods;
  }, [mods, filter]);

  const enabledCount = mods.filter((m) => m.enabled).length;
  const okFolders = folders.filter((f) => f.exists);

  const toggle = async (m: ModEntry, enabled: boolean) => {
    if (gameId == null) return;
    setBusy(m.name);
    try {
      await api.modSetEnabled(gameId, m.folderId, m.name, enabled);
      reload();
    } catch (e) {
      toast.error(e);
    } finally {
      setBusy(null);
    }
  };

  const install = async (folderId: number, directory: boolean) => {
    if (gameId == null) return;
    const paths = await pickPaths(directory);
    if (paths.length === 0) return;
    try {
      const n = await api.modsInstall(gameId, folderId, paths);
      toast.success(t("modsPage.installed", { n }));
      reload();
    } catch (e) {
      toast.error(e);
    }
  };

  return (
    <div className="mx-auto max-w-5xl space-y-6 pb-12">
      <header className="flex flex-wrap items-end justify-between gap-4">
        <div>
          <h1 className="text-[26px] font-bold tracking-tight">{t("modsPage.title")}</h1>
          <p className="mt-1 text-sm text-fg-2">{t("modsPage.subtitle")}</p>
        </div>
        <div className="flex flex-wrap items-center gap-2">
          <Button icon={<Radar className="size-4" />} loading={scanning} onClick={() => void scanAll()}>
            {t("modsPage.detect.button")}
          </Button>
          <GamePicker kind="mods" value={gameId} onChange={setGameId} />
        </div>
      </header>

      {found && (
        <section className="rounded-xl border border-accent/30 bg-card p-5">
          <h2 className="text-[15px] font-semibold">{t("modsPage.detect.title")}</h2>
          <p className="mt-1 mb-4 text-xs text-muted">{found.length ? t("modsPage.detect.text") : t("modsPage.detect.none")}</p>
          <div className="space-y-4">
            {found.map((g) => (
              <div key={g.gameId}>
                <p className="mb-1.5 text-[13px] font-medium">{g.title}</p>
                <ul className="space-y-1.5">
                  {g.suggestions.map((s) => (
                    <SuggestionRow key={s.path} s={s} onTake={() => void take(g.gameId, s)} />
                  ))}
                </ul>
              </div>
            ))}
          </div>
        </section>
      )}

      {gameId == null ? (
        <div className="rounded-xl border border-dashed border-line px-6 py-14 text-center">
          <Puzzle className="mx-auto size-8 text-muted" />
          <p className="mt-3 text-sm text-fg-2">{t("modsPage.pickGame")}</p>
          <p className="mx-auto mt-2 max-w-lg text-xs text-muted">{t("modsPage.howItWorks")}</p>
        </div>
      ) : (
        <>
          {gameFound.length > 0 && (
            <section className="rounded-xl border border-accent/30 bg-card p-5">
              <h2 className="text-[15px] font-semibold">{t("modsPage.detect.forGame")}</h2>
              <p className="mt-1 mb-3 text-xs text-muted">{t("modsPage.detect.text")}</p>
              <ul className="space-y-1.5">
                {gameFound.map((s) => (
                  <SuggestionRow key={s.path} s={s} onTake={() => void take(gameId, s)} />
                ))}
              </ul>
            </section>
          )}
          <section className="rounded-xl border border-line bg-card p-5">
            <h2 className="mb-1 text-[15px] font-semibold">{t("modsPage.folders")}</h2>
            <p className="mb-3 text-xs text-muted">{t("modsPage.foldersHint")}</p>
            <FolderList gameId={gameId} kind="mods" folders={folders} onChanged={reload} />
          </section>

          <section className="rounded-xl border border-line bg-card p-5">
            <div className="mb-4 flex flex-wrap items-center justify-between gap-3">
              <h2 className="text-[15px] font-semibold">
                {t("modsPage.list")} <span className="ml-1 text-xs font-normal text-muted">{t("modsPage.count", { on: enabledCount, total: mods.length })}</span>
              </h2>
              <div className="flex flex-wrap items-center gap-2">
                <div className="relative">
                  <Search className="pointer-events-none absolute top-1/2 left-2.5 size-3.5 -translate-y-1/2 text-muted" />
                  <input
                    value={filter}
                    onChange={(e) => setFilter(e.target.value)}
                    placeholder={t("modsPage.search")}
                    className="h-8 w-48 rounded-lg border border-line bg-bg-2 pr-2 pl-8 text-[12.5px] outline-none focus:border-accent"
                  />
                </div>
                {okFolders.map((f) => (
                  <div key={f.id} className="flex gap-1" title={f.path}>
                    <Button size="sm" icon={<FilePlus2 className="size-4" />} onClick={() => void install(f.id, false)}>
                      {okFolders.length > 1 ? t("modsPage.addFilesTo", { folder: f.path.split(/[\\/]/).pop() ?? "" }) : t("modsPage.addFiles")}
                    </Button>
                    <Button size="sm" variant="ghost" icon={<FolderPlus className="size-4" />} onClick={() => void install(f.id, true)}>
                      {t("modsPage.addFolder")}
                    </Button>
                  </div>
                ))}
              </div>
            </div>
            {okFolders.length === 0 ? (
              <p className="py-6 text-center text-sm text-muted">{t("modsPage.noFolder")}</p>
            ) : visible.length === 0 ? (
              <p className="py-6 text-center text-sm text-muted">{mods.length ? t("modsPage.noMatch") : t("modsPage.empty")}</p>
            ) : (
              <ul className="divide-y divide-line/70">
                {visible.map((m) => (
                  <li key={`${m.folderId}-${m.name}-${m.enabled}`} className="flex items-center gap-3 py-2.5">
                    <Toggle label={m.name} checked={m.enabled} disabled={busy === m.name} onChange={(v) => void toggle(m, v)} />
                    {m.isDir ? <Folder className="size-4 shrink-0 text-muted" /> : <FileArchive className="size-4 shrink-0 text-muted" />}
                    <div className="min-w-0 flex-1">
                      <p className={cn("truncate text-[13px] font-medium", !m.enabled && "text-muted line-through decoration-muted/40")}>{m.name}</p>
                      <p className="truncate text-[11px] text-muted">
                        {formatBytes(m.sizeBytes, lang)}
                        {m.modifiedAt && ` · ${formatDate(m.modifiedAt, lang)}`}
                        {okFolders.length > 1 && ` · ${m.folder}`}
                        {m.notes && <span className="text-fg-2"> · {m.notes}</span>}
                      </p>
                    </div>
                    <button type="button" title={t("modsPage.notes")} className="rounded p-1.5 text-muted hover:bg-elevated hover:text-fg" onClick={() => setNotes(m)}>
                      <StickyNote className="size-4" />
                    </button>
                    <button type="button" title={t("modsPage.remove")} className="rounded p-1.5 text-muted hover:bg-elevated hover:text-danger" onClick={() => setRemove(m)}>
                      <Trash2 className="size-4" />
                    </button>
                  </li>
                ))}
              </ul>
            )}
            <p className="mt-4 text-[11px] leading-relaxed text-muted">{t("modsPage.safety")}</p>
          </section>
        </>
      )}

      <ConfirmDialog
        open={remove != null}
        title={t("modsPage.removeTitle")}
        text={t("modsPage.removeText", { name: remove?.name ?? "" })}
        confirmLabel={t("modsPage.remove")}
        danger
        onConfirm={() => {
          if (!remove || gameId == null) return;
          api
            .modRemove(gameId, remove.folderId, remove.name)
            .then(() => {
              toast.success(t("modsPage.removed"));
              setRemove(null);
              reload();
            })
            .catch(toast.error);
        }}
        onClose={() => setRemove(null)}
      />
      {notes && gameId != null && (
        <PromptDialog
          open
          title={t("modsPage.notesTitle", { name: notes.name })}
          label={t("modsPage.notes")}
          initial={notes.notes ?? ""}
          confirmLabel={t("common.save")}
          onConfirm={(v: string) =>
            api
              .modNotes(gameId, notes.name, v || null)
              .then(() => {
                setNotes(null);
                reload();
              })
              .catch(toast.error)
          }
          onClose={() => setNotes(null)}
        />
      )}
    </div>
  );
}

function SuggestionRow({ s, onTake }: { s: ModSuggestion; onTake: () => void }) {
  const t = useT();
  return (
    <li className="flex items-center gap-3 rounded-lg border border-line bg-bg-2/60 px-3 py-2">
      <Radar className="size-4 shrink-0 text-accent" />
      <div className="min-w-0 flex-1">
        <p className="truncate text-[13px] font-medium">
          {s.label} <span className="font-normal text-muted">· {t("modsPage.detect.count", { n: s.mods })}</span>
        </p>
        <p className="truncate font-mono text-[11px] text-muted" title={s.path}>
          {s.path}
        </p>
        <p className="truncate text-[11px] text-fg-2" title={s.examples.join(", ")}>
          {s.examples.join(", ")}
          {s.mods > s.examples.length && " …"}
        </p>
      </div>
      {s.alreadyAdded ? (
        <span className="inline-flex shrink-0 items-center gap-1 text-[11px] text-success">
          <Check className="size-3.5" /> {t("modsPage.detect.already")}
        </span>
      ) : (
        <Button size="sm" variant="primary" onClick={onTake}>
          {t("modsPage.detect.take")}
        </Button>
      )}
    </li>
  );
}
