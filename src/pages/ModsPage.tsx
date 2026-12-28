import { useCallback, useEffect, useMemo, useRef, useState } from "react";
import {
  AlertTriangle,
  Check,
  ChevronDown,
  Download,
  ChevronRight,
  FilePlus2,
  Folder,
  FolderCog,
  FolderPlus,
  HelpCircle,
  Layers,
  Lock,
  Puzzle,
  Radar,
  Search,
  StickyNote,
  Trash2,
} from "lucide-react";
import { useLanguage, useT } from "../i18n";
import { api, fileUrl, onEvent, pickPaths } from "../lib/api";
import { cn, formatBytes, formatDate } from "../lib/format";
import { groupMods, type ModGroup } from "../lib/mods";
import { useLibrary } from "../stores/library";
import { useModsPage } from "../stores/modsPage";
import { toast } from "../stores/toast";
import type { GameModSuggestions, GameWithFolders, ModConflict, ModEntry, ModSuggestion, ModView, UnknownModFile } from "../types/api";
import { useFileDrop } from "../lib/drop";
import { ModImportDialog } from "../components/mods/ModImportDialog";
import { ModInbox } from "../components/mods/ModInbox";
import { FolderList } from "../components/insights/FolderList";
import { GamePicker } from "../components/insights/GamePicker";
import { Button } from "../components/ui/Button";
import { Toggle } from "../components/ui/Form";
import { Badge, Skeleton } from "../components/ui/Feedback";
import { ConfirmDialog, Modal, PromptDialog } from "../components/ui/Modal";

type Filter = "all" | "on" | "off";

