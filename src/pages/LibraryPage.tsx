import { lazy, Suspense, useEffect, useRef, useState, type ReactNode } from "react";
import { STATUS_COLOR, STATUSES } from "../lib/status";
import {
  ArrowDownWideNarrow,
  Box,
  ArrowUpNarrowWide,
  Clock,
  Dices,
  Download,
  Filter,
  Gamepad2,
  HardDrive,
  Heart,
  LayoutGrid,
  Layers,
  LibraryBig,
  List,
  MoreHorizontal,
  Plus,
  Search,
  SearchX,
  Sparkles,
  X,
} from "lucide-react";
import { useT, type TKey } from "../i18n";
import { cn } from "../lib/format";
import { useScrollMemory } from "../lib/scrollMemory";
import { actions } from "../lib/actions";
import { openMenuAt } from "../components/ui/Menu";
import { openDialog } from "../stores/dialogs";
import { EMPTY_FILTERS, useLibrary, type LibraryView, type PlaytimeRange } from "../stores/library";
import { useSettings } from "../stores/settings";
import { toast } from "../stores/toast";
import type { CardSize, PlatformId, SortField } from "../types/api";
import { GameGrid, GameList } from "../components/games/GameCollection";
import { GameShelf } from "../components/games/GameShelf";
import { SeriesView } from "../components/games/SeriesView";
import { Button, IconButton } from "../components/ui/Button";
import { Segmented, Select } from "../components/ui/Form";
import { EmptyState, Skeleton } from "../components/ui/Feedback";

// Brings the 3D engine along, so only when it is needed.
const RoomView = lazy(() => import("../components/games/RoomView").then((m) => ({ default: m.RoomView })));

const PLATFORMS: PlatformId[] = ["steam", "epic", "ubisoft", "ea", "gog", "xbox", "battlenet", "roblox", "emulator", "manual"];

export function LibraryPage() {
  const t = useT();
  const { view, filters, games, loading, collections, reload, reloadMeta, setFilters } = useLibrary();
  const chosenView = useSettings((s) => s.values.libraryView);
  const shelf = useSettings((s) => s.values.shelfEnabled);
  const vaultRoom = useSettings((s) => s.values.vaultRoom);
  const libraryView = (chosenView === "shelf" && !shelf) || (chosenView === "room" && !vaultRoom) ? "grid" : chosenView;
  const demo = useSettings((s) => s.values.demoMode);

  useEffect(() => {
    void reload();
    void reloadMeta();
  }, [reload, reloadMeta, demo]);

  const host = useRef<HTMLDivElement>(null);
  useScrollMemory(host, `library:${view.kind}:${view.kind === "collection" ? view.id : ""}:${libraryView}`, !loading && games.length > 0);

  const collection = view.kind === "collection" ? collections.find((c) => c.id === view.id) : undefined;
  const filtersActive =
    filters.search.trim() !== "" ||
    filters.platforms.length > 0 ||
    filters.genreIds.length > 0 ||
    filters.tagIds.length > 0 ||
    filters.statuses.length > 0 ||
    filters.playtime !== "any";

  return (
    <div className="flex h-full min-h-0 gap-7">
      <LibraryNav />
      <div className="flex min-w-0 flex-1 flex-col">
        <div className="mb-5 flex flex-wrap items-end justify-between gap-x-4 gap-y-3">
          <div className="max-w-full min-w-0">
            <h1 className="truncate text-[26px] font-bold tracking-tight">{collection?.name ?? t(viewLabel(view))}</h1>
            {view.kind !== "series" && <p className="mt-0.5 text-[13px] text-muted">{loading ? "…" : t("library.resultCount", { n: games.length })}</p>}
          </div>
          <div className="flex flex-wrap gap-2.5">
            <Button icon={<Dices className="size-4" />} onClick={() => openDialog({ kind: "pickGame" })}>
              {t("pick.button")}
            </Button>
            <Button data-tour="import" icon={<Download className="size-4" />} onClick={() => openDialog({ kind: "import" })}>
              {t("library.importSteam")}
            </Button>
            <Button variant="primary" icon={<Plus className="size-4" />} onClick={() => openDialog({ kind: "addGame" })}>
              {t("library.addGame")}
            </Button>
          </div>
        </div>

        {view.kind !== "series" && <Toolbar />}
        {view.kind !== "series" && filtersActive && <ActiveFilters />}

        <div ref={host} className="mt-5 min-h-0 flex-1">
          {view.kind === "series" ? (
            <SeriesView />
          ) : loading && games.length === 0 ? (
            <GridSkeleton />
          ) : games.length === 0 ? (
            filtersActive ? (
              <EmptyState
                icon={<SearchX />}
                title={t("library.noMatchesTitle")}
                text={t("library.noMatchesText")}
                action={<Button onClick={() => setFilters(EMPTY_FILTERS)}>{t("library.clearFilters")}</Button>}
              />
            ) : view.kind === "collection" ? (
              <EmptyState icon={<Layers />} title={collection?.name ?? ""} text={t("library.collectionEmpty")} />
            ) : view.kind === "all" ? (
              <EmptyState
                icon={<Gamepad2 />}
                title={t("library.emptyTitle")}
                text={t("library.emptyText")}
                action={
                  <div className="flex gap-2.5">
                    <Button variant="primary" icon={<Download className="size-4" />} onClick={() => openDialog({ kind: "import" })}>
                      {t("library.importSteam")}
                    </Button>
                    <Button icon={<Plus className="size-4" />} onClick={() => openDialog({ kind: "addGame" })}>
                      {t("library.addGame")}
                    </Button>
                  </div>
                }
              />
            ) : (
              <EmptyState icon={<Gamepad2 />} title={t("library.noMatchesTitle")} />
            )
          ) : libraryView === "room" ? (
            <Suspense fallback={null}>
              <RoomView games={games} placeKey={view.kind === "collection" ? `c${view.id}` : view.kind} />
            </Suspense>
          ) : libraryView === "shelf" ? (
            <GameShelf games={games} collectionId={collection?.id ?? null} />
          ) : libraryView === "grid" ? (
            <GameGrid games={games} collectionId={collection?.id ?? null} />
          ) : (
            <GameList games={games} collectionId={collection?.id ?? null} />
          )}
        </div>
      </div>
    </div>
  );
}

