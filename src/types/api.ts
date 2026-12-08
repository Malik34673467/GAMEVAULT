// Mirrors the Rust DTOs in `src-tauri/crates/gamevault-core/src/models.rs`.
// Keep both sides in sync.

export type PlatformId =
  | "steam"
  | "epic"
  | "ubisoft"
  | "ea"
  | "gog"
  | "xbox"
  | "battlenet"
  | "emulator"
  | "manual";

export interface Platform {
  id: PlatformId;
  name: string;
}

export interface NamedItem {
  id: number;
  name: string;
  gameCount: number;
}

export type CompletionStatus = "none" | "backlog" | "playing" | "completed" | "abandoned";

export interface GameSummary {
  id: number;
  title: string;
  platformId: PlatformId;
  isInstalled: boolean;
  isFavorite: boolean;
  playtimeSeconds: number;
  lastPlayedAt: string | null;
  addedAt: string;
  coverPath: string | null;
  genres: string[];
  completionStatus: CompletionStatus;
}

export interface LaunchSettings {
  executablePath: string;
  arguments: string | null;
  workingDir: string | null;
}

export interface GameDetails extends GameSummary {
  description: string | null;
  developer: string | null;
  publisher: string | null;
  releaseDate: string | null;
  installPath: string | null;
  sizeBytes: number | null;
  launch: LaunchSettings | null;
  /** Launcher link, e.g. steam://rungameid/359550 – preferred for starting. */
  launchUri: string | null;
  tags: string[];
  rating: number | null;
  notes: string | null;
  backgroundPath: string | null;
  logoPath: string | null;
  collectionIds: number[];
  trackingEnabled: boolean;
  processNames: string[];
  sessionCount: number;
  updatedAt: string;
}

export interface GameInput {
  title: string;
  description?: string | null;
  developer?: string | null;
  publisher?: string | null;
  releaseDate?: string | null;
  genres?: string[];
  launch?: LaunchSettings | null;
  launchUri?: string | null;
}

/** Missing field = unchanged, `null` = clear the value. */
export interface PersonalUpdate {
  rating?: number | null;
  notes?: string | null;
  completionStatus?: CompletionStatus;
  tags?: string[];
  trackingEnabled?: boolean;
  processNames?: string[];
}

export type SortField = "title" | "lastPlayed" | "playtime" | "added" | "platform" | "installed";
export type SortDir = "asc" | "desc";

export interface GameQuery {
  search?: string | null;
  installed?: boolean | null;
  favoritesOnly?: boolean;
  recentlyPlayed?: boolean;
  recentlyAdded?: boolean;
  platforms?: PlatformId[];
  genreIds?: number[];
  tagIds?: number[];
  collectionId?: number | null;
  minPlaytimeMinutes?: number | null;
  maxPlaytimeMinutes?: number | null;
  sort?: SortField;
  sortDir?: SortDir;
  limit?: number | null;
}

export interface MostPlayed {
  gameId: number;
  title: string;
  playtimeSeconds: number;
}

export interface LibraryOverview {
  totalGames: number;
  installedGames: number;
  favoriteGames: number;
  totalPlaytimeSeconds: number;
  gamesPlayedThisWeek: number;
  mostPlayed: MostPlayed | null;
}

export interface Collection {
  id: number;
  name: string;
  sortOrder: number;
  gameCount: number;
  coverGameId: number | null;
  coverPath: string | null;
}

export interface AppNotification {
  id: number;
  kind: string;
  params: Record<string, unknown>;
  isRead: boolean;
  createdAt: string;
}

export interface ExecutableCheck {
  path: string;
  suggestedTitle: string;
  workingDir: string | null;
  existingGameId: number | null;
  /** Set when the .exe belongs to a Steam game. */
  suggestedUri: string | null;
  launcherTitle: string | null;
}

export type ArtworkKind = "cover" | "background";

export interface LaunchResult {
  gameId: number;
  processId: number;
  /** The process ended within a few seconds – the game most likely did not start. */
  exitedEarly: boolean;
  /** Started through a launcher link; the launcher opens the game. */
  viaLauncher: boolean;
  /** The .exe ended early but belongs to a Steam game – it handed the start over to Steam. */
  handedOff: boolean;
  exitCode: number | null;
}

