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
  | "roblox"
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

export type CompletionStatus = "none" | "backlog" | "playing" | "unfinished" | "completed" | "endless" | "abandoned";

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
  /** Wide store image – shown when there is no cover. */
  bannerPath: string | null;
  /** The Roblox app entry; Roblox experiences are grouped under it. */
  isRobloxApp?: boolean;
  /** Mods that are switched on (0 = not modded). */
  modsActive: number;
  /** How long the main story takes, if entered. */
  beatMinutes: number | null;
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
  /** Playtime recorded by GAMEVAULT. */
  trackedSeconds: number;
  /** Playtime the launcher reports (Steam), if known. */
  externalPlaytimeSeconds: number | null;
  externalLastPlayedAt: string | null;
  /** ID on the platform (Steam App ID …) for imported games. */
  platformGameId: string | null;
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
  /** Roblox experiences only appear under the Roblox app. */
  groupRoblox?: boolean;
  statuses?: CompletionStatus[];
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
  | "minecraft"
  | "backups"
  | "hardware"
  | "storage"
  | "guardian"
  | "automation"
  | "downloads"
  | "remote"
  | "mirror"
  | "settings"
  | "game";

export interface PageState {
  page: PageName;
  gameId?: number | null;
}

export type Language = "de" | "en";
export type Theme = "dark" | "light" | "system" | "amoled";
export type CardSize = "small" | "medium" | "large";
export type LibraryView = "grid" | "list" | "shelf" | "room";
export type UiFont = "inter" | "system" | "rounded" | "grotesk" | "gaming" | "scifi" | "mono" | "serif";
export type AppIcon = "violet" | "blue" | "cyan" | "green" | "gold" | "orange" | "red" | "pink" | "dark" | "light";
export type Season = "auto" | "off" | "winter" | "newyear" | "halloween";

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
  showStatusOnCards: boolean;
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
  onlineMetadata: boolean;
  disabledPlatforms: PlatformId[];
  steamUserId: string | null;
  achievementsAutoSync: boolean;
  mediaDirs: string[];
  mediaAutoScan: boolean;
  mediaSteamScreenshots: boolean;
  backupAuto: boolean;
  backupKeep: number;
  backupDir: string | null;
  statsRange: StatsPreset;
  galleryView: "grid" | "list";
  closeToTray: boolean;
  trayHintShown: boolean;
  startWithWindows: boolean;
  startMinimized: boolean;
  autoInstallUpdates: boolean;
  notifyAchievements: boolean;
  notifySessionEnd: boolean;
  notifyUpdates: boolean;
  notifyBackups: boolean;
  globalShortcut: string | null;
  homeWidgets: HomeWidget[];
  uiDensity: "comfortable" | "compact";
  saveBackupAuto: boolean;
  saveBackupKeep: number;
  hwWidgets: HwWidget[];
  hwIntervalSec: number;
  hwHistory: boolean;
  hwHistoryIntervalSec: number;
  hwRetentionDays: number;
  storageAlerts: boolean;
  storageMinFreeGb: number;
  storageMinFreePct: number;
  notifyGuardian: boolean;
  automationEnabled: boolean;
  guardianAutoScan: "off" | "daily" | "weekly";
  minimizeOnLaunch: boolean;
  quietWhileGaming: boolean;
  playReminderMinutes: number;
  uiScale: number;
  startPage: "home" | "last" | "library";
  downloadDir: string | null;
  downloadParallel: number;
  downloadLimitKbps: number;
  notifyDownloads: boolean;
  remoteEnabled: boolean;
  remoteUsb: boolean;
  uiCorners: "sharp" | "round" | "pill";
  uiTint: boolean;
  uiGlass: boolean;
  uiBackground: string | null;
  uiBackgroundDim: number;
  uiBackgroundBlur: boolean;
  uiColors: Partial<Record<import("../lib/look").UiColorKey, string>>;
  uiImages: Partial<Record<import("../lib/look").UiImageSlot, string>>;
  uiImageDim: number;
  uiFont: UiFont;
  appIcon: AppIcon;
  season: Season;
  /** Sky behind the app that follows the time of day. */
  daySky: boolean;
  /** Games that were not played for long gather dust. */
  dustyCovers: boolean;
  /** New games are opened like a card pack. */
  unpackGames: boolean;
  /** Highest game id that was unpacked already; null = never looked. */
  unpackSeen: number | null;
  /** 3D vault as a view of the library. */
  vaultRoom: boolean;
  /** Text copied on the PC also goes to the phone. */
  remoteClipSync: boolean;
  /** Remote only runs between these two times ("08:00"). */
  remoteScheduleOn: boolean;
  remoteFrom: string;
  remoteTo: string;
  /** Vault door at the start. */
  introAnimation: boolean;
  /** Big cover while a game starts. */
  launchAnimation: boolean;
  /** Card after playing (play time, achievements, screenshots). */
  sessionCredits: boolean;
  milestones: boolean;
  loadingTips: boolean;
  ownTips: string[];
  /** Third library view: a 3D shelf. */
  shelfEnabled: boolean;
  secretsFound: string[];
  /** Intro tour: only "pending" on a brand-new installation. */
  tourState: "none" | "pending" | "done";
  /** Version that ran last (for "Willkommen in Version …"). */
  lastVersion: string | null;
  notifyMods: boolean;
  discordEnabled: boolean;
  discordAppId: string | null;
  remotePort: number;
  tempAlert: boolean;
  tempLimitC: number;
  notifyCrash: boolean;
  mirrorAutoOpen: boolean;
}