function viewLabel(view: LibraryView): TKey {
  switch (view.kind) {
    case "favorites": return "library.favorites";
    case "installed": return "library.installed";
    case "notInstalled": return "library.notInstalled";
    case "recentlyPlayed": return "library.recentlyPlayed";
    case "recentlyAdded": return "library.recentlyAdded";
    case "series": return "series.title";
    default: return "library.allGames";
  }
}

function LibraryNav() {
  const t = useT();
  const { view, setView, collections } = useLibrary();
  const entries: Array<{ view: LibraryView; icon: ReactNode }> = [
    { view: { kind: "all" }, icon: <Gamepad2 /> },
    { view: { kind: "favorites" }, icon: <Heart /> },
    { view: { kind: "installed" }, icon: <HardDrive /> },
    { view: { kind: "notInstalled" }, icon: <Download /> },
    { view: { kind: "recentlyPlayed" }, icon: <Clock /> },
    { view: { kind: "recentlyAdded" }, icon: <Sparkles /> },
    { view: { kind: "series" }, icon: <LibraryBig /> },
  ];
  const same = (a: LibraryView, b: LibraryView) =>
    a.kind === b.kind && (a.kind !== "collection" || (b.kind === "collection" && a.id === b.id));

  const row = (key: string, active: boolean, onClick: () => void, icon: ReactNode, label: string, extra?: ReactNode) => (
    <div key={key} className="group relative">
      <button
        type="button"
        onClick={onClick}
        aria-current={active ? "true" : undefined}
        className={cn(
          "flex h-9 w-full items-center gap-2.5 rounded-lg px-2.5 text-[13px] transition-colors",
          active ? "bg-elevated font-medium text-fg" : "text-fg-2 hover:bg-elevated/60 hover:text-fg",
        )}
      >
        <span className={cn("shrink-0 [&>svg]:size-4", active ? "text-accent" : "text-muted")}>{icon}</span>
        <span className="truncate">{label}</span>
      </button>
      {extra}
    </div>
  );

  return (
    <aside className="w-48 shrink-0 overflow-y-auto">
      <p className="mb-2 px-2.5 text-[11px] font-semibold tracking-wider text-muted uppercase">{t("library.views")}</p>
      <div className="space-y-0.5">
        {entries.map((e) => row(e.view.kind, same(view, e.view), () => setView(e.view), e.icon, t(viewLabel(e.view))))}
      </div>

      <div className="mt-7 mb-2 flex items-center justify-between px-2.5">
        <p className="text-[11px] font-semibold tracking-wider text-muted uppercase">{t("library.collections")}</p>
        <IconButton size="sm" label={t("library.newCollection")} className="-mr-1.5 size-6" onClick={() => openDialog({ kind: "createCollection" })}>
          <Plus className="size-3.5" />
        </IconButton>
      </div>
      {collections.length === 0 && <p className="px-2.5 text-xs text-muted">{t("library.noCollections")}</p>}
      <div className="space-y-0.5">
        {collections.map((c, i) =>
          row(
            `c${c.id}`,
            view.kind === "collection" && view.id === c.id,
            () => setView({ kind: "collection", id: c.id }),
            <Layers />,
            c.name,
            <>
              <span className="pointer-events-none absolute top-1/2 right-2.5 -translate-y-1/2 text-[11px] text-muted group-hover:opacity-0">
                {c.gameCount}
              </span>
              <button
                type="button"
                aria-label={`${t("common.more")}: ${c.name}`}
                className="absolute top-1/2 right-1 flex size-7 -translate-y-1/2 items-center justify-center rounded-md text-muted opacity-0 group-hover:opacity-100 hover:bg-card hover:text-fg focus:opacity-100"
                onClick={(e) =>
                  openMenuAt(e.currentTarget, [
                    { label: t("common.rename"), onSelect: () => openDialog({ kind: "renameCollection", id: c.id, name: c.name }) },
                    { label: t("common.moveUp"), disabled: i === 0, onSelect: () => void actions.moveCollection(c.id, -1).catch(toast.error) },
                    { label: t("common.moveDown"), disabled: i === collections.length - 1, onSelect: () => void actions.moveCollection(c.id, 1).catch(toast.error) },
                    { type: "separator" },
                    { label: t("library.deleteCollection"), danger: true, onSelect: () => openDialog({ kind: "deleteCollection", id: c.id, name: c.name }) },
                  ])
                }
              >
                <MoreHorizontal className="size-4" />
              </button>
            </>,
          ),
        )}
      </div>
    </aside>
  );
}

