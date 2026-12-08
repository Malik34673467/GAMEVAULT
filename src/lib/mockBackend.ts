// BROWSER PREVIEW ONLY.
// When the UI is opened in a normal browser tab (`npm run dev` without Tauri)
// there is no Rust backend. This tiny in-memory stand-in lets the interface be
// developed and screenshotted. It is loaded lazily and never used inside the
// desktop app; nothing here is persisted.

import type {
  AppNotification,
  Collection,
  ErrorPayload,
  GameDetails,
  GameInput,
  GameQuery,
  PersonalUpdate,
} from "../types/api";
import { labelIndex, localOverview, localQuery } from "./localQuery";

const settings: Record<string, unknown> = {
  theme: "dark",
  accentColor: "#8B6CFF",
  reducedMotion: false,
  sidebarCollapsed: false,
  demoMode: false,
  libraryView: "grid",
  cardSize: "medium",
  librarySort: { field: "title", dir: "asc" },
  showPlaytimeOnCards: true,
  showPlatformOnCards: true,
  lastPage: { page: "home" },
  profileName: "Player",
  searchHistory: [],
  featuredGameId: null,
  setupCompleted: false,
  trackingEnabled: true,
  processExclusions: [],
  steamEnabled: true,
  steamExtraLibraries: [],
  autoUpdateCheck: true,
};

// Tiny event bus so the preview can show scan progress.
const listeners = new Map<string, Set<(p: unknown) => void>>();
export function mockListen(name: string, handler: (p: unknown) => void): () => void {
  if (!listeners.has(name)) listeners.set(name, new Set());
  listeners.get(name)!.add(handler);
  return () => listeners.get(name)?.delete(handler);
}
const emit = (name: string, payload: unknown) => listeners.get(name)?.forEach((h) => h(payload));

const previewSteam = [
  { appId: "1091500", name: "Cyberpunk 2077", installDir: "D:\\SteamLibrary\\steamapps\\common\\Cyberpunk 2077", sizeBytes: 70 * 1024 ** 3, library: "D:\\SteamLibrary" },
  { appId: "359550", name: "Tom Clancy's Rainbow Six Siege", installDir: "D:\\SteamLibrary\\steamapps\\common\\Tom Clancy's Rainbow Six Siege", sizeBytes: 61 * 1024 ** 3, library: "D:\\SteamLibrary" },
  { appId: "271590", name: "Grand Theft Auto V Legacy", installDir: "C:\\Program Files (x86)\\Steam\\steamapps\\common\\Grand Theft Auto V", sizeBytes: 95 * 1024 ** 3, library: "C:\\Program Files (x86)\\Steam" },
];
const games: GameDetails[] = [];
let collections: Collection[] = [];
let notifications: AppNotification[] = [];
let nextId = 1;

const fail = (code: string, extra: Partial<ErrorPayload> = {}): never => {
  throw { code, reason: null, field: null, existingId: null, existingTitle: null, technical: code, ...extra };
};
const now = () => new Date().toISOString();
const find = (id: number) => games.find((g) => g.id === id) ?? fail("not_found");