export type HwWidget = "cpu" | "gpu" | "ram" | "temps" | "cores" | "fps" | "system";
export const HW_WIDGETS: HwWidget[] = ["cpu", "gpu", "ram", "temps", "cores", "fps", "system"];

export type HomeWidget = "featured" | "overview" | "continue" | "roblox" | "recentlyAdded" | "favorites" | "activity" | "weekStats";
export const HOME_WIDGETS: HomeWidget[] = ["featured", "overview", "continue", "roblox", "recentlyAdded", "favorites", "activity", "weekStats"];

export type StatsPreset = "today" | "7d" | "30d" | "90d" | "12m" | "all";

export type SettingKey = keyof Settings;

// ----- Platforms / import -------------------------------------------------------

export interface LibraryInfo {
  path: string;
  accessible: boolean;
  gameCount: number;
}

export interface GameRef {
  gameId: number;
  title: string;
}

export type DetectStatus = "found" | "notInstalled" | "unsupported" | "error" | "disabled";

export interface PlatformState {
  platformId: PlatformId;
  status: DetectStatus;
  found: number;
  skipped: number;
}

export interface Candidate {
  platformId: PlatformId;
  externalId: string;
  title: string;
  installDir: string | null;
  sizeBytes: number | null;
  installed: boolean;
  playtimeMinutes: number | null;
  existing: GameRef | null;
  possibleMatch: GameRef | null;
}

export interface SteamUser {
  steamId64: string;
  accountId: number;
  personaName: string;
  mostRecent: boolean;
}

export type OwnedSource = "none" | "local" | "webApi";

export interface SteamInfo {
  steamRoot: string | null;
  libraries: LibraryInfo[];
  user: SteamUser | null;
  ownedSource: OwnedSource;
  unreadableManifests: number;
  appinfoUnsupported: boolean;
  webError: string | null;
}

export interface LibraryScanReport {
  platforms: PlatformState[];
  games: Candidate[];
  steam: SteamInfo | null;
  cancelled: boolean;
}

export interface ScanEvent {
  platformId: PlatformId;
  index: number;
  count: number;
}

export interface ImportItem {
  platformId: PlatformId;
  externalId: string;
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
  ownedGames: boolean;
}

export interface IntegrationState {
  platformId: PlatformId;
  lastScanAt: string | null;
  status: string | null;
  details: Record<string, unknown> | null;
  gameCount: number;
}

export interface IntegrationsInfo {
  adapters: Array<{ platformId: PlatformId; available: boolean; capabilities: Capabilities }>;
  states: IntegrationState[];
  steamRoot: string | null;
  steamUsers: SteamUser[];
  steamUser: SteamUser | null;
  steamApiKeySet: boolean;
}

export interface JobProgress {
  job: "enrich" | "achievements";
  done: number;
  total: number;
  running: boolean;
}