function Toolbar() {
  const t = useT();
  const { filters, setFilters, reload } = useLibrary();
  const shelf = useSettings((s) => s.values.shelfEnabled);
  const chosenView = useSettings((s) => s.values.libraryView);
  const vaultRoom = useSettings((s) => s.values.vaultRoom);
  const libraryView = (chosenView === "shelf" && !shelf) || (chosenView === "room" && !vaultRoom) ? "grid" : chosenView;
  const cardSize = useSettings((s) => s.values.cardSize);
  const sort = useSettings((s) => s.values.librarySort);
  const setSetting = useSettings((s) => s.set);
  const [search, setSearch] = useState(filters.search);
  const [filtersOpen, setFiltersOpen] = useState(false);

  // Keep the box in sync when the global search sets a library search.
  useEffect(() => setSearch(filters.search), [filters.search]);
  useEffect(() => {
    if (search === filters.search) return;
    const timer = setTimeout(() => setFilters({ search }), 180);
    return () => clearTimeout(timer);
  }, [search, filters.search, setFilters]);

  const filterCount =
    filters.platforms.length + filters.genreIds.length + filters.tagIds.length + filters.statuses.length + (filters.playtime !== "any" ? 1 : 0);
  const changeSort = (field: SortField, dir = sort.dir) =>
    setSetting("librarySort", { field, dir }).then(reload).catch(toast.error);

  return (
    <div className="flex flex-wrap items-center gap-2.5">
      <div className="relative w-60 min-w-44 shrink">
        <Search className="pointer-events-none absolute top-1/2 left-3 size-4 -translate-y-1/2 text-muted" />
        <input
          value={search}
          onChange={(e) => setSearch(e.target.value)}
          placeholder={t("library.searchPlaceholder")}
          aria-label={t("library.searchPlaceholder")}
          spellCheck={false}
          className="h-9 w-full rounded-lg border border-line bg-bg-2 pr-8 pl-9 text-sm placeholder:text-muted focus:border-accent focus:outline-none"
        />
        {search && (
          <button type="button" aria-label={t("search.clear")} onClick={() => setSearch("")} className="absolute top-1/2 right-2.5 -translate-y-1/2 text-muted hover:text-fg">
            <X className="size-4" />
          </button>
        )}
      </div>

      <div className="relative">
        <Button icon={<Filter className="size-4" />} onClick={() => setFiltersOpen((o) => !o)} aria-expanded={filtersOpen}>
          {t("library.filters")}
          {filterCount > 0 && (
            <span className="ml-0.5 rounded-full bg-accent px-1.5 text-[11px] leading-[18px] font-semibold text-accent-fg">{filterCount}</span>
          )}
        </Button>
        {filtersOpen && <FilterPanel onClose={() => setFiltersOpen(false)} />}
      </div>

      <div className="ml-auto flex items-center gap-2.5">
        <Select value={sort.field} onChange={(e) => void changeSort(e.target.value as SortField)} className="w-44" aria-label={t("library.sortBy")} title={t("library.sortBy")}>
          {(["title", "lastPlayed", "playtime", "added", "platform", "installed"] as SortField[]).map((f) => (
            <option key={f} value={f}>
              {t(`library.sort.${f}`)}
            </option>
          ))}
        </Select>
        <IconButton
          label={sort.dir === "asc" ? t("library.ascending") : t("library.descending")}
          onClick={() => void changeSort(sort.field, sort.dir === "asc" ? "desc" : "asc")}
        >
          {sort.dir === "asc" ? <ArrowUpNarrowWide className="size-4.5" /> : <ArrowDownWideNarrow className="size-4.5" />}
        </IconButton>
        {(libraryView === "grid" || libraryView === "shelf") && (
          <Select value={cardSize} onChange={(e) => setSetting("cardSize", e.target.value as CardSize).catch(toast.error)} className="w-28" aria-label={t("library.cardSize")}>
            {(["small", "medium", "large"] as CardSize[]).map((s) => (
              <option key={s} value={s}>
                {t(`library.sizes.${s}`)}
              </option>
            ))}
          </Select>
        )}
        <Segmented
          label={t("library.gridView")}
          iconOnly
          value={libraryView}
          onChange={(v) => setSetting("libraryView", v).catch(toast.error)}
          options={[
            { value: "grid", label: t("library.gridView"), icon: <LayoutGrid className="size-4" /> },
            { value: "list", label: t("library.listView"), icon: <List className="size-4" /> },
            ...(shelf ? [{ value: "shelf" as const, label: t("library.shelfView"), icon: <LibraryBig className="size-4" /> }] : []),
            ...(vaultRoom ? [{ value: "room" as const, label: t("library.roomView"), icon: <Box className="size-4" /> }] : []),
          ]}
        />
      </div>
    </div>
  );
}