export interface ErrorPayload {
  code: string;
  reason: string | null;
  field: string | null;
  existingId: number | null;
  existingTitle: string | null;
  technical: string;
}

export interface AppInfo {
  version: string;
  os: string;
  dataDir: string;
  dbFile: string;
  logDir: string;
  schemaVersion: number | null;
  startupError: ErrorPayload | null;
}

// ----- Settings ---------------------------------------------------------------

export type PageName =
  | "home"
  | "library"
  | "statistics"
  | "achievements"
  | "gallery"
  | "mods"
  | "backups"
  | "settings"
  | "game";

export interface PageState {
  page: PageName;
  gameId?: number | null;
}

export type Language = "de" | "en";
export type Theme = "dark" | "light" | "system";
export type CardSize = "small" | "medium" | "large";
export type LibraryView = "grid" | "list";

export interface Settings {
  language?: Language;
  theme: Theme;
  accentColor: string;
  reducedMotion: boolean;
  sidebarCollapsed: boolean;
  demoMode: boolean;
  libraryView: LibraryView;
  cardSize: CardSize;
  librarySort: { field: SortField; dir: SortDir };
  showPlaytimeOnCards: boolean;
  showPlatformOnCards: boolean;
  lastPage: PageState;
  profileName: string;
  searchHistory: string[];
  featuredGameId: number | null;
  setupCompleted: boolean;
  trackingEnabled: boolean;
  processExclusions: string[];
  steamEnabled: boolean;
  steamExtraLibraries: string[];
  autoUpdateCheck: boolean;
}

export type SettingKey = keyof Settings;

// ----- Steam / integrations ---------------------------------------------------

export interface LibraryInfo {
  path: string;
  accessible: boolean;
  gameCount: number;
}

export interface GameRef {
  gameId: number;
  title: string;
}

export interface DiscoveredGame {
  appId: string;
  name: string;
  installDir: string;
  sizeBytes: number | null;
  library: string;
  existing: GameRef | null;
  possibleMatch: GameRef | null;
}

export interface ScanReport {
  steamRoot: string | null;
  libraries: LibraryInfo[];
  games: DiscoveredGame[];
  unreadableManifests: number;
  cancelled: boolean;
}

export interface ScanProgress {
  library: string;
  libraryIndex: number;
  libraryCount: number;
  found: number;
}

export interface ImportItem {
  appId: string;
  linkToGameId: number | null;
}

export interface ImportReport {
  imported: number;
  linked: number;
  updated: number;
  markedUninstalled: number;
}

export interface Capabilities {
  detection: boolean;
  installInfo: boolean;
  launching: boolean;
  metadata: boolean;
  artwork: boolean;
  achievements: boolean;
  externalPlaytime: boolean;
}

export interface IntegrationsInfo {
  adapters: Array<{ platformId: PlatformId; available: boolean; capabilities: Capabilities }>;
  steam: {
    platformId: string;
    lastScanAt: string | null;
    status: string | null;
    details: { steamRoot?: string | null; libraries?: number; games?: number } | null;
    gameCount: number;
  };
  steamRoot: string | null;
}

// ----- Playtime -----------------------------------------------------------------

export interface Session {
  id: number;
  gameId: number;
  startedAt: string;
  endedAt: string | null;
  durationSeconds: number | null;
  status: "running" | "completed" | "recovered" | "corrected";
}

export interface RunningGame {
  gameId: number;
  sessionId: number;
  startedAtUnix: number;
}

export interface TrackingEvent {
  gameId: number;
  running: boolean;
  sessionId: number;
  durationSecs: number | null;
}

// ----- Updates ------------------------------------------------------------------

export interface UpdateStatus {
  configured: boolean;
  currentVersion: string;
}

export interface UpdateInfo {
  currentVersion: string;
  version: string;
  notes: string | null;
  date: string | null;
}

export interface UpdateProgress {
  downloaded: number;
  total: number | null;
}