export interface JobsState {
  enrich: boolean;
  achievements: boolean;
  media: boolean;
  backup: boolean;
}

// ----- Statistics -----------------------------------------------------------------

export interface StatsRange {
  /** Local day `YYYY-MM-DD` (inclusive); null = from the first session. */
  from: string | null;
  /** Local day (inclusive); null = today. */
  to: string | null;
}

export interface Bucket {
  key: string;
  seconds: number;
  sessions: number;
}

export interface Share {
  key: string;
  seconds: number;
  games: number;
}

export interface TopGame {
  gameId: number;
  title: string;
  platformId: PlatformId;
  seconds: number;
  sessions: number;
  coverPath: string | null;
  bannerPath: string | null;
}

export interface Dashboard {
  from: string | null;
  to: string | null;
  playtimeSeconds: number;
  sessionCount: number;
  averageSessionSeconds: number;
  longestSessionSeconds: number;
  gamesPlayed: number;
  activeDays: number;
  mostPlayed: TopGame | null;
  lastPlayed: { gameId: number; title: string; at: string } | null;
  library: {
    totalGames: number;
    installedGames: number;
    totalSessions: number;
    trackedSeconds: number;
    effectiveSeconds: number;
    externalSeconds: number;
  };
  daily: Bucket[];
  weekly: Bucket[];
  monthly: Bucket[];
  hours: Bucket[];
  platforms: Share[];
  genres: Share[];
  topGames: TopGame[];
}

export interface SessionRow {
  id: number;
  gameId: number;
  title: string;
  platformId: PlatformId;
  startedAt: string;
  endedAt: string | null;
  durationSeconds: number | null;
  status: Session["status"];
}

export interface SessionPage {
  rows: SessionRow[];
  total: number;
}

// ----- Achievements & challenges --------------------------------------------------

export interface Achievement {
  id: number;
  gameId: number;
  apiName: string;
  title: string;
  description: string | null;
  iconUrl: string | null;
  iconLockedUrl: string | null;
  hidden: boolean;
  unlocked: boolean;
  unlockedAt: string | null;
  rarityPercent: number | null;
}

export interface RecentAchievement extends Achievement {
  gameTitle: string;
}

export interface GameProgress {
  gameId: number;
  title: string;
  platformId: PlatformId;
  unlocked: number;
  total: number;
  lastUnlockedAt: string | null;
  coverPath: string | null;
  bannerPath: string | null;
}

export interface AchievementOverview {
  unlocked: number;
  total: number;
  gamesWithAchievements: number;
  perfectGames: number;
  recent: RecentAchievement[];
  games: GameProgress[];
  lastSyncAt: string | null;
}

export interface SteamBadge {
  badgeId: number;
  appId: string | null;
  gameId: number | null;
  gameTitle: string | null;
  level: number;
  xp: number;
  completedAt: string | null;
  foil: boolean;
}

export interface SteamProfile {
  level: number;
  xp: number;
  xpToNext: number;
  xpCurrentLevel: number;
  badges: SteamBadge[];
  updatedAt: string;
}

export interface SyncReport {
  games: number;
  newlyUnlocked: number;
  failed: number;
  stopped: string | null;
}

export type ChallengeKind = "complete" | "playtime" | "custom";

export interface Challenge {
  id: number;
  gameId: number | null;
  gameTitle: string | null;
  title: string;
  kind: ChallengeKind;
  targetMinutes: number | null;
  notes: string | null;
  completedAt: string | null;
  createdAt: string;
  progressMinutes: number | null;
  progress: number;
}

export interface ChallengeInput {
  gameId: number | null;
  title: string;
  kind: ChallengeKind;
  targetMinutes: number | null;
  notes: string | null;
}

// ----- Gallery ----------------------------------------------------------------------

export interface MediaItem {
  id: number;
  path: string;
  kind: "image" | "video";
  gameId: number | null;
  gameTitle: string | null;
  description: string | null;
  tags: string[];
  isFavorite: boolean;
  sizeBytes: number | null;
  takenAt: string;
  missing: boolean;
  source: "scan" | "import";
}

