// BROWSER PREVIEW ONLY.
// When the UI is opened in a normal browser tab (`npm run dev` without Tauri)
// there is no Rust backend. This tiny in-memory stand-in lets the interface be
// developed and screenshotted. It is loaded lazily and never used inside the
// desktop app; nothing here is persisted.

import type {
  PlatformId,
  AppNotification,
  Collection,
  ErrorPayload,
  GameDetails,
  GameInput,
  GameQuery,
  MirrorSession,
  PersonalUpdate,
  PhonePhoto,
  RemoteDevice,
  RemoteLogEntry,
} from "../types/api";
import { REMOTE_PERMISSIONS } from "../types/api";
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
  showStatusOnCards: true,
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
  onlineMetadata: true,
  disabledPlatforms: [],
  steamUserId: null,
  achievementsAutoSync: true,
  mediaDirs: [],
  mediaAutoScan: true,
  mediaSteamScreenshots: true,
  backupAuto: true,
  backupKeep: 10,
  backupDir: null,
  statsRange: "30d",
  galleryView: "grid",
};

// Tiny event bus so the preview can show scan progress.
const listeners = new Map<string, Set<(p: unknown) => void>>();
// eslint-disable-next-line @typescript-eslint/no-explicit-any
let guardianApps: any[] = [
  { id: 1, name: "Cyberpunk 2077", path: "D:\\SteamLibrary\\steamapps\\common\\Cyberpunk 2077", gameId: 1, platformId: "steam", platformGameId: "1091500", version: "3.0.79.1", createdAt: new Date().toISOString(), lastScanAt: new Date().toISOString(), state: "suspicious", files: 4821, bytes: 70e9, pending: 3, snapshots: 1 },
  { id: 2, name: "Discord", path: "C:\\Users\\Preview\\AppData\\Local\\Discord", gameId: null, platformId: null, platformGameId: null, version: "1.0.9185.0", createdAt: new Date().toISOString(), lastScanAt: new Date().toISOString(), state: "ok", files: 310, bytes: 420e6, pending: 0, snapshots: 0 },
];
// eslint-disable-next-line @typescript-eslint/no-explicit-any
let automationRules: any[] = [
  { id: 1, name: "Discord zum Spielen", enabled: true, critical: false, createdAt: new Date().toISOString(), updatedAt: new Date().toISOString(), lastRunAt: new Date().toISOString(), confirmedCritical: false,
    trigger: { type: "gameStart", gameId: null }, conditions: [{ type: "processNotRunning", name: "Discord.exe" }], actions: [{ type: "launchApp", path: "C:\\Users\\Preview\\AppData\\Local\\Discord\\Update.exe", args: ["--processStart", "Discord.exe"] }] },
  { id: 2, name: "Höchstleistung beim Spielen", enabled: true, critical: false, createdAt: new Date().toISOString(), updatedAt: new Date().toISOString(), lastRunAt: null, confirmedCritical: false,
    trigger: { type: "gameStart", gameId: null }, conditions: [], actions: [{ type: "powerPlan", guid: "8c5e7fda-e8bf-4a96-9a85-a6e23a8c635c", name: "Höchstleistung" }] },
];

let mockUnknown = [{ folder: "D:\\SteamLibrary\\steamapps\\common\\Cyberpunk 2077", name: "helper.dll", isDir: false, sizeBytes: 482_000, createdAt: new Date().toISOString() }];
let mockRemoteOn = false;
const mockPaused = () => {
  const now = new Date().toTimeString().slice(0, 5);
  const { remoteScheduleOn: on, remoteFrom: a, remoteTo: b } = settings as { remoteScheduleOn?: boolean; remoteFrom?: string; remoteTo?: string };
  return Boolean(on && a && b && a !== b && !(a < b ? now >= a && now < b : now >= a || now < b));
};
const mockPhones: RemoteDevice[] = [
  { id: "a1b2c3", name: "S24 Ultra", model: "Samsung SM-S928B", permissions: ["view", "launch", "clipboard", "mirror", "files"], createdAt: new Date().toISOString(), lastSeen: new Date().toISOString(), lastIp: "192.168.178.31", online: true, settings: { notify: true, audio: true, maxHeight: 0, maxFps: 0 }, info: { battery: 76, charging: false, android: "15", app: "1.1.0", photos: true, updatedAt: new Date().toISOString() }, guestUntil: null },
  { id: "d4e5f6", name: "Tablet im Wohnzimmer", model: "Lenovo Tab", permissions: ["view"], createdAt: new Date().toISOString(), lastSeen: new Date().toISOString(), lastIp: "100.101.7.8", online: true, settings: { notify: true, audio: true, maxHeight: 0, maxFps: 0 }, info: { battery: 12, charging: false, android: "13", app: "1.0.0", photos: null, updatedAt: new Date().toISOString() }, guestUntil: null },
];
const mockLog: RemoteLogEntry[] = (
  [
    ["a1b2c3", "launchGame", "Cyberpunk 2077", true, 2],
    ["d4e5f6", "power", "shutdown", false, 9],
    ["a1b2c3", "uploadFinish", "20261228_141503.jpg", true, 14],
    ["a1b2c3", "mirrorStart", null, true, 31],
    ["a1b2c3", "clipboardGet", null, true, 50],
    ["d4e5f6", "guestOver", null, true, 61],
    ["d4e5f6", "connect", "tailscale", true, 121],
    ["a1b2c3", "lockPc", null, true, 300],
    ["a1b2c3", "connect", "wlan", true, 400],
    ["a1b2c3", "downloadAdd", "github.com", true, 1500],
  ] as const
).map(([deviceId, action, detail, ok, min], i) => ({ id: 100 - i, at: new Date(Date.now() - min * 60_000).toISOString(), deviceId, deviceName: deviceId === "a1b2c3" ? "S24 Ultra" : "Tablet im Wohnzimmer", action, detail, ok }));
/** A small coloured picture drawn here – no real photo. */
const mockPhoto = (i: number): PhonePhoto => {
  const c = document.createElement("canvas");
  c.width = c.height = 120;
  const g = c.getContext("2d")!;
  const h = (i * 47) % 360;
  const l = g.createLinearGradient(0, 0, 0, 120);
  l.addColorStop(0, `hsl(${h} 55% 62%)`);
  l.addColorStop(1, `hsl(${(h + 40) % 360} 45% 28%)`);
  g.fillStyle = l;
  g.fillRect(0, 0, 120, 120);
  g.fillStyle = `hsl(${(h + 180) % 360} 60% 80% / 0.8)`;
  g.beginPath();
  g.arc(30 + ((i * 13) % 60), 36, 12, 0, 7);
  g.fill();
  return { id: String(1000 + i), name: `IMG_${1000 + i}.jpg`, size: 3_400_000 + i * 1000, taken: Date.now() - i * 3_600_000, width: 4000, height: 3000, thumb: c.toDataURL("image/jpeg").split(",")[1]! };
};
// eslint-disable-next-line @typescript-eslint/no-explicit-any
let mockDownloads: any[] = [
  { id: 3, url: "https://cdn.example.com/mods/HD-Texture-Pack.zip", fileName: "HD-Texture-Pack.zip", targetDir: "C:\\Users\\Preview\\Downloads\\GAMEVAULT", status: "downloading", totalBytes: 4.2e9, doneBytes: 1.6e9, error: null, createdAt: new Date().toISOString(), updatedAt: new Date().toISOString(), finishedAt: null, speed: 24e6, liveDone: 1.6e9 },
  { id: 2, url: "https://example.com/tools/ReShade_Setup.exe", fileName: "ReShade_Setup.exe", targetDir: "C:\\Users\\Preview\\Downloads\\GAMEVAULT", status: "paused", totalBytes: 9e6, doneBytes: 3e6, error: null, createdAt: new Date().toISOString(), updatedAt: new Date().toISOString(), finishedAt: null, speed: 0, liveDone: null },
  { id: 1, url: "https://example.com/maps/Bright-Falls.7z", fileName: "Bright-Falls.7z", targetDir: "C:\\Users\\Preview\\Downloads\\GAMEVAULT", status: "done", totalBytes: 380e6, doneBytes: 380e6, error: null, createdAt: new Date().toISOString(), updatedAt: new Date().toISOString(), finishedAt: new Date().toISOString(), speed: 0, liveDone: null },
];

