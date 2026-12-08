// Typed wrappers around the Rust commands (src-tauri/src/commands.rs).
// Components never call `invoke` directly – they use these functions.

import { convertFileSrc, invoke as tauriInvoke, isTauri } from "@tauri-apps/api/core";
import type {
  AppInfo,
  AppNotification,
  ImportItem,
  ImportReport,
  IntegrationsInfo,
  RunningGame,
  ScanReport,
  Session,
  UpdateInfo,
  UpdateStatus,
  ArtworkKind,
  Collection,
  ErrorPayload,
  ExecutableCheck,
  GameDetails,
  GameInput,
  GameQuery,
  GameSummary,
  LaunchResult,
  LibraryOverview,
  NamedItem,
  PersonalUpdate,
  Platform,
  SettingKey,
  Settings,
} from "../types/api";

export class ApiError extends Error {
  readonly payload: ErrorPayload;
  constructor(payload: ErrorPayload) {
    super(payload.technical || payload.code);
    this.payload = payload;
  }
  get code() {
    return this.payload.code;
  }
}

function isPayload(e: unknown): e is ErrorPayload {
  return typeof e === "object" && e !== null && "code" in e && typeof (e as ErrorPayload).code === "string";
}

/** True when running inside the desktop app (not in a plain browser tab). */
export const hasBackend = isTauri();

type Invoker = <T>(cmd: string, args?: Record<string, unknown>) => Promise<T>;
let mockInvoke: Invoker | null = null;

async function call<T>(cmd: string, args?: Record<string, unknown>): Promise<T> {
  try {
    if (hasBackend) return await tauriInvoke<T>(cmd, args);
    if (!mockInvoke) {
      // Browser preview for UI development only – never part of the desktop app's data path.
      const mod = await import("./mockBackend");
      mockInvoke = mod.mockInvoke;
    }
    return await mockInvoke<T>(cmd, args);
  } catch (e) {
    if (isPayload(e)) throw new ApiError(e);
    throw new ApiError({
      code: "internal",
      reason: null,
      field: null,
      existingId: null,
      existingTitle: null,
      technical: e instanceof Error ? e.message : String(e),
    });
  }
}

export const api = {
  appInfo: () => call<AppInfo>("app_info"),
  openAppFolder: (which: "data" | "logs") => call<void>("app_open_folder", { which }),

  settingsGetAll: () => call<Partial<Settings>>("settings_get_all"),
  settingsSet: <K extends SettingKey>(key: K, value: Settings[K]) => call<void>("settings_set", { key, value }),
  settingsReset: (key: SettingKey) => call<void>("settings_reset", { key }),

  platforms: () => call<Platform[]>("library_platforms"),
  queryGames: (query: GameQuery) => call<GameSummary[]>("library_query", { query }),
  overview: () => call<LibraryOverview>("library_overview"),
  genres: () => call<NamedItem[]>("library_genres"),
  tags: () => call<NamedItem[]>("library_tags"),

  getGame: (id: number) => call<GameDetails>("game_get", { id }),
  checkExecutable: (path: string) => call<ExecutableCheck>("game_check_executable", { path }),
  addManualGame: (input: GameInput, allowPossibleDuplicate: boolean) =>
    call<GameDetails>("game_add_manual", { input, allowPossibleDuplicate }),
  updateGame: (id: number, input: GameInput) => call<GameDetails>("game_update", { id, input }),
  updatePersonal: (id: number, update: PersonalUpdate) =>
    call<GameDetails>("game_update_personal", { id, update }),
  setFavorite: (id: number, favorite: boolean) => call<void>("game_set_favorite", { id, favorite }),
  removeGame: (id: number) => call<void>("game_remove", { id }),
  launchGame: (id: number) => call<LaunchResult>("game_launch", { id }),
  openGameFolder: (id: number) => call<void>("game_open_folder", { id }),

  setCustomArtwork: (gameId: number, kind: ArtworkKind, sourcePath: string) =>
    call<string>("artwork_set_custom", { gameId, kind, sourcePath }),
  resetArtwork: (gameId: number, kind: ArtworkKind) => call<void>("artwork_reset", { gameId, kind }),

  collections: () => call<Collection[]>("collections_list"),
  createCollection: (name: string) => call<number>("collection_create", { name }),
  renameCollection: (id: number, name: string) => call<void>("collection_rename", { id, name }),
  deleteCollection: (id: number) => call<void>("collection_delete", { id }),
  reorderCollections: (ids: number[]) => call<void>("collections_reorder", { ids }),
  addToCollection: (id: number, gameIds: number[]) => call<void>("collection_add_games", { id, gameIds }),
  removeFromCollection: (id: number, gameId: number) => call<void>("collection_remove_game", { id, gameId }),
  setCollectionCover: (id: number, gameId: number | null) => call<void>("collection_set_cover", { id, gameId }),

  integrationsInfo: () => call<IntegrationsInfo>("integrations_info"),
  steamScan: () => call<ScanReport>("steam_scan"),
  steamScanCancel: () => call<void>("steam_scan_cancel"),
  steamImport: (items: ImportItem[]) => call<ImportReport>("steam_import", { items }),

  trackingRunning: () => call<RunningGame[]>("tracking_running"),
  sessions: (gameId: number) => call<Session[]>("sessions_list", { gameId }),
  deleteSession: (id: number) => call<void>("session_delete", { id }),
  correctSession: (id: number, minutes: number) => call<void>("session_correct", { id, minutes }),

  updateStatus: () => call<UpdateStatus>("update_status"),
  updateCheck: () => call<UpdateInfo | null>("update_check"),
  updateInstall: () => call<void>("update_install"),

  notifications: () => call<AppNotification[]>("notifications_list"),
  markNotificationsRead: (id: number | null) => call<void>("notifications_mark_read", { id }),
  clearNotifications: (id: number | null) => call<void>("notifications_clear", { id }),
};

/** Native file picker. Returns `null` when cancelled. */
export async function pickFile(filterName: string, extensions: string[]): Promise<string | null> {
  if (!hasBackend) return window.prompt(`${filterName} (${extensions.join(", ")})`) || null;
  const { open } = await import("@tauri-apps/plugin-dialog");
  const res = await open({ multiple: false, directory: false, filters: [{ name: filterName, extensions }] });
  return typeof res === "string" ? res : null;
}

export async function pickFolder(): Promise<string | null> {
  if (!hasBackend) return window.prompt("Folder") || null;
  const { open } = await import("@tauri-apps/plugin-dialog");
  const res = await open({ multiple: false, directory: true });
  return typeof res === "string" ? res : null;
}

/** Turns a local artwork path into a URL the webview may load (asset protocol). */
export function fileUrl(path: string | null | undefined): string | null {
  if (!path) return null;
  if (!hasBackend) return path.startsWith("demo:") ? null : path;
  return convertFileSrc(path);
}

/** Subscribes to a backend event. Returns an unsubscribe function. No-op in the browser preview. */
export async function onEvent<T>(name: string, handler: (payload: T) => void): Promise<() => void> {
  if (!hasBackend) {
    const { mockListen } = await import("./mockBackend");
    return mockListen(name, handler as (p: unknown) => void);
  }
  const { listen } = await import("@tauri-apps/api/event");
  return listen<T>(name, (e) => handler(e.payload));
}