export interface MediaQuery {
  search?: string | null;
  /** 0 = without game */
  gameId?: number | null;
  kind?: "image" | "video" | null;
  favoritesOnly?: boolean;
  from?: string | null;
  to?: string | null;
  oldestFirst?: boolean;
  limit?: number;
  offset?: number;
}

export interface MediaPage {
  items: MediaItem[];
  total: number;
}

export interface MediaUpdate {
  description?: string | null;
  tags?: string[];
  isFavorite?: boolean;
  gameId?: number | null;
}

export interface MediaScanReport {
  added: number;
  updated: number;
  removed: number;
  missing: number;
  unreadableDirs: string[];
}

export interface SuggestedFolder {
  path: string;
  kind: "xbox" | "nvidia" | "pictures" | "videos";
}

// ----- Backups ----------------------------------------------------------------------

export interface BackupInfo {
  fileName: string;
  path: string;
  kind: "auto" | "manual" | "preRestore";
  createdAt: string;
  sizeBytes: number;
  gameCount: number | null;
  sessionCount: number | null;
  schemaVersion: number | null;
  tooNew: boolean;
}

export interface RestoreOutcome {
  ok: boolean;
  source: string;
  error: string | null;
  safetyBackup: string | null;
}

export interface BackupOverview {
  dir: string;
  defaultDir: string;
  backups: BackupInfo[];
  lastRestore: RestoreOutcome | null;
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

// ----- Desktop shell (tray, autostart, shortcut) -------------------------------------

export interface ShellState {
  autostart: boolean;
  shortcutOk: boolean;
  shortcutError: string | null;
}

// ----- Saves & mods (Phase 7) --------------------------------------------------------

export type FolderKind = "saves" | "mods";

export interface GameFolder {
  id: number;
  gameId: number;
  kind: FolderKind;
  path: string;
  exists: boolean;
  pattern: string | null;
  label: string | null;
}

export interface ModSuggestion {
  path: string;
  pattern: string | null;
  label: string;
  mods: number;
  examples: string[];
  alreadyAdded: boolean;
}

export interface GameModSuggestions {
  gameId: number;
  title: string;
  installDir: string;
  /** Folders taken over just now. */
  added: number;
  suggestions: ModSuggestion[];
}

/** A file next to the game's own files that may be a mod. */
export interface UnknownModFile {
  folder: string;
  name: string;
  isDir: boolean;
  sizeBytes: number;
  createdAt: string | null;
}

/** Everything the Mods page shows for one game (looked up on disk right before). */
export interface ModView {
  gameId: number;
  folders: GameFolder[];
  mods: ModEntry[];
  unknown: UnknownModFile[];
  suggestions: ModSuggestion[];
  added: string[];
  newMods: number;
  /** Changes whenever something in the mod folders changes. */
  signature: string;
}

export interface GameWithFolders {
  gameId: number;
  title: string;
  saves: number;
  mods: number;
}

export interface SaveBackup {
  fileName: string;
  path: string;
  sizeBytes: number;
  createdAt: string;
  kind: "manual" | "auto" | "pre-restore";
  files: number;
}

export interface ModEntry {
  folderId: number;
  folder: string;
  name: string;
  enabled: boolean;
  isDir: boolean;
  sizeBytes: number;
  modifiedAt: string | null;
  notes: string | null;
  version: string | null;
  loader: string | null;
  modId: string | null;
  dependencies: string[];
  missingDependencies: string[];
  /** First seen in the last days. */
  isNew: boolean;
  /** Overwrote a file of the game – cannot be switched off. */
  replacesOriginal: boolean;
}

/** Metadata a Minecraft mod file carries (fabric.mod.json, mods.toml, …). */
export interface JarMeta {
  loader: string;
  id: string | null;
  name: string | null;
  version: string | null;
  minecraft: string | null;
  depends: string[];
}

export interface ModMeta {
  loader: string | null;
  modId: string | null;
  displayName: string | null;
  version: string | null;
  dependencies: string[];
}

export interface GameCandidate {
  gameId: number;
  title: string;
  confidence: number;
  reason: string;
  folderId: number | null;
  folderLabel: string | null;
}

export type ModDecision = "auto" | "confirm" | "unknown" | "minecraft";

export interface ModAnalysis {
  source: string;
  name: string;
  kind: "archive" | "folder" | "file";
  files: number;
  sizeBytes: number;
  meta: ModMeta;
  minecraft: JarMeta | null;
  detectedGame: string | null;
  candidates: GameCandidate[];
  decision: ModDecision;
  warnings: ("contains_programs" | "fomod" | "game_not_in_library")[];
}

export interface AnalyzedMod {
  source: string;
  analysis: ModAnalysis | null;
  error: string | null;
}

export interface InstallReport {
  placed: { folderId: number; name: string }[];
  skipped: number;
}

export interface ModInboxItem {
  id: number;
  name: string;
  path: string;
  sizeBytes: number;
  addedAt: string;
  analysis: ModAnalysis | null;
}

export interface ModConflict {
  kind: "file" | "duplicate";
  path: string;
  mods: string[];
}

export interface MinecraftClient {
  key: string;
  name: string;
  exe: string | null;
  dataDir: string | null;
  profiles: number;
}

export interface MinecraftProfile {
  id: string;
  client: string;
  launcher: string;
  name: string;
  gameDir: string;
  modsDir: string | null;
  version: string | null;
  loader: string | null;
  loaderVersion: string | null;
  lastPlayed: string | null;
  mods: number;
  modsEnabled: number;
  launchDirect: boolean;
  launchable: boolean;
  sharedWith: string[];
  group: string | null;
  managedMods: number;
  preselect: boolean;
}

export interface MinecraftOverview {
  clients: MinecraftClient[];
  profiles: MinecraftProfile[];
}

export interface MinecraftMod {
  file: string;
  enabled: boolean;
  sizeBytes: number;
  meta: JarMeta | null;
  issues: ("wrong_loader" | "duplicate")[];
  managed?: boolean;
}

export interface GameBadges {
  isSteam: boolean;
  appId: string | null;
  synced: boolean;
  syncedAt: string | null;
  badges: SteamBadge[];
}

export interface Dlc {
  externalId: string;
  title: string;
  /** null = unknown (Steam does not tell without login) */
  owned: boolean | null;
  installed: boolean;
  storeUrl: string | null;
}

export interface SaveGameOverview {
  gameId: number;
  title: string;
  coverPath: string | null;
  folders: number;
  missingFolders: number;
  backups: number;
  lastBackupAt: string | null;
  totalBytes: number;
}

// ----- Hardware & storage (Phase 10) -------------------------------------------
// `null` always means "not available on this PC" – values are never estimated.

export interface CpuInfo {
  brand: string;
  vendor: string;
  physicalCores: number | null;
  threads: number;
  arch: string;
}

export interface GpuInfo {
  name: string;
  vendor: string;
  vramTotal: number | null;
  source: "nvml" | "driver";
}

export interface SystemInfo {
  hostName: string | null;
  os: string | null;
  uptimeSecs: number | null;
  cpu: CpuInfo;
  gpus: GpuInfo[];
  ramTotal: number;
}

export interface GpuLive {
  name: string;
  usagePct: number | null;
  vramUsed: number | null;
  vramTotal: number | null;
  tempC: number | null;
  clockMhz: number | null;
  fanPct: number | null;
  powerW: number | null;
}

export interface HwSnapshot {
  ts: number;
  cpuPct: number;
  perCore: number[];
  cpuMhz: number | null;
  cpuTempC: number | null;
  ramTotal: number;
  ramUsed: number;
  ramAvailable: number;
  gpus: GpuLive[];
}

export interface HwHistoryPoint {
  ts: number;
  cpuPct: number | null;
  ramPct: number | null;
  gpuPct: number | null;
  vramPct: number | null;
  cpuTemp: number | null;
  gpuTemp: number | null;
}

export interface SessionHardware {
  samples: number;
  cpuAvg: number | null;
  cpuMax: number | null;
  gpuAvg: number | null;
  gpuMax: number | null;
  ramAvg: number | null;
  gpuTempMax: number | null;
}

export interface SessionWithHardware {
  sessionId: number;
  gameId: number;
  title: string;
  startedAt: string;
  durationSecs: number | null;
  hardware: SessionHardware;
}

export interface Drive {
  name: string;
  mount: string;
  total: number;
  free: number;
  used: number;
  usedPct: number;
  fileSystem: string;
  kind: "ssd" | "hdd" | "unknown";
  removable: boolean;
}

export interface SizeEntry {
  path: string;
  bytes: number;
}

export type StorageCategory = "games" | "programs" | "videos" | "images" | "documents" | "downloads" | "temp" | "other";

export interface ScanResult {
  root: string;
  totalBytes: number;
  files: number;
  dirs: number;
  skipped: number;
  cancelled: boolean;
  durationMs: number;
  children: SizeEntry[];
  largestDirs: SizeEntry[];
  largestFiles: SizeEntry[];
  categories: Array<{ category: StorageCategory; bytes: number; files: number }>;
}

export interface ScanProgress {
  files: number;
  bytes: number;
  current: string;
}

export interface GameStorage {
  gameId: number;
  title: string;
  platformId: string;
  installPath: string | null;
  installed: boolean;
  drive: string | null;
  bytes: number | null;
  measuredAt: string | null;
}

export interface CleanupGroup {
  id: "temp" | "thumbs";
  root: string;
  items: Array<{ path: string; bytes: number; isDir: boolean }>;
  bytes: number;
}

export interface CleanupReport {
  moved: number;
  bytes: number;
  skipped: number;
}

export interface StorageAlert {
  mount: string;
  kind: "low_free" | "low_pct" | "fast_growth";
  free: number;
  detail: number;
}

export interface AchievementCoverage {
  ownedWithStats: number;
  inLibrary: number;
  missing: Array<{ appId: string; name: string; playtimeMinutes: number | null }>;
  failed: string[];
  neverSynced: number;
}

// ----- Guardian & Automation (Phase 11) -----------------------------------------

export type GuardianState = "unknown" | "ok" | "changed" | "update" | "suspicious" | "missing";

export interface GuardianApp {
  id: number;
  name: string;
  path: string;
  gameId: number | null;
  platformId: string | null;
  platformGameId: string | null;
  version: string | null;
  createdAt: string;
  lastScanAt: string | null;
  state: GuardianState;
  files: number;
  bytes: number;
  pending: number;
  snapshots: number;
}

export interface GuardianSuggestion {
  gameId: number;
  title: string;
  path: string;
}

export interface GuardianDiff {
  added: string[];
  removed: string[];
  changed: string[];
}

export interface GuardianOutcome {
  appId: number;
  verdict: GuardianState;
  reasons: string[];
  files: number;
  hashed: number;
  added: number;
  removed: number;
  changed: number;
  cancelled: boolean;
  sample: GuardianDiff;
}

export interface GuardianProgress {
  appId: number;
  appName: string;
  index: number;
  count: number;
  done: number;
  total: number;
}

export interface GuardianPending {
  relPath: string;
  op: "added" | "removed" | "changed";
  kind: "program" | "config" | "data";
  size: number | null;
}

export interface GuardianEvent {
  id: number;
  appId: number;
  appName: string;
  at: string;
  kind: "baseline" | "quick" | "deep" | "accept" | "restore" | "repair";
  verdict: GuardianState | "info";
  added: number;
  removed: number;
  changed: number;
  details: Record<string, unknown> | null;
}

export interface GuardianSnapshot {
  id: number;
  appId: number;
  createdAt: string;
  label: string | null;
  files: number;
  bytes: number;
  backedUp: number;
}

export type Trigger =
  | { type: "windowsStart" }
  | { type: "appStart" }
  | { type: "gameStart"; gameId: number | null }
  | { type: "gameEnd"; gameId: number | null }
  | { type: "processStart"; name: string }
  | { type: "processEnd"; name: string }
  | { type: "storageLow" }
  | { type: "time"; at: string; days: number[] }
  | { type: "downloadDone" }
  | { type: "downloadFailed" };

export type Condition =
  | { type: "cpuAbove"; pct: number }
  | { type: "cpuBelow"; pct: number }
  | { type: "gpuAbove"; pct: number }
  | { type: "gpuBelow"; pct: number }
  | { type: "freeSpaceBelow"; mount: string; gb: number }
  | { type: "processRunning"; name: string }
  | { type: "processNotRunning"; name: string }
  | { type: "gameRunning"; gameId: number | null }
  | { type: "noGameRunning" }
  | { type: "timeBetween"; from: string; to: string }
  | { type: "downloadRunning" }
  | { type: "noDownloadRunning" };

export type Action =
  | { type: "launchApp"; path: string; args: string[] }
  | { type: "launchGame"; gameId: number }
  | { type: "closeApp"; name: string }
  | { type: "notify"; title: string; body: string }
  | { type: "powerPlan"; guid: string; name: string }
  | { type: "guardianScan"; appId: number | null; deep: boolean }
  | { type: "openFolder"; path: string }
  | { type: "runCommand"; program: string; args: string[] }
  | { type: "pauseDownloads" }
  | { type: "resumeDownloads" };

export interface RuleBody {
  trigger: Trigger;
  conditions: Condition[];
  actions: Action[];
  confirmedCritical: boolean;
}

export interface AutomationRule extends RuleBody {
  id: number;
  name: string;
  enabled: boolean;
  critical: boolean;
  createdAt: string;
  updatedAt: string;
  lastRunAt: string | null;
}

export interface AutomationRun {
  id: number;
  ruleId: number | null;
  ruleName: string;
  at: string;
  trigger: string;
  result: "ok" | "skipped" | "failed" | "test";
  message: string | null;
}

export interface AutomationTestResult {
  conditionsMet: boolean;
  failedCondition: string | null;
  executed: boolean;
  message: string;
}

export interface PowerPlan {
  guid: string;
  name: string;
  active: boolean;
}

// ----- Downloads & Remote (Phase 12) --------------------------------------------

export type DownloadStatus = "queued" | "downloading" | "paused" | "done" | "failed" | "cancelled";

export interface DownloadItem {
  id: number;
  url: string;
  fileName: string;
  targetDir: string;
  status: DownloadStatus;
  totalBytes: number | null;
  doneBytes: number;
  error: string | null;
  createdAt: string;
  updatedAt: string;
  finishedAt: string | null;
  speed: number;
  liveDone: number | null;
}

export interface DownloadProgress {
  id: number;
  done: number;
  total: number | null;
  speed: number;
}

export type RemotePermission = "view" | "launch" | "close" | "downloads" | "power" | "clipboard" | "mirror" | "files" | "settings" | "screen";
export const REMOTE_PERMISSIONS: RemotePermission[] = ["view", "launch", "close", "downloads", "power", "clipboard", "mirror", "files", "settings", "screen"];

export interface RemoteStatus {
  running: boolean;
  port: number | null;
  fingerprint: string | null;
  addresses: string[];
  connected: string[];
  /** The PC's Tailscale address (for mobile data), if Tailscale runs. */
  tailscale: string | null;
  /** Paused by the schedule: starts again at this time ("08:00"). */
  pausedUntil?: string | null;
}

export type RemoteRoute = "wlan" | "usb" | "tailscale";

/** How a phone is connected right now. */
export interface RemoteLink {
  deviceId: string;
  route: RemoteRoute;
  delayMs: number | null;
  /** Bytes since the connection started: to the phone / from the phone. */
  sent: number;
  received: number;
  seconds: number;
}

export type RemotePreset = "view" | "all" | "guest";

export interface RemoteLogEntry {
  id: number;
  at: string;
  deviceId: string;
  deviceName: string;
  action: string;
  detail: string | null;
  ok: boolean;
}

export interface PhonePhoto {
  id: string;
  name: string;
  size: number;
  /** Unix milliseconds */
  taken: number;
  width: number;
  height: number;
  /** Base64 JPEG */
  thumb: string;
}

export interface RemoteDeviceSettings {
  notify: boolean;
  audio: boolean;
  /** Short side in pixels (480/720/1080); 0 = any. */
  maxHeight: number;
  /** 30/60; 0 = any. */
  maxFps: number;
}

export interface RemoteDeviceInfo {
  battery: number | null;
  charging: boolean | null;
  android: string | null;
  app: string | null;
  /** The phone lets the PC show its newest photos (null: app too old). */
  photos?: boolean | null;
  updatedAt: string | null;
}

export interface RemoteDevice {
  id: string;
  name: string;
  model: string | null;
  permissions: RemotePermission[];
  createdAt: string;
  lastSeen: string | null;
  lastIp: string | null;
  online: boolean;
  settings: RemoteDeviceSettings;
  info: RemoteDeviceInfo;
  /** Unix seconds: guest rights end then. */
  guestUntil?: number | null;
}

export interface PairingView {
  uri: string;
  svg: string;
  code: string;
  expiresIn: number;
  addresses: string[];
  port: number;
}

export interface PairRequest {
  requestId: number;
  name: string;
  model: string | null;
  ip: string;
  /** Name of the existing entry: this phone was paired before (e.g. app reinstalled). */
  replaces: string | null;
}

export interface RemoteProgram {
  id: number;
  name: string;
  path: string;
  args: string[];
}

export interface RemoteTransfer {
  id: string;
  deviceId: string;
  direction: "up" | "down";
  name: string;
  size: number;
  sha256: string | null;
  done: number;
  state: "running" | "complete" | "failed" | "cancelled";
  path: string | null;
  createdAt: string;
  updatedAt: string;
}

export interface MirrorSession {
  deviceId: string;
  deviceName: string;
  width: number;
  height: number;
  fps: number;
  bitrateKbps: number;
  seconds: number;
  bytes: number;
  frames: number;
  audioCodec: "opus" | "aac" | null;
  sampleRate: number;
  channels: number;
}

export interface UsbDevice {
  serial: string;
  model: string | null;
  state: string;
  reversed: boolean;
}

export interface UsbStatus {
  adb: string | null;
  devices: UsbDevice[];
  problem: string | null;
}

// ----- Year in review ------------------------------------------------------------

export interface YearReview {
  year: number;
  /** Years with data, newest first. */
  years: number[];
  /** First day GAMEVAULT recorded anything ("YYYY-MM-DD"). */
  trackedSince: string | null;
  seconds: number;
  sessions: number;
  gamesPlayed: number;
  activeDays: number;
  longest: { gameId: number; title: string; seconds: number; startedAt: string; coverPath: string | null } | null;
  topGames: TopGame[];
  /** Always twelve entries. */
  months: Bucket[];
  busiestDay: Bucket | null;
  streakDays: number;
  favoriteHour: number | null;
  /** 0 = Sunday. */
  favoriteWeekday: number | null;
  topGenre: Share | null;
  topPlatform: Share | null;
  achievements: number;
  perfectGames: number;
  rarest: { title: string; gameTitle: string; percent: number; iconUrl: string | null } | null;
  completedGames: number;
  screenshots: number;
}

// ----- Extras of 1.0.0 -------------------------------------------------------------

/** How long a game takes, in minutes (`null` = unknown). */
export interface BeatTimes {
  main: number | null;
  extra: number | null;
  full: number | null;
}

export interface SeriesGame extends GameSummary {
  year: number | null;
}

export interface GameSeries {
  name: string;
  /** In playing order. */
  games: SeriesGame[];
  completed: number;
  playtimeSeconds: number;
}

/** What happened while playing (shown afterwards). */
export interface SessionSummary {
  sessionId: number;
  game: GameSummary;
  backgroundPath: string | null;
  startedAt: string;
  endedAt: string;
  seconds: number;
  sessionCount: number;
  record: boolean;
  achievements: Achievement[];
  achievementsUnlocked: number;
  achievementsTotal: number;
  media: MediaItem[];
  mediaTotal: number;
}

export interface Milestone {
  game: GameSummary;
  kind: "hours100" | "completed" | "perfect";
  reachedAt: string;
  achievements: number;
}

/** A saved look (Documents\GAMEVAULT\Designs\*.gvdesign). */
export interface Design {
  file: string;
  name: string;
  author: string | null;
  createdAt: string | null;
  sizeBytes: number;
  look: Partial<Settings>;
  pictures: string[];
  video: boolean;
  thumb: string | null;
}

export interface DesignOverview {
  folder: string;
  designs: Design[];
  /** There is a look to go back to. */
  previous: boolean;
}

export interface SavedDesign {
  design: Design;
  videoLeftOut: boolean;
}

export interface DiscordStatus {
  state: "off" | "noId" | "badId" | "ready" | "shown" | "closed" | "refused";
  user: string | null;
  game: string | null;
}