export function ModsPage() {
  const t = useT();
  const version = useLibrary((s) => s.version);
  const [games, setGames] = useState<GameWithFolders[]>([]);
  const gameId = useModsPage((s) => s.gameId);
  const [scan, setScan] = useState<GameModSuggestions[] | null>(null);
  const [scanning, setScanning] = useState(false);
  const [refresh, setRefresh] = useState(0);
  const [importing, setImporting] = useState<string[] | null>(null);
  const setGameId = useCallback((v: number | null | ((cur: number | null) => number | null)) => {
    useModsPage.setState((s) => ({ gameId: typeof v === "function" ? v(s.gameId) : v }));
  }, []);
  const [inboxVersion, setInboxVersion] = useState(0);
  const dragging = useFileDrop((paths) => setImporting(paths), importing == null);

  const pickImport = async () => {
    const paths = await pickPaths(false);
    if (paths.length) setImporting(paths);
  };

  const loadGames = useCallback(() => {
    api
      .foldersOverview()
      .then((list) => {
        const withMods = list.filter((g) => g.mods > 0);
        setGames(withMods);
        setGameId((cur) => cur ?? withMods[0]?.gameId ?? null);
      })
      .catch(() => setGames([]));
  }, [setGameId]);
  useEffect(loadGames, [loadGames, version]);

  const scanAll = async () => {
    setScanning(true);
    try {
      setScan(await api.modsDetect(null));
      loadGames();
      setRefresh((r) => r + 1);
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
      setScan((cur) => cur?.map((g) => (g.gameId !== id ? g : { ...g, suggestions: g.suggestions.map((x) => (x.path === s.path ? { ...x, alreadyAdded: true } : x)) })) ?? null);
      loadGames();
      setGameId(id);
      setRefresh((r) => r + 1);
    } catch (e) {
      toast.error(e);
    }
  };

  const takeAll = async (g: GameModSuggestions) => {
    for (const s of g.suggestions.filter((x) => !x.alreadyAdded)) await take(g.gameId, s);
  };

  const open = scan?.filter((g) => g.suggestions.some((s) => !s.alreadyAdded)) ?? [];

  return (
    <div className="mx-auto max-w-6xl pb-12">
      <header className="mb-6 flex flex-wrap items-end justify-between gap-4">
        <div>
          <h1 className="text-[26px] font-bold tracking-tight">{t("modsPage.title")}</h1>
          <p className="mt-1 text-sm text-fg-2">{t("modsPage.subtitle")}</p>
        </div>
        <div className="flex flex-wrap gap-2">
          <Button icon={<Radar className="size-4" />} loading={scanning} onClick={() => void scanAll()}>
            {t("modsPage.detect.button")}
          </Button>
          <Button variant="primary" icon={<Download className="size-4" />} onClick={() => void pickImport()}>
            {t("modsPage.import")}
          </Button>
        </div>
      </header>

      <p className="-mt-3 mb-5 flex items-center gap-2 rounded-lg border border-dashed border-line px-3 py-2 text-xs text-muted">
        <Download className="size-3.5 shrink-0 text-accent" /> {t("modsPage.dropHint")}
      </p>

      {dragging && (
        <div className="pointer-events-none fixed inset-0 z-[80] flex items-center justify-center bg-[var(--gv-overlay)] backdrop-blur-[2px]">
          <div className="gv-pop-in rounded-2xl border-2 border-dashed border-accent bg-card/90 px-10 py-8 text-center shadow-gv">
            <Download className="mx-auto size-9 text-accent" />
            <p className="mt-3 text-lg font-semibold">{t("modsPage.dropTitle")}</p>
            <p className="mt-1 text-xs text-fg-2">{t("modsPage.dropText")}</p>
          </div>
        </div>
      )}

      {importing && (
        <ModImportDialog
          paths={importing}
          preferGameId={gameId}
          onClose={() => setImporting(null)}
          onDone={() => {
            loadGames();
            setRefresh((r) => r + 1);
            setInboxVersion((v) => v + 1);
          }}
        />
      )}

      <ModInbox
        version={inboxVersion}
        onAssigned={(id) => {
          loadGames();
          if (id != null) setGameId(id);
          setRefresh((r) => r + 1);
        }}
      />

      {scan && (
        <Modal
          open
          onClose={() => setScan(null)}
          title={t("modsPage.detect.title")}
          width="lg"
          footer={<Button onClick={() => setScan(null)}>{t("common.close")}</Button>}
        >
          <p className="mb-4 text-xs text-muted">{scan.length ? t("modsPage.detect.text") : t("modsPage.detect.none")}</p>
          <div className="space-y-5">
            {scan.map((g) => (
              <div key={g.gameId}>
                <div className="mb-1.5 flex items-center justify-between gap-2">
                  <p className="text-[13px] font-semibold">{g.title}</p>
                  {g.suggestions.some((s) => !s.alreadyAdded) && (
                    <Button size="sm" variant="ghost" onClick={() => void takeAll(g)}>
                      {t("modsPage.detect.takeAll")}
                    </Button>
                  )}
                </div>
                <ul className="space-y-1.5">
                  {g.suggestions.map((s) => (
                    <SuggestionRow key={s.path} s={s} onTake={() => void take(g.gameId, s)} />
                  ))}
                </ul>
              </div>
            ))}
          </div>
          {scan.length > 0 && open.length === 0 && <p className="mt-4 text-xs text-success">{t("modsPage.detect.allAdded")}</p>}
        </Modal>
      )}

      <div className="grid grid-cols-1 gap-6 lg:grid-cols-[260px_1fr]">
        <aside className="space-y-3">
          <p className="px-1 text-[11px] font-semibold tracking-wider text-muted uppercase">{t("modsPage.games")}</p>
          {games.length === 0 ? (
            <p className="rounded-lg border border-dashed border-line px-3 py-4 text-xs text-muted">{t("modsPage.noGames")}</p>
          ) : (
            <ul className="space-y-1">
              {games.map((g) => (
                <li key={g.gameId}>
                  <button
                    type="button"
                    onClick={() => setGameId(g.gameId)}
                    className={cn(
                      "flex w-full items-center gap-2 rounded-lg px-3 py-2 text-left text-[13px]",
                      gameId === g.gameId ? "bg-accent/12 text-fg" : "text-fg-2 hover:bg-elevated/60",
                    )}
                  >
                    <Puzzle className={cn("size-4 shrink-0", gameId === g.gameId ? "text-accent" : "text-muted")} />
                    <span className="min-w-0 flex-1 truncate">{g.title}</span>
                  </button>
                </li>
              ))}
            </ul>
          )}
          <div className="pt-2">
            <p className="mb-1.5 px-1 text-[11px] text-muted">{t("modsPage.otherGame")}</p>
            <GamePicker kind="mods" value={gameId} onChange={setGameId} />
          </div>
        </aside>

        {gameId == null ? (
          <div className="rounded-xl border border-dashed border-line px-6 py-14 text-center">
            <Puzzle className="mx-auto size-8 text-muted" />
            <p className="mt-3 text-sm text-fg-2">{t("modsPage.pickGame")}</p>
            <p className="mx-auto mt-2 max-w-lg text-xs text-muted">{t("modsPage.howItWorks")}</p>
          </div>
        ) : (
          <GameMods key={gameId} gameId={gameId} refresh={refresh} onFoldersChanged={loadGames} onTake={(s) => void take(gameId, s)} />
        )}
      </div>
    </div>
  );
}