export function mockListen(name: string, handler: (p: unknown) => void): () => void {
  if (!listeners.has(name)) listeners.set(name, new Set());
  listeners.get(name)!.add(handler);
  return () => listeners.get(name)?.delete(handler);
}
export const emit = (name: string, payload: unknown) => listeners.get(name)?.forEach((h) => h(payload));

const previewCandidates: Array<{ platformId: PlatformId; externalId: string; title: string; installDir: string | null; sizeBytes: number | null; installed: boolean; playtimeMinutes: number | null; uri: string }> = [
  { platformId: "steam", externalId: "1091500", title: "Cyberpunk 2077", installDir: "D:\\SteamLibrary\\steamapps\\common\\Cyberpunk 2077", sizeBytes: 70 * 1024 ** 3, installed: true, playtimeMinutes: 6120, uri: "steam://rungameid/1091500" },
  { platformId: "steam", externalId: "359550", title: "Tom Clancy's Rainbow Six Siege", installDir: "D:\\SteamLibrary\\steamapps\\common\\Tom Clancy's Rainbow Six Siege", sizeBytes: 61 * 1024 ** 3, installed: true, playtimeMinutes: 18000, uri: "steam://rungameid/359550" },
  { platformId: "steam", externalId: "1174180", title: "Red Dead Redemption 2", installDir: null, sizeBytes: null, installed: false, playtimeMinutes: 4200, uri: "steam://rungameid/1174180" },
  { platformId: "steam", externalId: "292030", title: "The Witcher 3: Wild Hunt", installDir: null, sizeBytes: null, installed: false, playtimeMinutes: 900, uri: "steam://rungameid/292030" },
  { platformId: "epic", externalId: "Fortnite", title: "Fortnite", installDir: "C:\\Program Files\\Epic Games\\Fortnite", sizeBytes: 32 * 1024 ** 3, installed: true, playtimeMinutes: null, uri: "com.epicgames.launcher://apps/Fortnite?action=launch&silent=true" },
  { platformId: "ubisoft", externalId: "13504", title: "Assassin's Creed Valhalla", installDir: "D:\\Ubisoft\\ACV", sizeBytes: null, installed: true, playtimeMinutes: null, uri: "uplay://launch/13504/0" },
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

/** Switches in the address of the preview, e.g. `?seed&update`. */
const previewFlag = (name: string) => typeof location !== "undefined" && new URLSearchParams(location.search).has(name);

type Args = Record<string, unknown>;
const handlers: Record<string, (a: Args) => unknown | Promise<unknown>> = {
  app_info: () => ({
    version: "1.1.0",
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
      bannerPath: null, trackedSeconds: 0, externalPlaytimeSeconds: null, externalLastPlayedAt: null, platformGameId: null,
      modsActive: 0, beatMinutes: null,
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
    if (previewFlag("play")) {
      setTimeout(() => emit("gv://tracking", { gameId: g.id, running: true, sessionId: 5, durationSecs: null }), 3500);
      setTimeout(() => emit("gv://tracking", { gameId: g.id, running: false, sessionId: 5, durationSecs: 8040 }), 9000);
    }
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
  beat_times_get: (a) => mockTimes.get(a.gameId as number) ?? { main: find(a.gameId as number).beatMinutes, extra: null, full: null },
  beat_times_set: (a) => {
    mockTimes.set(a.gameId as number, a.times);
    find(a.gameId as number).beatMinutes = (a.times as { main: number | null }).main;
  },
  beat_times_lookup: () => undefined,
  series_list: () => previewSeries(),
  series_set: () => undefined,
  series_reset: () => undefined,
  series_rename: () => undefined,
  session_summary: (a) => previewSummary(a.sessionId as number),
  discord_status: () => ({ state: settings.discordEnabled ? (settings.discordAppId ? "ready" : "noId") : "off", user: null, game: null }),
  discord_test: () => ({ state: settings.discordAppId ? "ready" : "noId", user: "Malik", game: null }),
  discord_portal: () => undefined,
  designs_list: () => ({ folder: "C:\\Users\\Player\\Documents\\GAMEVAULT\\Designs", designs: previewDesigns, previous: previewDesigns.length > 0 }),
  design_save: (a) => {
    const look = Object.fromEntries(["theme", "accentColor", "uiColors", "uiCorners", "uiTint", "uiGlass", "uiFont", "uiBackgroundDim", "appIcon"].map((k) => [k, settings[k]]));
    previewDesigns = [previewDesign(String(a.name), look), ...previewDesigns];
    return { design: previewDesigns[0], videoLeftOut: false };
  },
  design_read: () => previewDesign("Neon-Nacht", { accentColor: "#E86BD0", uiFont: "scifi", appIcon: "pink", uiTint: true }, "/preview/shot-5.jpg"),
  design_import: () => previewDesign("Neon-Nacht", {}),
  design_apply: (a) => {
    const d = previewDesigns.find((x) => x.file === a.file) ?? fail("not_found");
    Object.assign(settings, d.look, { uiBackground: d.thumb });
    return d;
  },
  design_undo: () => undefined,
  design_remove: (a) => {
    previewDesigns = previewDesigns.filter((x) => x.file !== a.file);
  },
  design_reveal: () => undefined,
  milestones_pending: () => [...previewMilestones],
  milestone_seen: (a) => {
    previewMilestones = previewMilestones.filter((m) => !(m.game.id === a.gameId && m.kind === a.kind));
  },
  year_review: (a) => previewYear(a.year as number),
  picture_save: () => "C:\\Users\\Preview\\Pictures\\GAMEVAULT\\Jahresrückblick 2026.png",
  picture_reveal: () => undefined,
  integrations_info: () => ({
    adapters: (["steam", "epic", "ubisoft", "ea", "gog", "xbox", "battlenet"] as PlatformId[]).map((p) => ({
      platformId: p,
      available: true,
      capabilities: { detection: true, installInfo: p === "steam" || p === "epic", launching: true, metadata: p === "steam", artwork: p === "steam", achievements: p === "steam", externalPlaytime: p === "steam", ownedGames: p === "steam" },
    })),
    states: (["steam", "epic", "ubisoft", "ea", "gog", "xbox", "battlenet"] as PlatformId[]).map((p) => ({
      platformId: p, lastScanAt: null, status: p === "steam" || p === "epic" || p === "ubisoft" ? "ok" : "not_found", details: null, gameCount: games.filter((g) => g.platformId === p).length,
    })),
    steamRoot: "C:\\Program Files (x86)\\Steam",
    steamUsers: [{ steamId64: "76561198000000001", accountId: 39734273, personaName: "Preview", mostRecent: true }],
    steamUser: { steamId64: "76561198000000001", accountId: 39734273, personaName: "Preview", mostRecent: true },
    steamApiKeySet: false,
  }),
  steam_set_api_key: (a) => (a.key && String(a.key).length !== 32 ? fail("validation", { reason: "invalid_api_key" }) : undefined),
  library_scan: async () => {
    const ids: PlatformId[] = ["steam", "epic", "ubisoft", "ea", "gog", "xbox", "battlenet"];
    for (let i = 0; i < ids.length; i++) {
      emit("gv://library-scan", { platformId: ids[i], index: i, count: ids.length });
      await new Promise((r) => setTimeout(r, 150));
    }
    return {
      platforms: ids.map((p) => ({
        platformId: p,
        status: p === "steam" || p === "epic" || p === "ubisoft" ? "found" : "notInstalled",
        found: previewCandidates.filter((c) => c.platformId === p).length,
        skipped: 0,
      })),
      games: previewCandidates.map((c) => {
        const existing = games.find((x) => x.platformId === c.platformId && x.launchUri === c.uri);
        const match = games.find((x) => x.platformId === "manual" && x.title.toLowerCase().includes(c.title.split(" ")[0]!.toLowerCase()));
        return {
          platformId: c.platformId, externalId: c.externalId, title: c.title, installDir: c.installDir, sizeBytes: c.sizeBytes,
          installed: c.installed, playtimeMinutes: c.playtimeMinutes,
          existing: existing ? { gameId: existing.id, title: existing.title } : null,
          possibleMatch: !existing && match ? { gameId: match.id, title: match.title } : null,
        };
      }),
      steam: {
        steamRoot: "C:\\Program Files (x86)\\Steam",
        libraries: [{ path: "C:\\Program Files (x86)\\Steam", accessible: true, gameCount: 0 }, { path: "D:\\SteamLibrary", accessible: true, gameCount: 2 }],
        user: { steamId64: "76561198000000001", accountId: 39734273, personaName: "Preview", mostRecent: true },
        ownedSource: "local", unreadableManifests: 0, appinfoUnsupported: false, webError: null,
      },
      cancelled: false,
    };
  },
  library_scan_cancel: () => undefined,
  library_import: (a) => {
    let imported = 0;
    let linked = 0;
    for (const item of a.items as Array<{ platformId: PlatformId; externalId: string; linkToGameId: number | null }>) {
      const c = previewCandidates.find((g) => g.platformId === item.platformId && g.externalId === item.externalId)!;
      if (item.linkToGameId != null) {
        const g = find(item.linkToGameId);
        g.platformId = c.platformId;
        g.launchUri = c.uri;
        linked++;
        continue;
      }
      games.push({
        id: nextId++, title: c.title, platformId: c.platformId, isInstalled: c.installed, isFavorite: false,
        playtimeSeconds: (c.playtimeMinutes ?? 0) * 60, lastPlayedAt: null, addedAt: now(), coverPath: null, bannerPath: null, genres: [],
        completionStatus: "none", description: null, developer: null, publisher: null, releaseDate: null, installPath: c.installDir,
        sizeBytes: c.sizeBytes, launch: null, launchUri: c.uri, tags: [], logoPath: null, trackingEnabled: true, processNames: [],
        rating: null, notes: null, backgroundPath: null, collectionIds: [], sessionCount: 0, updatedAt: now(),
        trackedSeconds: 0, externalPlaytimeSeconds: c.playtimeMinutes != null ? c.playtimeMinutes * 60 : null, externalLastPlayedAt: null, platformGameId: c.externalId,
        modsActive: c.externalId === "1091500" ? 7 : 0, beatMinutes: null,
      });
      imported++;
    }
    notifications.unshift({ id: nextId++, kind: "platform_import", params: { count: imported + linked }, isRead: false, createdAt: now() });
    return { imported, linked, updated: 0, markedUninstalled: 0 };
  },
  enrich_start: () => undefined,
  jobs_state: () => ({ enrich: false, achievements: false, media: false, backup: false }),
  stats_dashboard: () => previewDashboard(),
  stats_calendar: () => previewDays().map((d) => ({ key: d.key, seconds: d.seconds, sessions: d.sessions })),
  stats_sessions: () => ({ rows: [], total: 0 }),
  achievements_overview: () => ({ unlocked: 0, total: 0, gamesWithAchievements: 0, perfectGames: 0, recent: [], games: [], lastSyncAt: null }),
  achievements_for_game: () => [],
  steam_profile: () => null,
  shell_apply: () => ({ autostart: false, shortcutOk: true, shortcutError: null }),
  shell_test_notification: () => undefined,
  app_quit: () => undefined,
  achievements_coverage: () => ({ ownedWithStats: 3, inLibrary: 2, missing: [{ appId: "620", name: "Portal 2", playtimeMinutes: 840 }], failed: [], neverSynced: 0 }),
  achievements_import_missing: () => 1,
  guardian_list: () => guardianApps,
  guardian_suggestions: () => [{ gameId: 1, title: "Cyberpunk 2077", path: "D:\\SteamLibrary\\steamapps\\common\\Cyberpunk 2077" }],
  guardian_register: (a) => {
    const id = guardianApps.length + 1;
    guardianApps.push({ id, name: a.name as string, path: a.path as string, gameId: null, platformId: null, platformGameId: null, version: "2.21.0.0", createdAt: now(), lastScanAt: now(), state: "ok", files: 1234, bytes: 70e9, pending: 0, snapshots: 0 });
    setTimeout(() => emit("gv://guardian-done", { outcomes: [], cancelled: false }), 800);
    return id;
  },
  guardian_unregister: (a) => { guardianApps = guardianApps.filter((x) => x.id !== a.appId); return undefined; },
  guardian_scan: () => { setTimeout(() => emit("gv://guardian-done", { outcomes: [], cancelled: false }), 900); return undefined; },
  guardian_rebuild: () => undefined,
  guardian_cancel: () => undefined,
  guardian_running: () => false,
  guardian_pending: () => [
    { relPath: "bin\\x64\\Cyberpunk2077.exe", op: "changed", kind: "program", size: 104857600 },
    { relPath: "engine\\config\\platform\\pc\\user.ini", op: "changed", kind: "config", size: 2048 },
    { relPath: "archive\\pc\\mod\\example.archive", op: "added", kind: "data", size: 5242880 },
  ],
  guardian_accept: () => { guardianApps.forEach((a) => { a.pending = 0; a.state = "ok"; }); return 3; },
  guardian_events: () => [
    { id: 2, appId: 1, appName: "Cyberpunk 2077", at: now(), kind: "quick", verdict: "suspicious", added: 1, removed: 0, changed: 2, details: { reasons: ["program_files_changed"] } },
    { id: 1, appId: 1, appName: "Cyberpunk 2077", at: now(), kind: "baseline", verdict: "ok", added: 0, removed: 0, changed: 0, details: { files: 1234 } },
  ],
  guardian_snapshots: () => [{ id: 1, appId: 1, createdAt: now(), label: "Vor dem Mod-Update", files: 1234, bytes: 70e9, backedUp: 12 }],
  guardian_snapshot_create: () => ({ id: 2, appId: 1, createdAt: now(), label: null, files: 1234, bytes: 70e9, backedUp: 0 }),
  guardian_snapshot_delete: () => undefined,
  guardian_compare: () => ({ added: ["archive\\pc\\mod\\example.archive"], removed: [], changed: ["engine\\config\\platform\\pc\\user.ini"] }),
  guardian_backed_up: () => ["engine\\config\\platform\\pc\\user.ini"],
  guardian_restore: () => undefined,
  guardian_repair: () => "steam",
  automation_list: () => automationRules,
  automation_create: (a) => {
    const id = automationRules.length + 10;
    automationRules.push({ id, name: a.name, enabled: true, critical: false, createdAt: now(), updatedAt: now(), lastRunAt: null, ...(a.body as object) } as never);
    return id;
  },
  automation_update: () => undefined,
  automation_set_enabled: (a) => { automationRules.forEach((r) => { if (r.id === a.id) r.enabled = a.enabled as boolean; }); return undefined; },
  automation_delete: (a) => { automationRules = automationRules.filter((r) => r.id !== a.id); return undefined; },
  automation_duplicate: () => 99,
  automation_runs: () => [{ id: 1, ruleId: 1, ruleName: "Discord zum Spielen", at: now(), trigger: "gameStart:1", result: "ok", message: "start:Discord.exe" }],
  automation_test: () => ({ conditionsMet: true, failedCondition: null, executed: false, message: "" }),
  automation_power_plans: () => [
    { guid: "381b4222-f694-41f0-9685-ff5bb260df2e", name: "Ausbalanciert", active: true },
    { guid: "8c5e7fda-e8bf-4a96-9a85-a6e23a8c635c", name: "Höchstleistung", active: false },
  ],
  automation_processes: () => ["Discord.exe", "obs64.exe", "Spotify.exe", "steam.exe"],
  downloads_list: () => mockDownloads,
  downloads_add: (a) => {
    const url = String(a.url);
    mockDownloads.unshift({ id: mockDownloads.length + 10, url, fileName: url.split("/").pop() || "download", targetDir: "C:\\Users\\Preview\\Downloads\\GAMEVAULT", status: "queued", totalBytes: null, doneBytes: 0, error: null, createdAt: now(), updatedAt: now(), finishedAt: null, speed: 0, liveDone: null });
    setTimeout(() => emit("gv://downloads-changed", null), 50);
    return mockDownloads.length + 9;
  },
  downloads_pause: (a) => { mockDownloads.forEach((d) => { if (d.id === a.id) d.status = "paused"; }); setTimeout(() => emit("gv://downloads-changed", null), 20); return undefined; },
  downloads_resume: (a) => { mockDownloads.forEach((d) => { if (d.id === a.id) d.status = "queued"; }); setTimeout(() => emit("gv://downloads-changed", null), 20); return undefined; },
  downloads_cancel: (a) => { mockDownloads.forEach((d) => { if (d.id === a.id) d.status = "cancelled"; }); setTimeout(() => emit("gv://downloads-changed", null), 20); return undefined; },
  downloads_pause_all: () => 0,
  downloads_resume_all: () => 0,
  downloads_remove: (a) => { mockDownloads = mockDownloads.filter((d) => d.id !== a.id); return undefined; },
  downloads_clear: () => { const n = mockDownloads.length; mockDownloads = mockDownloads.filter((d) => !["done", "failed", "cancelled"].includes(d.status)); return n - mockDownloads.length; },
  downloads_reveal: () => undefined,
  downloads_folder: () => "C:\\Users\\Preview\\Downloads\\GAMEVAULT",
  remote_status: () => ({ running: mockRemoteOn, port: mockRemoteOn ? 47820 : null, fingerprint: mockRemoteOn ? "3f9a…" : null, addresses: ["192.168.178.24"], connected: mockRemoteOn ? ["a1b2c3"] : [], tailscale: null }),
  remote_set_enabled: (a) => { mockRemoteOn = Boolean(a.enabled); settings.remoteEnabled = mockRemoteOn; return { running: mockRemoteOn, port: 47820, fingerprint: null, addresses: ["192.168.178.24"], connected: [] }; },
  remote_pairing_start: () => ({ uri: "gamevault://pair?d=preview", svg: '<svg xmlns="http://www.w3.org/2000/svg" viewBox="0 0 10 10"><rect width="10" height="10" fill="#fff"/><rect x="1" y="1" width="3" height="3"/><rect x="6" y="1" width="3" height="3"/><rect x="1" y="6" width="3" height="3"/><rect x="5" y="5" width="1" height="1"/><rect x="7" y="7" width="2" height="1"/></svg>', code: "a1b2c3d4e5f6", expiresIn: 120, addresses: ["192.168.178.24"], port: 47820 }),
  remote_pairing_cancel: () => undefined,
  remote_pair_answer: () => true,
  remote_devices: () => (mockRemoteOn ? mockPhones : []),
  remote_refresh: () => ({ running: mockRemoteOn && !mockPaused(), port: 47820, fingerprint: "3f9a…", addresses: ["192.168.178.24"], connected: mockRemoteOn ? ["a1b2c3"] : [], tailscale: null, pausedUntil: mockPaused() ? settings.remoteFrom : null }),
  remote_links: () => {
    const s = Math.round(performance.now() / 1000);
    return mockRemoteOn && !mockPaused() ? [{ deviceId: "a1b2c3", route: "wlan", delayMs: 3.4 + (s % 3), sent: s * 21_000, received: s * 1_450_000, seconds: s }, { deviceId: "d4e5f6", route: "tailscale", delayMs: 186, sent: s * 900, received: s * 300, seconds: s }] : [];
  },
  remote_device_preset: (a) => {
    const d = mockPhones.find((x) => x.id === a.id)!;
    d.permissions = a.preset === "all" ? [...REMOTE_PERMISSIONS] : a.preset === "guest" ? ["view", "launch"] : ["view"];
    d.guestUntil = a.preset === "guest" ? Math.floor(Date.now() / 1000) + 3600 : null;
    return d.permissions;
  },
  remote_log_list: (a) => mockLog.filter((e) => !a.deviceId || e.deviceId === a.deviceId),
  remote_log_clear: () => void mockLog.splice(0),
  remote_photos: (a) => ({ photos: Array.from({ length: 24 }, (_, i) => mockPhoto((a.offset as number) + i)), more: (a.offset as number) < 48 }),
  remote_photo_get: () => new Promise((r) => setTimeout(r, 700)),
  mirror_mini: (a) => Boolean(a.open),
  mirror_mini_open: () => false,
  mirror_shot: () => "S24 Ultra 2026-12-28 16-03-22.png",
  mirror_record_start: () => undefined,
  mirror_record_chunk: () => undefined,
  mirror_record_stop: () => "S24 Ultra 2026-12-28 16-04-10.mp4",
  remote_device_permissions: () => undefined,
  remote_device_rename: () => undefined,
  remote_device_remove: () => undefined,
  remote_device_settings: () => undefined,
  remote_device_ring: () => undefined,
  remote_device_disconnect: () => undefined,
  remote_device_send_text: () => undefined,
  remote_programs: () => [{ id: 1, name: "Discord", path: "C:\\Users\\Preview\\AppData\\Local\\Discord\\Update.exe", args: ["--processStart", "Discord.exe"] }],
  remote_program_add: () => 2,
  remote_program_remove: () => undefined,
  remote_power_cancel: () => undefined,
  remote_send_test: () => undefined,
  mirror_status: () => (new URLSearchParams(location.search).has("mirror") ? MOCK_MIRROR : null),
  mirror_detach: () => undefined,
  mirror_keyframe: () => undefined,
  mirror_stop: () => undefined,
  // Browser preview: example values, clearly not from this PC.
  hw_info: () => ({
    hostName: "PREVIEW-PC", os: "Windows 11 Pro", uptimeSecs: 5 * 3600 + 1200,
    cpu: { brand: "AMD Ryzen 7 5800X 8-Core Processor", vendor: "AuthenticAMD", physicalCores: 8, threads: 16, arch: "x86_64" },
    gpus: [{ name: "NVIDIA GeForce RTX 4070", vendor: "NVIDIA", vramTotal: 12 * 1024 ** 3, source: "nvml" }],
    ramTotal: 32 * 1024 ** 3,
  }),
  hw_sample: () => {
    const wave = (base: number, amp: number) => Math.max(0, Math.min(100, base + Math.sin(Date.now() / 4000) * amp + Math.random() * 6));
    return {
      ts: Math.floor(Date.now() / 1000), cpuPct: wave(28, 12), perCore: Array.from({ length: 16 }, (_, i) => wave(15 + (i % 5) * 8, 10)),
      cpuMhz: 4400, cpuTempC: null, ramTotal: 32 * 1024 ** 3, ramUsed: 14.2 * 1024 ** 3, ramAvailable: 17.8 * 1024 ** 3,
      gpus: [{ name: "NVIDIA GeForce RTX 4070", usagePct: wave(55, 25), vramUsed: 6.1 * 1024 ** 3, vramTotal: 12 * 1024 ** 3, tempC: 61, clockMhz: 2610, fanPct: 42, powerW: 148.5 }],
    };
  },
  hw_history: () => [],
  hw_sessions: () => [],
  hw_history_clear: () => undefined,
  storage_drives: () => [
    { name: "System", mount: "C:\\", total: 1000e9, free: 182e9, used: 818e9, usedPct: 81.8, fileSystem: "NTFS", kind: "ssd", removable: false },
    { name: "Games", mount: "D:\\", total: 4000e9, free: 1650e9, used: 2350e9, usedPct: 58.75, fileSystem: "NTFS", kind: "hdd", removable: false },
  ],
  storage_scan_start: () => {
    setTimeout(() => emit("gv://storage-scan-done", {
      root: "C:\\Users\\Preview", totalBytes: 212e9, files: 184_220, dirs: 21_400, skipped: 12, cancelled: false, durationMs: 4200,
      children: [{ path: "C:\\Users\\Preview\\Videos", bytes: 96e9 }, { path: "C:\\Users\\Preview\\AppData", bytes: 61e9 }, { path: "C:\\Users\\Preview\\Downloads", bytes: 38e9 }, { path: "C:\\Users\\Preview\\Documents", bytes: 17e9 }],
      largestDirs: [{ path: "C:\\Users\\Preview\\Videos\\Captures", bytes: 88e9 }],
      largestFiles: [{ path: "C:\\Users\\Preview\\Videos\\Captures\\clip.mp4", bytes: 9.4e9 }],
      categories: [
        { category: "videos", bytes: 101e9, files: 312 }, { category: "other", bytes: 48e9, files: 120_000 }, { category: "downloads", bytes: 38e9, files: 410 },
        { category: "documents", bytes: 12e9, files: 5_400 }, { category: "images", bytes: 9e9, files: 41_000 }, { category: "temp", bytes: 4e9, files: 17_000 },
        { category: "programs", bytes: 0, files: 0 }, { category: "games", bytes: 0, files: 0 },
      ],
    }), 1200);
    return undefined;
  },
  storage_scan_cancel: () => undefined,
  storage_scan_running: () => false,
  storage_games: () => games.filter((g) => g.installPath).map((g) => ({
    gameId: g.id, title: g.title, platformId: g.platformId, installPath: g.installPath, installed: g.isInstalled,
    drive: g.installPath?.slice(0, 3) ?? null, bytes: g.sizeBytes, measuredAt: null,
  })),
  storage_measure_games: () => { setTimeout(() => emit("gv://game-sizes", { done: 0, total: 0, finished: true }), 600); return undefined; },
  storage_measure_cancel: () => undefined,
  storage_cleanup_preview: () => [{ id: "temp", root: "C:\\Users\\Preview\\AppData\\Local\\Temp", bytes: 1.3e9, items: [{ path: "C:\\Users\\Preview\\AppData\\Local\\Temp\\old-setup", bytes: 1.1e9, isDir: true }, { path: "C:\\Users\\Preview\\AppData\\Local\\Temp\\crash.dmp", bytes: 0.2e9, isDir: false }] }],
  storage_cleanup: () => ({ moved: 0, bytes: 0, skipped: 0 }),
  storage_alerts: () => [],
  open_in_explorer: () => undefined,
  epic_catalog_status: () => ({ caches: [], epicGames: 0, matched: 0, unmatched: [], similar: [], addons: 0 }),
  roblox_add: () => fail("validation", { reason: "network" }),
  folders_overview: () => games.filter((g) => g.modsActive > 0).map((g) => ({ gameId: g.id, title: g.title, saves: 0, mods: 2 })),
  folders_list: () => [],
  mods_signature: () => "preview",
  mods_answer: (a) => {
    mockUnknown = mockUnknown.filter((u) => u.name !== a.name);
  },
  mods_view: (a) => ({
    gameId: a.gameId, signature: "preview", added: [], newMods: 0, suggestions: [], unknown: mockUnknown,
    folders: [
      { id: 1, gameId: a.gameId, kind: "mods", path: "D:\\SteamLibrary\\steamapps\\common\\Cyberpunk 2077\\archive\\pc\\mod", exists: true, pattern: null, label: "Cyberpunk: Archive-Mods" },
      { id: 2, gameId: a.gameId, kind: "mods", path: "D:\\SteamLibrary\\steamapps\\common\\Cyberpunk 2077\\bin\\x64", exists: true, pattern: "version.dll", label: "Cyberpunk: Loader" },
    ],
    mods: [
      ["nicer_cars.archive", 1, true, 48e6, true, false], ["rain_overhaul.archive", 1, true, 220e6, true, false],
      ["better_minimap.archive", 1, true, 2e6, false, false], ["hd_textures.archive", 1, false, 4.1e9, false, false],
      ["version.dll", 2, true, 1.2e6, false, true],
    ].map(([name, folderId, enabled, sizeBytes, isNew, replacesOriginal]) => ({
      folderId, folder: "", name, enabled, isDir: false, sizeBytes, modifiedAt: now(), notes: null, version: null, loader: null, modId: null,
      dependencies: [], missingDependencies: [], isNew, replacesOriginal,
    })),
  }),
  folder_add: () => fail("validation", { reason: "folder_missing" }),
  folder_remove: () => undefined,
  folder_open: () => undefined,
  save_suggestions: () => [],
  save_backups_list: () => [],
  save_backup_create: () => fail("validation", { reason: "no_save_folders" }),
  save_backup_restore: () => 0,
  save_backup_delete: () => undefined,
  save_backups_open: () => undefined,
  mods_list: () => [],
  mods_analyze: (a: Args) => ((a.paths as string[]) ?? []).map((source) => ({ source, analysis: null, error: "demo" })),
  mods_import: () => ({ placed: [], skipped: 0 }),
  mods_inbox_add: () => 0,
  mods_inbox_list: () => [],
  mods_inbox_assign: () => ({ placed: [], skipped: 0 }),
  mods_inbox_remove: () => null,
  mods_conflicts: () => [],
  game_badges: () => ({ isSteam: false, appId: null, synced: false, syncedAt: null, badges: [] }),
  minecraft_overview: () => {
    const prof = (id: string, client: string, launcher: string, name: string, version: string, loader: string | null, mods: number, group: string | null = null, managedMods = 0) => ({
      id, client, launcher, name, gameDir: `C:\\Users\\Demo\\${client}\\${name}`, modsDir: mods ? `C:\\Users\\Demo\\${client}\\${name}\\mods` : null,
      version, loader, loaderVersion: null, lastPlayed: null, mods, modsEnabled: mods, launchDirect: false, launchable: true, sharedWith: [], group, managedMods, preselect: false,
    });
    return {
      clients: [
        { key: "norisk", name: "NoRisk Client", exe: "C:\\NoRisk\\launcher.exe", dataDir: null, profiles: 3 },
        { key: "curseforge", name: "CurseForge", exe: "C:\\CurseForge\\CurseForge.exe", dataDir: null, profiles: 2 },
        { key: "labymod", name: "LabyMod", exe: null, dataDir: null, profiles: 1 },
      ],
      profiles: [
        prof("nr1", "norisk", "NoRisk Client", "26,3", "26.3", "Fabric", 1, null, 33),
        prof("nr2", "norisk", "NoRisk Client", "Hide And Seek", "1.21.8", "Fabric", 0, "SERVER"),
        prof("nr3", "norisk", "NoRisk Client", "Craft Attack 13", "1.21.10", "Fabric", 0, "MODPACKS"),
        prof("cf1", "curseforge", "CurseForge", "Cursed Fate", "1.20.1", "Forge", 142),
        prof("cf2", "curseforge", "CurseForge", "jujutsucraft", "1.20.1", "Forge", 38),
        prof("lm1", "labymod", "LabyMod", "Shaders - Working", "1.21.8", "Fabric", 6, "MODPACKS"),
      ],
    };
  },
  remote_screen_status: () => null,
  appearance_set_image: (a) => {
    const images = { ...((settings.uiImages as Record<string, string>) ?? {}) };
    if (a.path) images[a.slot as string] = a.path as string;
    else delete images[a.slot as string];
    settings.uiImages = images;
    return (a.path as string | null) ?? null;
  },
  appearance_set_background: (a) => { settings.uiBackground = (a.path as string | null) ?? null; return settings.uiBackground; },
  remote_tailscale: () => true,
  remote_usb_status: () => ({ adb: "C:\\Users\\Demo\\AppData\\Local\\Android\\Sdk\\platform-tools\\adb.exe", devices: [{ serial: "R5CT1234ABC", model: "SM S918B", state: "device", reversed: true }], problem: null }),
  remote_screen_stop: () => null,
  remote_transfers: () => [],
  remote_transfer_cancel: () => null,
  remote_send_files: () => 0,
  remote_open_folder: () => null,
  remote_control: () => null,
  remote_control_input: () => null,
  minecraft_mods: () => [],
  minecraft_set_mods_enabled: () => 0,
  minecraft_install_mods: () => [],
  minecraft_remove_mod: () => "",
  minecraft_launch: () => "launcher",
  minecraft_open_folder: () => null,
  minecraft_dirs: () => [],
  minecraft_dir_add: () => null,
  minecraft_dir_remove: () => null,
  mods_detect: () => [],
  dlcs_for_game: () => [],
  dlc_open_store: () => undefined,
  saves_overview: () => [],
  mod_set_enabled: () => undefined,
  mods_install: () => 0,
  mod_remove: () => "",
  mod_notes: () => undefined,
  achievements_sync: () => fail("validation", { reason: "api_key_missing" }),
  achievements_sync_cancel: () => undefined,
  challenges_list: () => [],
  challenge_create: () => fail("validation", { reason: "not_configured" }),
  challenge_update: () => fail("not_found"),
  challenge_set_done: () => fail("not_found"),
  challenge_delete: () => undefined,
  media_query: () => ({ items: [], total: 0 }),
  media_games: () => [],
  media_update: () => fail("not_found"),
  media_remove: () => 0,
  media_import: () => 0,
  media_scan: () => ({ added: 0, updated: 0, removed: 0, missing: 0, unreadableDirs: [] }),
  media_thumbnail: () => null,
  media_open: () => undefined,
  media_reveal: () => undefined,
  media_suggested_dirs: () => [{ path: "C:\\Users\\Preview\\Videos\\Captures", kind: "xbox" }],
  backups_overview: () => ({ dir: "C:\\Users\\Preview\\Documents\\GAMEVAULT\\Backups", defaultDir: "", backups: [], lastRestore: null }),
  backup_create: () => fail("io"),
  backup_delete: () => undefined,
  backup_restore: () => undefined,
  backup_open_folder: () => undefined,
  tracking_running: () => [],
  sessions_list: () => [],
  session_delete: () => undefined,
  session_correct: () => undefined,
  update_status: () => ({ configured: previewFlag("update"), currentVersion: "0.9.8" }),
  update_check: () =>
    previewFlag("update")
      ? { currentVersion: "1.0.0", version: "1.1.0", notes: "## 1.1.0\n\n- **Tresor-Intro:** Die Tür öffnet sich beim Start.\n- **Jahresrückblick:** Dein Jahr als Geschichte.\n- **Mods sofort erkannt:** auch zwischen Spieldateien.\n- **Spieleregal:** Deine Spiele als 3D-Regal.\n", date: null }
      : fail("update", { reason: "not_configured" }),
  update_install: async () => {
    if (!previewFlag("update")) fail("update", { reason: "no_update" });
    for (let i = 0; i <= 60; i++) {
      emit("gv://update-progress", { downloaded: i * 460_000, total: 60 * 460_000 });
      await new Promise((r) => setTimeout(r, 90));
    }
    await new Promise((r) => setTimeout(r, 60_000));
  },
  notifications_list: () => [...notifications],
  notifications_mark_read: (a) => {
    notifications = notifications.map((n) => (a.id == null || n.id === a.id ? { ...n, isRead: true } : n));
  },
  notifications_clear: (a) => {
    notifications = a.id == null ? [] : notifications.filter((n) => n.id !== a.id);
  },
};

/** Fictional preview numbers so the statistics layout can be checked in a browser. */
function previewDays() {
  const out: Array<{ key: string; seconds: number; sessions: number }> = [];
  const d = new Date();
  for (let i = 0; i < 365; i++) {
    const day = new Date(d.getFullYear(), d.getMonth(), d.getDate() - i);
    const seed = (day.getDate() * 37 + day.getMonth() * 11) % 10;
    if (seed < 4) continue;
    const key = `${day.getFullYear()}-${String(day.getMonth() + 1).padStart(2, "0")}-${String(day.getDate()).padStart(2, "0")}`;
    out.push({ key, seconds: seed * 1500 + (i % 7) * 600, sessions: 1 + (seed % 3) });
  }
  return out.reverse();
}

function previewDashboard() {
  const days = previewDays().slice(-30);
  const total = days.reduce((a, b) => a + b.seconds, 0);
  const sessions = days.reduce((a, b) => a + b.sessions, 0);
  const months = new Map<string, { seconds: number; sessions: number }>();
  for (const d of days) {
    const k = d.key.slice(0, 7);
    const m = months.get(k) ?? { seconds: 0, sessions: 0 };
    months.set(k, { seconds: m.seconds + d.seconds, sessions: m.sessions + d.sessions });
  }
  return {
    from: null, to: null, playtimeSeconds: total, sessionCount: sessions, averageSessionSeconds: Math.round(total / Math.max(sessions, 1)),
    longestSessionSeconds: 4 * 3600, gamesPlayed: 4, activeDays: days.length,
    mostPlayed: { gameId: 1, title: "Preview Game", platformId: "steam", seconds: Math.round(total * 0.4), sessions: 12, coverPath: null, bannerPath: null },
    lastPlayed: { gameId: 1, title: "Preview Game", at: new Date().toISOString() },
    library: { totalGames: games.length, installedGames: games.filter((g) => g.isInstalled).length, totalSessions: sessions, trackedSeconds: total, effectiveSeconds: total * 3, externalSeconds: total * 2.5 },
    daily: days, weekly: [], monthly: [...months].map(([key, v]) => ({ key, ...v })),
    hours: [["18", 3], ["19", 5], ["20", 8], ["21", 9], ["22", 6], ["23", 2], ["14", 2]].map(([k, n]) => ({ key: k as string, seconds: (n as number) * 3000, sessions: n as number })),
    platforms: [{ key: "steam", seconds: Math.round(total * 0.7), games: 3 }, { key: "epic", seconds: Math.round(total * 0.3), games: 1 }],
    genres: [{ key: "RPG", seconds: Math.round(total * 0.5), games: 2 }, { key: "Shooter", seconds: Math.round(total * 0.3), games: 1 }],
    topGames: [
      { gameId: 1, title: "Preview Game", platformId: "steam", seconds: Math.round(total * 0.4), sessions: 12, coverPath: null, bannerPath: null },
      { gameId: 2, title: "Second Game", platformId: "epic", seconds: Math.round(total * 0.3), sessions: 8, coverPath: null, bannerPath: null },
    ],
  };
}

const mockTimes = new Map<number, unknown>();
/** Simple grouping for the preview; the real one is in services/series.rs. */
function previewSeries() {
  const groups = new Map<string, GameDetails[]>();
  for (const g of games) {
    const key = g.title.replace(/[:\-–].*$/, "").replace(/\s+(\d+|[IVX]+)\b.*$/, "").trim();
    groups.set(key, [...(groups.get(key) ?? []), g]);
  }
  return [...groups].filter(([, l]) => l.length > 1).sort((a, b) => b[1].length - a[1].length).map(([name, l]) => ({
    name, games: l.map((g) => ({ ...g, year: Number(g.releaseDate) || null })), completed: l.filter((g) => g.completionStatus === "completed").length, playtimeSeconds: l.reduce((s, g) => s + g.playtimeSeconds, 0),
  }));
}

/** `?many`: a big library (scrolling, shelf, series). */
const MANY = `Alan Wake Remastered|Alan Wake 2|Assassin's Creed II|Assassin's Creed: Brotherhood|Assassin's Creed Odyssey|Baldur's Gate 3|Batman: Arkham Asylum|Batman: Arkham City|Batman: Arkham Knight|Battlefield 1|Battlefield V|Battlefield 2042|BioShock Infinite|Borderlands 2|Borderlands 3|Call of Duty: Black Ops III|Call of Duty: Modern Warfare|Celeste|Control|Cuphead|Dark Souls III|DARK SOULS: REMASTERED|Dead Cells|Dead Space|Death Stranding|Detroit: Become Human|Devil May Cry 5|Dishonored|Dishonored 2|DOOM|DOOM Eternal|ELDEN RING|Fallout 4|Fallout: New Vegas|Far Cry 3|Far Cry 4|Far Cry 5|Far Cry 6|Forza Horizon 4|Forza Horizon 5|Ghost of Tsushima DIRECTOR'S CUT|God of War|God of War Ragnarök|Grand Theft Auto IV|Grand Theft Auto V Legacy|Hades|Hades II|Half-Life 2|Hitman 3|Hollow Knight|Hollow Knight: Silksong|Horizon Zero Dawn|Horizon Forbidden West|It Takes Two|Just Cause 3|Just Cause 4|Life is Strange|Life is Strange 2|Mafia: Definitive Edition|Mafia II|Mass Effect Legendary Edition|Metro 2033 Redux|Metro Exodus|Mirror's Edge|Monster Hunter: World|No Man's Sky|Ori and the Blind Forest|Ori and the Will of the Wisps|Outlast|Outlast 2|Persona 5 Royal|Portal|Portal 2|Red Dead Redemption|Resident Evil 2|Resident Evil 3|Resident Evil 4|Resident Evil Village|Rise of the Tomb Raider|Rocket League|Satisfactory|Sekiro: Shadows Die Twice|Shadow of the Tomb Raider|Sid Meier's Civilization VI|Stardew Valley|Subnautica|Terraria|The Elder Scrolls V: Skyrim Special Edition|The Forest|Sons Of The Forest|The Last of Us Part I|The Last of Us Part II Remastered|The Witcher 2: Assassins of Kings|Titanfall 2|Tomb Raider|Uncharted: Legacy of Thieves Collection|Undertale|Valheim|Warframe|Watch Dogs|Watch Dogs 2|Watch Dogs: Legion|Wolfenstein: The New Order|Wolfenstein II: The New Colossus`.split("|");
function seedMany() {
  MANY.forEach((title, i) => {
    const hours = (i * 37) % 90;
    games.push({
      ...structuredClone(games[0]!), id: nextId++, title, platformId: (["steam", "epic", "gog", "ubisoft"] as const)[i % 4]!, isInstalled: i % 3 !== 0, isFavorite: i % 11 === 0,
      playtimeSeconds: hours * 3600, lastPlayedAt: hours ? new Date(Date.now() - i * (previewFlag("dust") ? 26 : 1) * 86_400_000).toISOString() : null, launchUri: `steam://rungameid/${1000 + i}`, platformGameId: String(1000 + i),
      completionStatus: (["none", "completed", "playing", "backlog", "none", "unfinished"] as const)[i % 6]!, modsActive: i % 17 === 0 ? 3 : 0, beatMinutes: i % 5 === 0 ? 1200 : null,
      releaseDate: String(2009 + (i % 16)), genres: [["Action", "Abenteuer"], ["RPG"], ["Shooter"], ["Indie"]][i % 4]!,
    });
  });
}

function previewYear(year: number) {
  const hours = [0, 0, 6, 11, 9, 24, 31, 38, 17, 22, 41, 58];
  const top = ([["Cyberpunk 2077", "steam", 74], ["Red Dead Redemption 2", "steam", 52], ["Tom Clancy's Rainbow Six Siege", "steam", 39], ["Fortnite", "epic", 21], ["The Witcher 3: Wild Hunt", "steam", 12]] as const).map(([title, platformId, h], i) => ({
    gameId: i + 1, title, platformId, seconds: h * 3600 + 1200, sessions: h, coverPath: null, bannerPath: null,
  }));
  return {
    year, years: [2026], trackedSince: "2026-03-14", seconds: hours.reduce((s, h) => s + h * 3600, 0), sessions: 188, gamesPlayed: 23, activeDays: 141,
    longest: { gameId: 1, title: "Cyberpunk 2077", seconds: 7.4 * 3600, startedAt: "2026-11-21T14:00:00.000Z", coverPath: null },
    topGames: top, months: hours.map((h, i) => ({ key: String(i + 1).padStart(2, "0"), seconds: h * 3600, sessions: h })),
    busiestDay: { key: "2026-11-21", seconds: 9.2 * 3600, sessions: 3 }, streakDays: 12, favoriteHour: 21, favoriteWeekday: 6,
    topGenre: { key: "Action-RPG", seconds: 96 * 3600, games: 4 }, topPlatform: { key: "steam", seconds: 200 * 3600, games: 14 },
    achievements: 164, perfectGames: 2, rarest: { title: "Wer hat an der Uhr gedreht?", gameTitle: "Cyberpunk 2077", percent: 1.3, iconUrl: null }, completedGames: 4, screenshots: 312,
  };
}

const previewDesign = (name: string, look: Record<string, unknown>, thumb: string | null = null) => ({
  file: `${name}.gvdesign`, name, author: "Malik", createdAt: now(), sizeBytes: thumb ? 1_840_000 : 1200, look, pictures: thumb ? ["background"] : [], video: false, thumb,
});
/** `?designs`: a few saved looks. */
let previewDesigns: Array<ReturnType<typeof previewDesign>> = previewFlag("designs")
  ? [
      previewDesign("Sonnenuntergang", { theme: "dark", accentColor: "#FF7A59", uiFont: "rounded", uiCorners: "pill", appIcon: "orange", uiBackgroundDim: 45 }, "/preview/shot-1.jpg"),
      previewDesign("Kantig und hell", { theme: "light", accentColor: "#2EC4B6", uiFont: "grotesk", uiCorners: "sharp", appIcon: "cyan" }),
      previewDesign("Gold auf Schwarz", { theme: "amoled", accentColor: "#F5B547", uiFont: "serif", appIcon: "gold", uiTint: true }),
    ]
  : [];

/** `?party=hours100` (completed, perfect): a milestone to celebrate. */
let previewMilestones: Array<{ game: GameDetails; kind: string; reachedAt: string; achievements: number }> = [];

const PREVIEW_ACHIEVEMENTS: Array<[string, number]> = [["Der letzte Tanz", 1.8], ["Ohne Furcht", 7.4], ["Sammlerstück", 23.1], ["Unterwegs", 61.5], ["Erste Schritte", 88.2]];
function previewSummary(sessionId: number) {
  const g = games[0]!;
  return {
    sessionId, game: g, backgroundPath: g.backgroundPath, startedAt: new Date(Date.now() - 8040e3).toISOString(), endedAt: now(), seconds: 8040, sessionCount: 12, record: true,
    achievements: PREVIEW_ACHIEVEMENTS.map(([title, rarityPercent], i) => ({
      id: i + 1, gameId: g.id, apiName: `a${i}`, title, description: null, iconUrl: null, iconLockedUrl: null, hidden: false, unlocked: true, unlockedAt: now(), rarityPercent,
    })),
    achievementsUnlocked: 31, achievementsTotal: 57,
    media: Array.from({ length: 6 }, (_, i) => ({
      id: 900 + i, path: `/preview/shot-${i + 1}.jpg`, kind: "image", gameId: g.id, gameTitle: g.title, description: null, tags: [], isFavorite: false, sizeBytes: 2e6, takenAt: now(), missing: false, source: "scan",
    })),
    mediaTotal: 8,
  };
}

/** `?seed` in the address: a filled library right away (screenshots, layout work). */
if (previewFlag("seed")) {
  Object.assign(settings, { setupCompleted: true, language: "de", introAnimation: previewFlag("intro"), lastVersion: previewFlag("welcome") ? "1.0.0" : "1.1.0", lastPage: { page: "library" } });
  void handlers.library_import!({ items: previewCandidates.map((c) => ({ platformId: c.platformId, externalId: c.externalId, linkToGameId: null })) });
  if (previewFlag("many")) seedMany();
  // `&art`: pictures from /preview (put there by the one who looks at it, not shipped).
  if (previewFlag("art")) games.forEach((g, i) => { g.coverPath = `/preview/cover-${(i % 6) + 1}.jpg`; g.backgroundPath = `/preview/shot-${(i % 6) + 1}.jpg`; });
  if (previewFlag("secrets")) settings.secretsFound = ["cracker", "disco", "credits", "rain", "owl", "globe", "gravity", "cat", "crt", "gold"];
  const font = new URLSearchParams(location.search).get("font");
  if (font) settings.uiFont = font;
  if (previewFlag("video")) Object.assign(settings, { uiBackground: "/preview/clip.mp4", uiBackgroundDim: 45, uiBackgroundBlur: false });
  const season = new URLSearchParams(location.search).get("season");
  Object.assign(settings, { season: season ?? "off" });
  // `&pack=3`: so many new games lie in a pack.
  const pack = Number(new URLSearchParams(location.search).get("pack") ?? 0);
  settings.unpackSeen = Math.max(...games.map((g) => g.id)) - pack;
  const party = new URLSearchParams(location.search).get("party");
  if (party) previewMilestones = [{ game: { ...games[0]!, playtimeSeconds: 101 * 3600 }, kind: party, reachedAt: now(), achievements: 57 }];
}

export async function mockInvoke<T>(cmd: string, args: Args = {}): Promise<T> {
  await new Promise((r) => setTimeout(r, 40));
  const h = handlers[cmd];
  if (!h) fail("internal", { technical: `unknown command ${cmd}` });
  return structuredClone(await h!(args)) as T;
}

/** `?mirror` in the preview: a drawn "phone screen", encoded like the real app does it. */
export async function mockMirror(onFrame: (buf: ArrayBuffer) => void): Promise<MirrorSession | null> {
  if (!new URLSearchParams(location.search).has("mirror") || !("VideoEncoder" in window)) return null;
  const [w, h] = [480, 1040];
  const c = document.createElement("canvas");
  c.width = w;
  c.height = h;
  const g = c.getContext("2d")!;
  const send = (flags: number, ts: number, data: Uint8Array) => {
    const b = new Uint8Array(9 + data.length);
    b[0] = flags;
    new DataView(b.buffer).setBigUint64(1, BigInt(ts));
    b.set(data, 9);
    onFrame(b.buffer);
  };
  const enc = new VideoEncoder({
    output: (chunk) => {
      const d = new Uint8Array(chunk.byteLength);
      chunk.copyTo(d);
      if (chunk.type === "key") {
        // Everything before the picture itself (NAL type 5) is the configuration.
        let at = 0;
        while (at < d.length - 4 && !(d[at] === 0 && d[at + 1] === 0 && d[at + 2] === 1 && (d[at + 3]! & 31) === 5)) at++;
        const start = d[at - 1] === 0 ? at - 1 : at;
        send(1, chunk.timestamp, d.slice(0, start));
        send(2, chunk.timestamp, d.slice(start));
      } else send(0, chunk.timestamp, d);
    },
    error: () => undefined,
  });
  enc.configure({ codec: "avc1.42E01F", width: w, height: h, bitrate: 2_000_000, framerate: 30, latencyMode: "realtime", avc: { format: "annexb" } });
  let i = 0;
  const id = setInterval(() => {
    const sky = g.createLinearGradient(0, 0, 0, h);
    sky.addColorStop(0, "#1b2a4a");
    sky.addColorStop(1, "#4b2c5e");
    g.fillStyle = sky;
    g.fillRect(0, 0, w, h);
    for (let k = 0; k < 20; k++) {
      g.fillStyle = `hsl(${k * 36} 60% 60%)`;
      g.beginPath();
      g.roundRect(44 + (k % 4) * 106, 260 + Math.floor(k / 4) * 130, 72, 72, 18);
      g.fill();
    }
    g.fillStyle = "#fff";
    g.font = "64px sans-serif";
    g.textAlign = "center";
    g.fillText(new Date().toTimeString().slice(0, 8), w / 2, 160);
    const f = new VideoFrame(c, { timestamp: i * 33_000 });
    enc.encode(f, { keyFrame: i % 60 === 0 });
    f.close();
    i++;
  }, 33);
  void id;
  return MOCK_MIRROR;
}
const MOCK_MIRROR: MirrorSession = { deviceId: "a1b2c3", deviceName: "S24 Ultra", width: 480, height: 1040, fps: 30, bitrateKbps: 2000, seconds: 0, bytes: 0, frames: 0, audioCodec: null, sampleRate: 0, channels: 0 };