function Chip(props: { active: boolean; onClick: () => void; children: ReactNode }) {
  return (
    <button
      type="button"
      aria-pressed={props.active}
      onClick={props.onClick}
      className={cn(
        "rounded-lg border px-2.5 py-1 text-xs transition-colors",
        props.active ? "border-accent bg-accent/15 text-fg" : "border-line text-fg-2 hover:border-line-strong hover:text-fg",
      )}
    >
      {props.children}
    </button>
  );
}

function FilterPanel({ onClose }: { onClose: () => void }) {
  const t = useT();
  const { filters, setFilters, genres, tags } = useLibrary();
  const panel = useRef<HTMLDivElement>(null);

  useEffect(() => {
    const onDown = (e: MouseEvent) => {
      const target = e.target as HTMLElement;
      if (!panel.current?.contains(target) && !target.closest("[aria-expanded]")) onClose();
    };
    const onKey = (e: KeyboardEvent) => e.key === "Escape" && onClose();
    window.addEventListener("mousedown", onDown);
    window.addEventListener("keydown", onKey);
    return () => {
      window.removeEventListener("mousedown", onDown);
      window.removeEventListener("keydown", onKey);
    };
  }, [onClose]);

  const toggle = <T,>(list: T[], v: T) => (list.includes(v) ? list.filter((x) => x !== v) : [...list, v]);
  const ranges: PlaytimeRange[] = ["any", "none", "under2", "2to10", "over10"];
  const rangeLabel: Record<PlaytimeRange, TKey> = {
    any: "library.playtimeAny",
    none: "library.playtimeNone",
    under2: "library.playtimeUnder2",
    "2to10": "library.playtime2to10",
    over10: "library.playtimeOver10",
  };

  const section = (title: string, children: ReactNode) => (
    <div>
      <p className="mb-2 text-[11px] font-semibold tracking-wider text-muted uppercase">{title}</p>
      <div className="flex flex-wrap gap-1.5">{children}</div>
    </div>
  );

  return (
    <div ref={panel} className="gv-pop-in absolute top-11 left-0 z-30 w-[420px] space-y-5 rounded-xl border border-line bg-elevated p-5 shadow-gv">
      {section(
        t("library.platform"),
        PLATFORMS.map((p) => (
          <Chip key={p} active={filters.platforms.includes(p)} onClick={() => setFilters({ platforms: toggle(filters.platforms, p) })}>
            {t(`platforms.${p}`)}
          </Chip>
        )),
      )}
      {section(
        t("library.status"),
        STATUSES.map((st) => (
          <Chip key={st} active={filters.statuses.includes(st)} onClick={() => setFilters({ statuses: toggle(filters.statuses, st) })}>
            <span className="mr-1.5 inline-block size-1.5 rounded-full align-middle" style={{ background: STATUS_COLOR[st] }} />
            {t(`completion.${st}`)}
          </Chip>
        )),
      )}
      {genres.length > 0 &&
        section(
          t("library.genre"),
          genres.map((g) => (
            <Chip key={g.id} active={filters.genreIds.includes(g.id)} onClick={() => setFilters({ genreIds: toggle(filters.genreIds, g.id) })}>
              {g.name} <span className="text-muted">{g.gameCount}</span>
            </Chip>
          )),
        )}
      {tags.length > 0 &&
        section(
          t("library.tags"),
          tags.map((g) => (
            <Chip key={g.id} active={filters.tagIds.includes(g.id)} onClick={() => setFilters({ tagIds: toggle(filters.tagIds, g.id) })}>
              {g.name} <span className="text-muted">{g.gameCount}</span>
            </Chip>
          )),
        )}
      {section(
        t("library.playtime"),
        ranges.map((r) => (
          <Chip key={r} active={filters.playtime === r} onClick={() => setFilters({ playtime: r })}>
            {t(rangeLabel[r])}
          </Chip>
        )),
      )}
      <div className="flex justify-end border-t border-line pt-4">
        <Button size="sm" variant="ghost" onClick={() => setFilters({ ...EMPTY_FILTERS, search: filters.search })}>
          {t("library.clearFilters")}
        </Button>
      </div>
    </div>
  );
}