/** How often the open page looks for changes in the mod folders. */
const LOOK_EVERY_MS = 3000;

function GameMods({ gameId, refresh, onFoldersChanged, onTake }: { gameId: number; refresh: number; onFoldersChanged: () => void; onTake: (s: ModSuggestion) => void }) {
  const t = useT();
  const lang = useLanguage();
  const [view, setView] = useState<ModView | null>(null);
  const [failed, setFailed] = useState(false);
  const [title, setTitle] = useState("");
  const [cover, setCover] = useState<string | null>(null);
  const [query, setQuery] = useState("");
  const [filter, setFilter] = useState<Filter>("all");
  const [open, setOpen] = useState<Set<string>>(new Set());
  const [busy, setBusy] = useState<string | null>(null);
  const [remove, setRemove] = useState<ModGroup | null>(null);
  const [notes, setNotes] = useState<ModGroup | null>(null);
  const [showFolders, setShowFolders] = useState(false);
  const [addTo, setAddTo] = useState(false);
  const [conflicts, setConflicts] = useState<ModConflict[]>([]);
  const [showConflicts, setShowConflicts] = useState(false);
  const signature = useRef<string | null>(null);
  const loading = useRef(false);
  const folders = view?.folders ?? [];
  const mods = view?.mods ?? null;
  const found = view?.suggestions ?? [];

  /** Looks into the game folders first, then shows the list – so it is always current. */
  const reload = useCallback(async () => {
    if (loading.current) return;
    loading.current = true;
    try {
      const v = await api.modsView(gameId);
      signature.current = v.signature;
      setView(v);
      setFailed(false);
      if (v.added.length > 0) {
        toast.success(t("modsPage.watch.folders", { list: v.added.join(", ") }));
        onFoldersChanged();
      } else if (v.newMods > 0) {
        toast.success(t("modsPage.watch.found", { n: v.newMods }));
      }
      setConflicts(await api.modsConflicts(gameId).catch(() => []));
    } catch {
      setFailed(true);
    } finally {
      loading.current = false;
    }
  }, [gameId, onFoldersChanged, t]);

  useEffect(() => {
    void reload();
  }, [reload, refresh]);

  useEffect(() => {
    api
      .getGame(gameId)
      .then((g) => {
        setTitle(g.title);
        setCover(g.backgroundPath ?? g.bannerPath ?? g.coverPath);
      })
      .catch(() => undefined);
  }, [gameId]);

  // Watch the folders while the page is open: new files show up by themselves.
  useEffect(() => {
    let alive = true;
    const look = async () => {
      if (!alive || document.hidden || loading.current) return;
      const now = await api.modsSignature(gameId).catch(() => null);
      if (alive && now != null && signature.current != null && now !== signature.current) await reload();
    };
    const timer = setInterval(() => void look(), LOOK_EVERY_MS);
    window.addEventListener("focus", look);
    const off = onEvent<{ gameIds: number[] }>("gv://mods-changed", (e) => {
      if (e.gameIds.includes(gameId)) void look();
    });
    return () => {
      alive = false;
      clearInterval(timer);
      window.removeEventListener("focus", look);
      void off.then((f) => f());
    };
  }, [gameId, reload]);

  const answer = async (u: UnknownModFile, isMod: boolean) => {
    try {
      await api.modsAnswer(gameId, u.folder, u.name, isMod);
    } catch (e) {
      toast.error(e);
    }
    await reload();
    onFoldersChanged();
  };

  const groups = useMemo(() => groupMods(mods ?? []), [mods]);
  const visible = useMemo(() => {
    const q = query.trim().toLowerCase();
    return groups.filter(
      (g) =>
        (filter === "all" || (filter === "on" ? g.enabled !== false : g.enabled !== true)) &&
        (!q || g.name.toLowerCase().includes(q) || g.notes?.toLowerCase().includes(q) || g.parts.some((p) => p.name.toLowerCase().includes(q))),
    );
  }, [groups, query, filter]);

  const okFolders = folders.filter((f) => f.exists);
  const activeCount = groups.filter((g) => g.enabled !== false).length;
  const folderLabel = (id: number) => {
    const f = folders.find((x) => x.id === id);
    return f?.label ?? f?.path.split(/[\\/]/).pop() ?? "";
  };

  const setGroup = async (g: ModGroup, enabled: boolean) => {
    setBusy(g.key);
    try {
      for (const p of g.parts.filter((x) => x.enabled !== enabled)) {
        await api.modSetEnabled(gameId, p.folderId, p.name, enabled);
      }
    } catch (e) {
      toast.error(e);
    } finally {
      setBusy(null);
      void reload();
    }
  };

  const setPart = async (p: ModEntry, enabled: boolean) => {
    try {
      await api.modSetEnabled(gameId, p.folderId, p.name, enabled);
    } catch (e) {
      toast.error(e);
    } finally {
      void reload();
    }
  };

  const install = async (folderId: number, directory: boolean) => {
    setAddTo(false);
    const paths = await pickPaths(directory);
    if (paths.length === 0) return;
    try {
      const n = await api.modsInstall(gameId, folderId, paths);
      toast.success(t("modsPage.installed", { n }));
      void reload();
    } catch (e) {
      toast.error(e);
    }
  };

  return (
    <section className="min-w-0 overflow-hidden rounded-xl border border-line bg-card">
      {/* Game header */}
      <div className="relative h-28 overflow-hidden">
        {cover && <img src={fileUrl(cover) ?? undefined} alt="" className="absolute inset-0 size-full object-cover opacity-40" />}
        <div className="absolute inset-0 bg-gradient-to-t from-card via-card/70 to-transparent" />
        <div className="absolute inset-x-5 bottom-3 flex flex-wrap items-end justify-between gap-3">
          <div>
            <h2 className="text-xl font-bold tracking-tight">{title}</h2>
            <p className="text-xs text-fg-2">{t("modsPage.count", { on: activeCount, total: groups.length })}</p>
          </div>
          <div className="relative flex gap-2">
            <Button size="sm" icon={<FolderCog className="size-4" />} onClick={() => setShowFolders(!showFolders)}>
              {t("modsPage.foldersButton", { n: folders.length })}
            </Button>
            <Button size="sm" variant="primary" icon={<FilePlus2 className="size-4" />} disabled={okFolders.length === 0} onClick={() => setAddTo(!addTo)}>
              {t("modsPage.addMod")}
            </Button>
            {addTo && (
              <div className="absolute top-full right-0 z-20 mt-1 w-80 rounded-lg border border-line bg-elevated p-1.5 shadow-xl">
                <p className="px-2 py-1 text-[11px] text-muted">{t("modsPage.addWhere")}</p>
                {okFolders.map((f) => (
                  <div key={f.id} className="flex items-center gap-1 rounded-md px-2 py-1.5 hover:bg-bg-2">
                    <span className="min-w-0 flex-1 truncate text-[12.5px]" title={f.path}>
                      {f.label ?? f.path.split(/[\\/]/).pop()}
                    </span>
                    <button type="button" className="rounded px-1.5 py-0.5 text-[11px] text-accent-2 hover:bg-accent/10" onClick={() => void install(f.id, false)}>
                      {t("modsPage.files")}
                    </button>
                    <button type="button" className="rounded px-1.5 py-0.5 text-[11px] text-accent-2 hover:bg-accent/10" onClick={() => void install(f.id, true)}>
                      {t("modsPage.addFolder")}
                    </button>
                  </div>
                ))}
              </div>
            )}
          </div>
        </div>
      </div>

      <div className="space-y-4 p-5 pt-3">
        {view && view.unknown.length > 0 && (
          <div className="rounded-lg border border-info/40 bg-info/6 p-3">
            <p className="flex items-center gap-2 text-[13px] font-medium">
              <HelpCircle className="size-4 text-info" /> {t("modsPage.unknown.title", { n: view.unknown.length })}
            </p>
            <p className="mt-0.5 mb-2 text-[11px] text-muted">{t("modsPage.unknown.text")}</p>
            <ul className="space-y-1.5">
              {view.unknown.slice(0, 30).map((u) => (
                <li key={`${u.folder}/${u.name}`} className="flex items-center gap-3 rounded-lg border border-line bg-bg-2/60 px-3 py-2">
                  {u.isDir ? <Folder className="size-4 shrink-0 text-muted" /> : <FilePlus2 className="size-4 shrink-0 text-muted" />}
                  <div className="min-w-0 flex-1">
                    <p className="truncate text-[13px] font-medium">{u.name}</p>
                    <p className="truncate text-[11px] text-muted" title={u.folder}>
                      {[!u.isDir && formatBytes(u.sizeBytes, lang), u.createdAt && t("modsPage.unknown.since", { date: formatDate(u.createdAt, lang) }), u.folder].filter(Boolean).join(" · ")}
                    </p>
                  </div>
                  <Button size="sm" variant="primary" onClick={() => void answer(u, true)}>
                    {t("modsPage.unknown.yes")}
                  </Button>
                  <Button size="sm" variant="ghost" onClick={() => void answer(u, false)}>
                    {t("modsPage.unknown.no")}
                  </Button>
                </li>
              ))}
            </ul>
          </div>
        )}

        {found.length > 0 && (
          <div className="rounded-lg border border-accent/30 bg-accent/6 p-3">
            <p className="mb-2 flex items-center gap-2 text-[13px] font-medium">
              <Radar className="size-4 text-accent" /> {t("modsPage.detect.forGameShort", { n: found.length })}
            </p>
            <ul className="space-y-1.5">
              {found.map((s) => (
                <SuggestionRow key={s.path} s={s} onTake={() => onTake(s)} />
              ))}
            </ul>
          </div>
        )}

        {conflicts.length > 0 && (
          <div className="rounded-lg border border-warning/40 bg-warning/6 p-3">
            <button type="button" className="flex w-full items-center gap-2 text-left text-[13px] font-medium" onClick={() => setShowConflicts(!showConflicts)}>
              <AlertTriangle className="size-4 text-warning" />
              <span className="flex-1">{t("modsPage.conflicts.title", { n: conflicts.length })}</span>
              {showConflicts ? <ChevronDown className="size-4 text-muted" /> : <ChevronRight className="size-4 text-muted" />}
            </button>
            {showConflicts && (
              <ul className="mt-2 max-h-64 space-y-1 overflow-y-auto">
                {conflicts.map((c) => (
                  <li key={c.kind + c.path} className="text-[12px]">
                    <span className="font-mono text-fg-2">{c.kind === "duplicate" ? t("modsPage.conflicts.duplicate", { id: c.path }) : c.path}</span>
                    <span className="text-muted"> — {c.mods.join(" · ")}</span>
                  </li>
                ))}
              </ul>
            )}
            <p className="mt-2 text-[11px] text-muted">{t("modsPage.conflicts.hint")}</p>
          </div>
        )}

        {showFolders && (
          <div className="rounded-lg border border-line bg-bg-2/50 p-4">
            <p className="mb-1 text-[13px] font-medium">{t("modsPage.folders")}</p>
            <p className="mb-3 text-xs text-muted">{t("modsPage.foldersHint")}</p>
            <FolderList
              gameId={gameId}
              kind="mods"
              folders={folders}
              onChanged={() => {
                void reload();
                onFoldersChanged();
              }}
            />
          </div>
        )}

        {/* Toolbar */}
        <div className="flex flex-wrap items-center gap-2">
          <div className="relative min-w-48 flex-1">
            <Search className="pointer-events-none absolute top-1/2 left-2.5 size-3.5 -translate-y-1/2 text-muted" />
            <input
              value={query}
              onChange={(e) => setQuery(e.target.value)}
              placeholder={t("modsPage.search")}
              className="h-8 w-full rounded-lg border border-line bg-bg-2 pr-2 pl-8 text-[12.5px] outline-none focus:border-accent"
            />
          </div>
          <div className="flex gap-0.5 rounded-lg border border-line bg-bg-2 p-0.5">
            {(["all", "on", "off"] as Filter[]).map((f) => (
              <button
                key={f}
                type="button"
                onClick={() => setFilter(f)}
                className={cn("rounded-md px-3 py-1 text-xs", filter === f ? "bg-elevated text-fg" : "text-muted hover:text-fg")}
              >
                {t(`modsPage.filter.${f}`)}
              </button>
            ))}
          </div>
        </div>

        {failed && mods == null ? (
          <p className="py-10 text-center text-sm text-muted">{t("modsPage.watch.failed")}</p>
        ) : mods == null ? (
          <div className="space-y-2 py-2">
            {[0, 1, 2].map((i) => (
              <Skeleton key={i} className="h-11 w-full" />
            ))}
            <p className="pt-1 text-center text-xs text-muted">{t("modsPage.watch.looking")}</p>
          </div>
        ) : okFolders.length === 0 ? (
          <p className="py-10 text-center text-sm text-muted">{t("modsPage.noFolder")}</p>
        ) : visible.length === 0 ? (
          <p className="py-10 text-center text-sm text-muted">{groups.length ? t("modsPage.noMatch") : t("modsPage.empty")}</p>
        ) : (
          <ul className="divide-y divide-line/60 rounded-lg border border-line">
            {visible.map((g) => {
              const expanded = open.has(g.key);
              const places = [...new Set(g.parts.map((p) => folderLabel(p.folderId)))];
              return (
                <li key={g.key}>
                  <div className="flex items-center gap-3 px-3 py-2.5">
                    {g.locked ? (
                      <span className="flex w-11 shrink-0 justify-center text-muted" title={t("modsPage.locked")}>
                        <Lock className="size-4" />
                      </span>
                    ) : (
                      <Toggle label={g.name} checked={g.enabled !== false} disabled={busy === g.key} onChange={(v) => void setGroup(g, v)} />
                    )}
                    <button
                      type="button"
                      className="flex min-w-0 flex-1 items-center gap-2 text-left"
                      onClick={() => {
                        const next = new Set(open);
                        if (expanded) next.delete(g.key);
                        else next.add(g.key);
                        setOpen(next);
                      }}
                    >
                      {g.parts.length > 1 ? (
                        expanded ? <ChevronDown className="size-3.5 shrink-0 text-muted" /> : <ChevronRight className="size-3.5 shrink-0 text-muted" />
                      ) : (
                        <span className="w-3.5 shrink-0" />
                      )}
                      <span className="min-w-0">
                        <span className={cn("block truncate text-[13px] font-medium", g.enabled === false && "text-muted")}>
                          {g.name}
                          {g.isNew && (
                            <Badge tone="accent" className="ml-2 align-middle">
                              {t("modsPage.new")}
                            </Badge>
                          )}
                          {g.enabled === null && <span className="ml-2 text-[11px] font-normal text-warning">{t("modsPage.mixed")}</span>}
                        </span>
                        <span className="block truncate text-[11px] text-muted">
                          {g.version && <span className="text-fg-2">v{g.version} · </span>}
                          {g.loader && <span className="text-accent-2">{g.loader} · </span>}
                          {places.join(" · ")}
                          {g.notes && <span className="text-fg-2"> · {g.notes}</span>}
                        </span>
                        {g.missingDependencies.length > 0 && (
                          <span className="flex items-center gap-1 truncate text-[11px] text-warning" title={g.missingDependencies.join(", ")}>
                            <AlertTriangle className="size-3 shrink-0" /> {t("modsPage.missingDeps", { list: g.missingDependencies.slice(0, 3).join(", ") })}
                          </span>
                        )}
                      </span>
                    </button>
                    {g.parts.length > 1 && (
                      <span className="inline-flex shrink-0 items-center gap-1 rounded-full border border-line px-2 py-0.5 text-[11px] text-fg-2">
                        <Layers className="size-3" /> {t("modsPage.parts", { n: g.parts.length })}
                      </span>
                    )}
                    <span className="w-16 shrink-0 text-right text-[11px] text-muted tabular-nums">{formatBytes(g.sizeBytes, lang)}</span>
                    <button type="button" title={t("modsPage.notes")} className="rounded p-1.5 text-muted hover:bg-elevated hover:text-fg" onClick={() => setNotes(g)}>
                      <StickyNote className="size-4" />
                    </button>
                    <button
                      type="button"
                      title={g.locked ? t("modsPage.locked") : t("modsPage.remove")}
                      disabled={g.locked}
                      className="rounded p-1.5 text-muted hover:bg-elevated hover:text-danger disabled:pointer-events-none disabled:opacity-30"
                      onClick={() => setRemove(g)}
                    >
                      <Trash2 className="size-4" />
                    </button>
                  </div>
                  {expanded && g.parts.length > 1 && (
                    <ul className="mb-2 ml-14 mr-3 space-y-1 border-l border-line pl-3">
                      {g.parts.map((p) => (
                        <li key={`${p.folderId}-${p.name}`} className="flex items-center gap-2 text-[12px]">
                          <Toggle label={p.name} checked={p.enabled} onChange={(v) => void setPart(p, v)} />
                          {p.isDir ? <Folder className="size-3.5 text-muted" /> : <FilePlus2 className="size-3.5 text-muted" />}
                          <span className={cn("min-w-0 flex-1 truncate", !p.enabled && "text-muted")}>{p.name}</span>
                          <span className="truncate text-[11px] text-muted">{folderLabel(p.folderId)}</span>
                        </li>
                      ))}
                    </ul>
                  )}
                </li>
              );
            })}
          </ul>
        )}
        <p className="text-[11px] leading-relaxed text-muted">{t("modsPage.safety")}</p>
      </div>

      <ConfirmDialog
        open={remove != null}
        title={t("modsPage.removeTitle")}
        text={t("modsPage.removeText", { name: remove?.name ?? "" })}
        confirmLabel={t("modsPage.remove")}
        danger
        onConfirm={async () => {
          if (!remove) return;
          try {
            for (const p of remove.parts) await api.modRemove(gameId, p.folderId, p.name);
            toast.success(t("modsPage.removed"));
          } catch (e) {
            toast.error(e);
          }
          setRemove(null);
          void reload();
        }}
        onClose={() => setRemove(null)}
      />
      {notes && (
        <PromptDialog
          open
          title={t("modsPage.notesTitle", { name: notes.name })}
          label={t("modsPage.notes")}
          initial={notes.notes ?? ""}
          confirmLabel={t("common.save")}
          onConfirm={(v: string) =>
            api
              .modNotes(gameId, notes.parts[0]!.name, v || null)
              .then(() => {
                setNotes(null);
                void reload();
              })
              .catch(toast.error)
          }
          onClose={() => setNotes(null)}
        />
      )}
    </section>
  );
}

function SuggestionRow({ s, onTake }: { s: ModSuggestion; onTake: () => void }) {
  const t = useT();
  return (
    <li className="flex items-center gap-3 rounded-lg border border-line bg-bg-2/60 px-3 py-2">
      <FolderPlus className="size-4 shrink-0 text-accent" />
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
