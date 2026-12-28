import { create } from "zustand";
import { data } from "../lib/data";
import type { Collection, GameQuery, GameSummary, NamedItem, PlatformId, CompletionStatus } from "../types/api";
import { useSettings } from "./settings";

export type LibraryView =
  | { kind: "all" }
  | { kind: "favorites" }
  | { kind: "installed" }
  | { kind: "notInstalled" }
  | { kind: "recentlyPlayed" }
  | { kind: "recentlyAdded" }
  | { kind: "series" }
  | { kind: "collection"; id: number };

export type PlaytimeRange = "any" | "none" | "under2" | "2to10" | "over10";

export interface LibraryFilters {
  search: string;
  platforms: PlatformId[];
  genreIds: number[];
  tagIds: number[];
  playtime: PlaytimeRange;
  statuses: CompletionStatus[];
}

export const EMPTY_FILTERS: LibraryFilters = { search: "", platforms: [], genreIds: [], tagIds: [], playtime: "any", statuses: [] };

interface LibraryState {
  view: LibraryView;
  filters: LibraryFilters;
  games: GameSummary[];
  loading: boolean;
  error: unknown;
  collections: Collection[];
  genres: NamedItem[];
  tags: NamedItem[];
  /** Incremented after every change; pages re-fetch when it changes. */
  version: number;

  setView: (view: LibraryView) => void;
  setFilters: (patch: Partial<LibraryFilters>) => void;
  resetFilters: () => void;
  reload: () => Promise<void>;
  reloadMeta: () => Promise<void>;
  bump: () => void;
}

export function buildQuery(view: LibraryView, f: LibraryFilters): GameQuery {
  const sort = useSettings.getState().values.librarySort;
  const q: GameQuery = {
    search: f.search.trim() || null,
    platforms: f.platforms,
    genreIds: f.genreIds,
    tagIds: f.tagIds,
    statuses: f.statuses,
    sort: sort.field,
    sortDir: sort.dir,
  };
  switch (view.kind) {
    case "favorites": q.favoritesOnly = true; break;
    case "installed": q.installed = true; q.groupRoblox = true; break;
    case "notInstalled": q.installed = false; q.groupRoblox = true; break;
    case "recentlyPlayed": q.recentlyPlayed = true; break;
    case "recentlyAdded": q.recentlyAdded = true; break;
    case "collection": q.collectionId = view.id; break;
    case "all": q.groupRoblox = true; break;
  }
  switch (f.playtime) {
    case "none": q.maxPlaytimeMinutes = 0; break;
    case "under2": q.maxPlaytimeMinutes = 119; break;
    case "2to10": q.minPlaytimeMinutes = 120; q.maxPlaytimeMinutes = 600; break;
    case "over10": q.minPlaytimeMinutes = 601; break;
    case "any": break;
  }
  return q;
}

let requestSeq = 0;

export const useLibrary = create<LibraryState>((set, get) => ({
  view: { kind: "all" },
  filters: EMPTY_FILTERS,
  games: [],
  loading: true,
  error: null,
  collections: [],
  genres: [],
  tags: [],
  version: 0,

  setView: (view) => {
    set({ view });
    void get().reload();
  },
  setFilters: (patch) => {
    set((s) => ({ filters: { ...s.filters, ...patch } }));
    void get().reload();
  },
  resetFilters: () => {
    set({ filters: EMPTY_FILTERS });
    void get().reload();
  },
  reload: async () => {
    const seq = ++requestSeq;
    set({ loading: true });
    try {
      const games = await data.queryGames(buildQuery(get().view, get().filters));
      // Ignore stale responses from slower earlier requests.
      if (seq === requestSeq) set({ games, loading: false, error: null });
    } catch (error) {
      if (seq === requestSeq) set({ loading: false, error });
    }
  },
  reloadMeta: async () => {
    const [collections, genres, tags] = await Promise.all([data.collections(), data.genres(), data.tags()]);
    const view = get().view;
    // A deleted collection must not stay selected.
    if (view.kind === "collection" && !collections.some((c) => c.id === view.id)) {
      set({ view: { kind: "all" } });
    }
    // Drop filter ids that no longer exist.
    const f = get().filters;
    set({
      collections,
      genres,
      tags,
      filters: {
        ...f,
        genreIds: f.genreIds.filter((id) => genres.some((g) => g.id === id)),
        tagIds: f.tagIds.filter((id) => tags.some((t) => t.id === id)),
      },
    });
  },
  bump: () => {
    set((s) => ({ version: s.version + 1 }));
    void get().reload();
    void get().reloadMeta();
  },
}));