function ActiveFilters() {
  const t = useT();
  const { filters, setFilters, genres, tags } = useLibrary();
  const chips: Array<{ label: string; remove: () => void }> = [];
  if (filters.search.trim()) chips.push({ label: `"${filters.search.trim()}"`, remove: () => setFilters({ search: "" }) });
  for (const p of filters.platforms) chips.push({ label: t(`platforms.${p}`), remove: () => setFilters({ platforms: filters.platforms.filter((x) => x !== p) }) });
  for (const id of filters.genreIds) {
    const g = genres.find((x) => x.id === id);
    if (g) chips.push({ label: g.name, remove: () => setFilters({ genreIds: filters.genreIds.filter((x) => x !== id) }) });
  }
  for (const id of filters.tagIds) {
    const g = tags.find((x) => x.id === id);
    if (g) chips.push({ label: `#${g.name}`, remove: () => setFilters({ tagIds: filters.tagIds.filter((x) => x !== id) }) });
  }
  for (const st of filters.statuses) chips.push({ label: t(`completion.${st}`), remove: () => setFilters({ statuses: filters.statuses.filter((x) => x !== st) }) });
  if (filters.playtime !== "any") chips.push({ label: t("library.playtime"), remove: () => setFilters({ playtime: "any" }) });

  return (
    <div className="mt-3 flex flex-wrap items-center gap-1.5">
      {chips.map((c) => (
        <span key={c.label} className="inline-flex items-center gap-1 rounded-lg border border-accent/30 bg-accent/10 py-0.5 pr-1 pl-2.5 text-xs">
          {c.label}
          <button type="button" onClick={c.remove} aria-label={`${t("common.remove")}: ${c.label}`} className="rounded p-0.5 text-muted hover:text-fg">
            <X className="size-3" />
          </button>
        </span>
      ))}
      <button type="button" onClick={() => setFilters(EMPTY_FILTERS)} className="ml-1 text-xs text-muted hover:text-fg">
        {t("library.clearFilters")}
      </button>
    </div>
  );
}

function GridSkeleton() {
  return (
    <div className="grid gap-x-5 gap-y-6" style={{ gridTemplateColumns: "repeat(auto-fill, minmax(168px, 1fr))" }}>
      {Array.from({ length: 12 }, (_, i) => (
        <div key={i}>
          <Skeleton className="aspect-[2/3] w-full rounded-xl" />
          <Skeleton className="mt-2.5 h-3.5 w-3/4" />
        </div>
      ))}
    </div>
  );
}