function applyInput(g: GameDetails, input: GameInput) {
  const title = input.title.trim().replace(/\s+/g, " ");
  if (!title) fail("validation", { field: "title", reason: "empty" });
  g.title = title;
  g.description = input.description?.trim() || null;
  g.developer = input.developer?.trim() || null;
  g.publisher = input.publisher?.trim() || null;
  g.releaseDate = input.releaseDate?.trim() || null;
  g.genres = [...new Set((input.genres ?? []).map((x) => x.trim()).filter(Boolean))].sort();
  const exe = input.launch?.executablePath.trim();
  if (exe && !exe.toLowerCase().endsWith(".exe")) fail("validation", { field: "executablePath", reason: "not_executable" });
  g.launch = exe ? { executablePath: exe, arguments: input.launch?.arguments ?? null, workingDir: input.launch?.workingDir ?? null } : null;
  g.launchUri = input.launchUri?.trim() || null;
  if (g.launchUri && !/^(steam|uplay|com\.epicgames\.launcher|origin2?|link2ea|goggalaxy|battlenet):\/\//i.test(g.launchUri))
    fail("validation", { field: "launchUri", reason: "unsupported_uri" });
  g.isInstalled = !!exe || !!g.launchUri;
  g.installPath = exe ? (input.launch?.workingDir || exe.replace(/[\\/][^\\/]*$/, "")) : null;
  g.updatedAt = now();
}

function refreshCollectionCounts() {
  collections = collections.map((c) => ({ ...c, gameCount: games.filter((g) => g.collectionIds.includes(c.id)).length }));
}

type Args = Record<string, unknown>;
const handlers: Record<string, (a: Args) => unknown | Promise<unknown>> = {
  app_info: () => ({
    version: "0.3.0",
    os: "browser",
    dataDir: "(browser preview)",
    dbFile: "(none)",
    logDir: "(none)",
    schemaVersion: null,
    startupError: null,
  }),
  app_open_folder: () => undefined,
  settings_get_all: () => ({ ...settings }),
  settings_set: (a) => {
    settings[a.key as string] = a.value;
  },
  settings_reset: (a) => {
    delete settings[a.key as string];
  },
  library_platforms: () => [],
  library_query: (a) => localQuery(games, a.query as GameQuery),
  library_overview: () => localOverview(games),
  library_genres: () => labelIndex(games, "genres"),
  library_tags: () => labelIndex(games, "tags"),
  game_get: (a) => ({ ...find(a.id as number) }),
  game_check_executable: (a) => {
    const path = String(a.path);
    if (!path.toLowerCase().endsWith(".exe")) fail("validation", { field: "executablePath", reason: "not_executable" });
    const existing = games.find((g) => g.launch?.executablePath.toLowerCase() === path.toLowerCase());
    const file = path.split(/[\\/]/).pop() ?? "";
    return {
      path,
      suggestedTitle: file.replace(/\.exe$/i, "").replace(/[_-]/g, " "),
      workingDir: path.replace(/[\\/][^\\/]*$/, ""),
      existingGameId: existing?.id ?? null,
      suggestedUri: /steamapps[\\/]common/i.test(path) ? "steam://rungameid/359550" : null,
      launcherTitle: /steamapps[\\/]common/i.test(path) ? "Preview Steam Game" : null,
    };
  },
  game_add_manual: (a) => {
    const input = a.input as GameInput;
    const exe = input.launch?.executablePath.trim().toLowerCase();
    const sameExe = exe && games.find((g) => g.launch?.executablePath.toLowerCase() === exe);
    if (sameExe) fail("duplicate", { existingId: sameExe.id, existingTitle: sameExe.title });
    const sameTitle = games.find((g) => g.title.toLowerCase() === input.title.trim().toLowerCase());
    if (sameTitle && !a.allowPossibleDuplicate) fail("possible_duplicate", { existingId: sameTitle.id, existingTitle: sameTitle.title });
    const g: GameDetails = {
      id: nextId++, title: "", platformId: "manual", isInstalled: false, isFavorite: false, playtimeSeconds: 0,
      lastPlayedAt: null, addedAt: now(), coverPath: null, genres: [], completionStatus: "none", description: null,
      developer: null, publisher: null, releaseDate: null, installPath: null, sizeBytes: null, launch: null, launchUri: null, tags: [], logoPath: null, trackingEnabled: true, processNames: [],
      rating: null, notes: null, backgroundPath: null, collectionIds: [], sessionCount: 0, updatedAt: now(),
    };
    applyInput(g, input);
    games.push(g);
    notifications.unshift({ id: nextId++, kind: "game_added", params: { gameId: g.id, title: g.title }, isRead: false, createdAt: now() });
    return { ...g };
  },
  game_update: (a) => {
    const g = find(a.id as number);
    applyInput(g, a.input as GameInput);
    return { ...g };
  },
  game_update_personal: (a) => {
    const g = find(a.id as number);
    const u = a.update as PersonalUpdate;
    if (u.rating !== undefined) g.rating = u.rating;
    if (u.notes !== undefined) g.notes = u.notes?.trim() || null;
    if (u.completionStatus) g.completionStatus = u.completionStatus;
    if (u.tags) g.tags = [...new Set(u.tags.map((x) => x.trim()).filter(Boolean))].sort();
    if (u.trackingEnabled !== undefined) g.trackingEnabled = u.trackingEnabled;
    if (u.processNames) g.processNames = u.processNames;
    return { ...g };
  },
  game_set_favorite: (a) => {
    find(a.id as number).isFavorite = Boolean(a.favorite);
  },
  game_remove: (a) => {
    const i = games.findIndex((g) => g.id === a.id);
    if (i < 0) fail("not_found");
    games.splice(i, 1);
    refreshCollectionCounts();
  },
  game_launch: (a) => {
    const g = find(a.id as number);
    if (!g.launch && !g.launchUri) fail("launch", { reason: "no_launch_profile" });
    return { gameId: g.id, processId: 0, exitedEarly: false, viaLauncher: !!g.launchUri, handedOff: false, exitCode: null };
  },
  game_open_folder: () => undefined,
  artwork_set_custom: () => fail("validation", { field: "path", reason: "unsupported_image" }),
  artwork_reset: () => undefined,
  collections_list: () => [...collections].sort((x, y) => x.sortOrder - y.sortOrder),
  collection_create: (a) => {
    const name = String(a.name).trim();
    if (!name) fail("validation", { field: "name", reason: "empty" });
    if (collections.some((c) => c.name.toLowerCase() === name.toLowerCase())) fail("validation", { field: "name", reason: "already_exists" });
    const c: Collection = { id: nextId++, name, sortOrder: collections.length, gameCount: 0, coverGameId: null, coverPath: null };
    collections.push(c);
    return c.id;
  },
  collection_rename: (a) => {
    const c = collections.find((x) => x.id === a.id) ?? fail("not_found");
    c.name = String(a.name).trim();
  },
  collection_delete: (a) => {
    collections = collections.filter((c) => c.id !== a.id);
    games.forEach((g) => (g.collectionIds = g.collectionIds.filter((id) => id !== a.id)));
  },
  collections_reorder: (a) => {
    (a.ids as number[]).forEach((id, i) => {
      const c = collections.find((x) => x.id === id);
      if (c) c.sortOrder = i;
    });
  },
  collection_add_games: (a) => {
    for (const gid of a.gameIds as number[]) {
      const g = find(gid);
      if (!g.collectionIds.includes(a.id as number)) g.collectionIds.push(a.id as number);
    }
    refreshCollectionCounts();
  },
  collection_remove_game: (a) => {
    const g = find(a.gameId as number);
    g.collectionIds = g.collectionIds.filter((id) => id !== a.id);
    refreshCollectionCounts();
  },
  collection_set_cover: (a) => {
    const c = collections.find((x) => x.id === a.id) ?? fail("not_found");
    c.coverGameId = (a.gameId as number | null) ?? null;
  },
  integrations_info: () => ({
    adapters: [{ platformId: "steam", available: true, capabilities: { detection: true, installInfo: true, launching: true, metadata: false, artwork: true, achievements: false, externalPlaytime: false } }],
    steam: { platformId: "steam", lastScanAt: null, status: null, details: null, gameCount: games.filter((g) => g.platformId === "steam").length },
    steamRoot: "C:\\Program Files (x86)\\Steam",
  }),
  steam_scan: async () => {
    const libs = ["C:\\Program Files (x86)\\Steam", "D:\\SteamLibrary"];
    for (let i = 0; i < libs.length; i++) {
      emit("gv://steam-scan", { library: libs[i], libraryIndex: i, libraryCount: libs.length, found: i });
      await new Promise((r) => setTimeout(r, 400));
    }
    return {
      steamRoot: libs[0],
      libraries: libs.map((path) => ({ path, accessible: true, gameCount: 0 })),
      games: previewSteam.map((g) => {
        const existing = games.find((x) => x.platformId === "steam" && x.launchUri?.endsWith(g.appId));
        const match = games.find((x) => x.platformId === "manual" && x.title.toLowerCase().includes(g.name.split(" ")[0]!.toLowerCase()));
        return { ...g, existing: existing ? { gameId: existing.id, title: existing.title } : null, possibleMatch: !existing && match ? { gameId: match.id, title: match.title } : null };
      }),
      unreadableManifests: 0,
      cancelled: false,
    };
  },
  steam_scan_cancel: () => undefined,
  steam_import: (a) => {
    let imported = 0;
    let linked = 0;
    for (const item of a.items as Array<{ appId: string; linkToGameId: number | null }>) {
      const s = previewSteam.find((g) => g.appId === item.appId)!;
      if (item.linkToGameId != null) {
        const g = find(item.linkToGameId);
        g.platformId = "steam";
        g.launchUri = `steam://rungameid/${s.appId}`;
        linked++;
        continue;
      }
      games.push({
        id: nextId++, title: s.name, platformId: "steam", isInstalled: true, isFavorite: false, playtimeSeconds: 0,
        lastPlayedAt: null, addedAt: now(), coverPath: null, genres: [], completionStatus: "none", description: null,
        developer: null, publisher: null, releaseDate: null, installPath: s.installDir, sizeBytes: s.sizeBytes, launch: null,
        launchUri: `steam://rungameid/${s.appId}`, tags: [], logoPath: null, trackingEnabled: true, processNames: [],
        rating: null, notes: null, backgroundPath: null, collectionIds: [], sessionCount: 0, updatedAt: now(),
      });
      imported++;
    }
    notifications.unshift({ id: nextId++, kind: "steam_import", params: { count: imported + linked }, isRead: false, createdAt: now() });
    return { imported, linked, updated: 0, markedUninstalled: 0 };
  },
  tracking_running: () => [],
  sessions_list: () => [],
  session_delete: () => undefined,
  session_correct: () => undefined,
  update_status: () => ({ configured: false, currentVersion: "0.3.0" }),
  update_check: () => fail("update", { reason: "not_configured" }),
  update_install: () => fail("update", { reason: "no_update" }),
  notifications_list: () => [...notifications],
  notifications_mark_read: (a) => {
    notifications = notifications.map((n) => (a.id == null || n.id === a.id ? { ...n, isRead: true } : n));
  },
  notifications_clear: (a) => {
    notifications = a.id == null ? [] : notifications.filter((n) => n.id !== a.id);
  },
};

export async function mockInvoke<T>(cmd: string, args: Args = {}): Promise<T> {
  await new Promise((r) => setTimeout(r, 40));
  const h = handlers[cmd];
  if (!h) fail("internal", { technical: `unknown command ${cmd}` });
  return structuredClone(await h!(args)) as T;
}
