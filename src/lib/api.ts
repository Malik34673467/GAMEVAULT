// Typed wrappers around the Rust commands (src-tauri/src/commands.rs).
// Components never call `invoke` directly – they use these functions.

import { convertFileSrc, invoke as tauriInvoke, isTauri } from "@tauri-apps/api/core";
import type {
  AnalyzedMod,
  GameBadges,
  InstallReport,
  MinecraftMod,
  MinecraftOverview,
  ModConflict,
  ModInboxItem,
  ModView,
  RemoteTransfer,
  Achievement,
  AchievementOverview,
  AppInfo,
  AppNotification,
  BackupInfo,
  BackupOverview,
  Bucket,
  Challenge,
  ChallengeInput,
  Dashboard,
  ImportItem,
  ImportReport,
  IntegrationsInfo,
  JobsState,
  LibraryScanReport,
  MediaItem,
  MediaPage,
  MediaQuery,
  MediaScanReport,
  MediaUpdate,
  RunningGame,
  Session,
  SessionPage,
  StatsRange,
  SuggestedFolder,
  SyncReport,
  SteamProfile,
  ShellState,
  FolderKind,
  GameFolder,
  GameWithFolders,
  SaveBackup,
  ModEntry,
  GameModSuggestions,
  Dlc,
  SaveGameOverview,
  UpdateInfo,
  YearReview,
  BeatTimes,
  GameSeries,
  SessionSummary,
  Design,
  DesignOverview,
  SavedDesign,
  DiscordStatus,
  Milestone,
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
  AchievementCoverage,
  DownloadItem,
  MirrorSession,
  PairingView,
  RemoteDevice,
  RemoteDeviceSettings,
  RemoteLink,
  RemoteLogEntry,
  RemotePermission,
  RemotePreset,
  PhonePhoto,
  RemoteProgram,
  RemoteStatus,
  AutomationRule,
  AutomationRun,
  AutomationTestResult,
  GuardianApp,
  GuardianDiff,
  GuardianEvent,
  GuardianPending,
  GuardianSnapshot,
  GuardianSuggestion,
  PowerPlan,
  RuleBody,
  CleanupGroup,
  CleanupReport,
  Drive,
  GameStorage,
  HwHistoryPoint,
  HwSnapshot,
  SessionWithHardware,
  StorageAlert,
  SystemInfo,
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
  return friendly(async () => {
    if (hasBackend) return tauriInvoke<T>(cmd, args);
    if (!mockInvoke) {
      // Browser preview for UI development only – never part of the desktop app's data path.
      const mod = await import("./mockBackend");
      mockInvoke = mod.mockInvoke;
    }
    return mockInvoke<T>(cmd, args);
  });
}

/** Every failure becomes an ApiError with a code the interface can explain. */
async function friendly<T>(run: () => Promise<T>): Promise<T> {
  try {
    return await run();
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
  steamSetApiKey: (key: string | null) => call<void>("steam_set_api_key", { key }),
  libraryScan: () => call<LibraryScanReport>("library_scan"),
  libraryScanCancel: () => call<void>("library_scan_cancel"),
  libraryImport: (items: ImportItem[]) => call<ImportReport>("library_import", { items }),
  enrichStart: () => call<void>("enrich_start"),
  jobsState: () => call<JobsState>("jobs_state"),

  statsDashboard: (range: StatsRange) => call<Dashboard>("stats_dashboard", { range }),
  statsCalendar: (range: StatsRange) => call<Bucket[]>("stats_calendar", { range }),
  statsSessions: (range: StatsRange, gameId: number | null, limit: number, offset: number) =>
    call<SessionPage>("stats_sessions", { range, gameId, limit, offset }),

  achievementsOverview: () => call<AchievementOverview>("achievements_overview"),
  steamProfile: () => call<SteamProfile | null>("steam_profile"),
  // Desktop shell
  shellApply: () => call<ShellState>("shell_apply"),
  shellTestNotification: () => call<void>("shell_test_notification"),
  appQuit: () => call<void>("app_quit"),
  robloxAdd: (input: string) => call<number>("roblox_add", { input }),
  epicCatalogStatus: () =>
    call<{ caches: { path: string; exists: boolean; items: number }[]; epicGames: number; matched: number; unmatched: string[]; similar: string[]; addons: number }>("epic_catalog_status"),
  achievementsCoverage: () => call<AchievementCoverage>("achievements_coverage"),
  achievementsImportMissing: (appIds: string[]) => call<number>("achievements_import_missing", { appIds }),
  // Downloads
  downloadsList: () => call<DownloadItem[]>("downloads_list"),
  downloadsAdd: (url: string, name: string | null) => call<number>("downloads_add", { url, name }),
  downloadsPause: (id: number) => call<void>("downloads_pause", { id }),
  downloadsResume: (id: number) => call<void>("downloads_resume", { id }),
  downloadsCancel: (id: number) => call<void>("downloads_cancel", { id }),
  downloadsPauseAll: () => call<number>("downloads_pause_all"),
  downloadsResumeAll: () => call<number>("downloads_resume_all"),
  downloadsRemove: (id: number) => call<void>("downloads_remove", { id }),
  downloadsClear: () => call<number>("downloads_clear"),
  downloadsReveal: (id: number) => call<void>("downloads_reveal", { id }),
  downloadsFolder: () => call<string>("downloads_folder"),
  // Remote
  remoteStatus: () => call<RemoteStatus>("remote_status"),
  remoteSetEnabled: (enabled: boolean) => call<RemoteStatus>("remote_set_enabled", { enabled }),
  remotePairingStart: () => call<PairingView>("remote_pairing_start"),
  remotePairingCancel: () => call<void>("remote_pairing_cancel"),
  remotePairAnswer: (requestId: number, allow: boolean) => call<boolean>("remote_pair_answer", { requestId, allow }),
  remoteDevices: () => call<RemoteDevice[]>("remote_devices"),
  remoteDevicePermissions: (id: string, permissions: RemotePermission[]) => call<void>("remote_device_permissions", { id, permissions }),
  remoteDeviceRename: (id: string, name: string) => call<void>("remote_device_rename", { id, name }),
  remoteDeviceRemove: (id: string) => call<void>("remote_device_remove", { id }),
  remoteDeviceSettings: (id: string, settings: RemoteDeviceSettings) => call<void>("remote_device_settings", { id, settings }),
  remoteDeviceRing: (id: string) => call<void>("remote_device_ring", { id }),
  remoteDeviceDisconnect: (id: string) => call<void>("remote_device_disconnect", { id }),
  remoteDeviceSendText: (id: string, text: string) => call<void>("remote_device_send_text", { id, text }),
  remotePrograms: () => call<RemoteProgram[]>("remote_programs"),
  remoteProgramAdd: (name: string, path: string, args: string[]) => call<number>("remote_program_add", { name, path, args }),
  remoteProgramRemove: (id: number) => call<void>("remote_program_remove", { id }),
  remotePowerCancel: () => call<void>("remote_power_cancel"),
  remoteSendTest: () => call<void>("remote_send_test"),
  remoteRefresh: () => call<RemoteStatus>("remote_refresh"),
  remoteLinks: () => call<RemoteLink[]>("remote_links"),
  remoteLog: (deviceId: string | null) => call<RemoteLogEntry[]>("remote_log_list", { deviceId }),
  remoteLogClear: () => call<void>("remote_log_clear"),
  remoteDevicePreset: (id: string, preset: RemotePreset) => call<RemotePermission[]>("remote_device_preset", { id, preset }),
  remotePhotos: (id: string, offset: number) => call<{ photos: PhonePhoto[]; more: boolean }>("remote_photos", { id, offset }),
  remotePhotoGet: (id: string, photo: string) => call<void>("remote_photo_get", { id, photo }),
  mirrorMini: (open: boolean, back = false) => call<boolean>("mirror_mini", { open, back }),
  mirrorMiniOpen: () => call<boolean>("mirror_mini_open"),
  mirrorRecordStart: (ext: string) => call<void>("mirror_record_start", { ext }),
  mirrorRecordStop: () => call<string | null>("mirror_record_stop"),
  mirrorStatus: () => call<MirrorSession | null>("mirror_status"),
  mirrorDetach: () => call<void>("mirror_detach"),
  mirrorKeyframe: () => call<void>("mirror_keyframe"),
  mirrorStop: () => call<void>("mirror_stop"),
  /** Ask the sharing phone for control or end it. Returns the current state. */
  remoteControl: (action: "request" | "stop") => call<string | null>("remote_control", { action }),
  remoteControlInput: (event: Record<string, unknown>) => call<void>("remote_control_input", { event }),
  remoteTransfers: () => call<RemoteTransfer[]>("remote_transfers"),
  appearanceSetImage: (slot: string, path: string | null) => call<string | null>("appearance_set_image", { slot, path }),
  appearanceSetBackground: (path: string | null) => call<string | null>("appearance_set_background", { path }),
  remoteUsbStatus: () => call<import("../types/api").UsbStatus>("remote_usb_status"),
  remoteTailscale: (action: "download" | "firewall") => call<boolean>("remote_tailscale", { action }),
  remoteScreenStatus: () => call<{ deviceId: string; deviceName: string; seconds: number } | null>("remote_screen_status"),
  remoteScreenStop: () => call<void>("remote_screen_stop"),
  remoteTransferCancel: (id: string) => call<void>("remote_transfer_cancel", { id }),
  remoteSendFiles: (deviceId: string, paths: string[]) => call<number>("remote_send_files", { deviceId, paths }),
  remoteOpenFolder: (which: "inbox" | "share" | "captures") => call<void>("remote_open_folder", { which }),
  // Guardian
  guardianList: () => call<GuardianApp[]>("guardian_list"),
  guardianSuggestions: () => call<GuardianSuggestion[]>("guardian_suggestions"),
  guardianRegister: (name: string, path: string, gameId: number | null) => call<number>("guardian_register", { name, path, gameId }),
  guardianUnregister: (appId: number) => call<void>("guardian_unregister", { appId }),
  guardianScan: (appId: number | null, kind: "quick" | "deep" | "full") => call<void>("guardian_scan", { appId, kind }),
  guardianRebuild: (appId: number) => call<void>("guardian_rebuild", { appId }),
  guardianCancel: () => call<void>("guardian_cancel"),
  guardianRunning: () => call<boolean>("guardian_running"),
  guardianPending: (appId: number) => call<GuardianPending[]>("guardian_pending", { appId }),
  guardianAccept: (appId: number) => call<number>("guardian_accept", { appId }),
  guardianEvents: (appId: number | null) => call<GuardianEvent[]>("guardian_events", { appId }),
  guardianSnapshots: (appId: number) => call<GuardianSnapshot[]>("guardian_snapshots", { appId }),
  guardianSnapshotCreate: (appId: number, label: string | null, backup: boolean) => call<GuardianSnapshot>("guardian_snapshot_create", { appId, label, backup }),
  guardianSnapshotDelete: (snapshotId: number) => call<void>("guardian_snapshot_delete", { snapshotId }),
  guardianCompare: (appId: number, from: number | null, to: number | null) => call<GuardianDiff>("guardian_compare", { appId, from, to }),
  guardianBackedUp: (snapshotId: number) => call<string[]>("guardian_backed_up", { snapshotId }),
  guardianRestore: (snapshotId: number, relPath: string) => call<void>("guardian_restore", { snapshotId, relPath }),
  guardianRepair: (appId: number) => call<"steam" | "epic" | "none">("guardian_repair", { appId }),
  // Automation
  automationList: () => call<AutomationRule[]>("automation_list"),
  automationCreate: (name: string, body: RuleBody) => call<number>("automation_create", { name, body }),
  automationUpdate: (id: number, name: string, body: RuleBody) => call<void>("automation_update", { id, name, body }),
  automationSetEnabled: (id: number, enabled: boolean) => call<void>("automation_set_enabled", { id, enabled }),
  automationDelete: (id: number) => call<void>("automation_delete", { id }),
  automationDuplicate: (id: number, suffix: string) => call<number>("automation_duplicate", { id, suffix }),
  automationRuns: (ruleId: number | null) => call<AutomationRun[]>("automation_runs", { ruleId }),
  automationTest: (id: number, execute: boolean) => call<AutomationTestResult>("automation_test", { id, execute }),
  automationPowerPlans: () => call<PowerPlan[]>("automation_power_plans"),
  automationProcesses: () => call<string[]>("automation_processes"),
  // Hardware & storage
  hwInfo: () => call<SystemInfo>("hw_info"),
  hwSample: () => call<HwSnapshot>("hw_sample"),
  hwHistory: (range: "30m" | "1h" | "24h" | "7d") => call<HwHistoryPoint[]>("hw_history", { range }),
  hwSessions: () => call<SessionWithHardware[]>("hw_sessions"),
  hwHistoryClear: () => call<void>("hw_history_clear"),
  storageDrives: () => call<Drive[]>("storage_drives"),
  storageScanStart: (path: string) => call<void>("storage_scan_start", { path }),
  storageScanCancel: () => call<void>("storage_scan_cancel"),
  storageScanRunning: () => call<boolean>("storage_scan_running"),
  storageGames: () => call<GameStorage[]>("storage_games"),
  storageMeasureGames: (gameId: number | null) => call<void>("storage_measure_games", { gameId }),
  storageMeasureCancel: () => call<void>("storage_measure_cancel"),
  storageCleanupPreview: () => call<CleanupGroup[]>("storage_cleanup_preview"),
  storageCleanup: (paths: string[]) => call<CleanupReport>("storage_cleanup", { paths }),
  storageAlerts: () => call<StorageAlert[]>("storage_alerts"),
  openInExplorer: (path: string) => call<void>("open_in_explorer", { path }),
  // Saves & mods
  foldersOverview: () => call<GameWithFolders[]>("folders_overview"),
  foldersList: (gameId: number, kind: FolderKind) => call<GameFolder[]>("folders_list", { gameId, kind }),
  folderAdd: (gameId: number, kind: FolderKind, path: string, pattern: string | null = null, label: string | null = null) =>
    call<GameFolder>("folder_add", { gameId, kind, path, pattern, label }),
  modsDetect: (gameId: number | null) => call<GameModSuggestions[]>("mods_detect", { gameId }),
  modsView: (gameId: number) => call<ModView>("mods_view", { gameId }),
  modsSignature: (gameId: number) => call<string>("mods_signature", { gameId }),
  modsAnswer: (gameId: number, folder: string, name: string, isMod: boolean) => call<void>("mods_answer", { gameId, folder, name, isMod }),
  folderRemove: (id: number) => call<void>("folder_remove", { id }),
  folderOpen: (id: number) => call<void>("folder_open", { id }),
  saveSuggestions: (gameId: number) => call<string[]>("save_suggestions", { gameId }),
  saveBackupsList: (gameId: number) => call<SaveBackup[]>("save_backups_list", { gameId }),
  saveBackupCreate: (gameId: number) => call<SaveBackup>("save_backup_create", { gameId }),
  saveBackupRestore: (gameId: number, fileName: string) => call<number>("save_backup_restore", { gameId, fileName }),
  saveBackupDelete: (gameId: number, fileName: string) => call<void>("save_backup_delete", { gameId, fileName }),
  saveBackupsOpen: (gameId: number) => call<void>("save_backups_open", { gameId }),
  modsList: (gameId: number) => call<ModEntry[]>("mods_list", { gameId }),
  modSetEnabled: (gameId: number, folderId: number, name: string, enabled: boolean) =>
    call<void>("mod_set_enabled", { gameId, folderId, name, enabled }),
  modsInstall: (gameId: number, folderId: number, sources: string[]) => call<number>("mods_install", { gameId, folderId, sources }),
  modRemove: (gameId: number, folderId: number, name: string) => call<string>("mod_remove", { gameId, folderId, name }),
  modNotes: (gameId: number, name: string, notes: string | null) => call<void>("mod_notes", { gameId, name, notes }),
  modsAnalyze: (paths: string[]) => call<AnalyzedMod[]>("mods_analyze", { paths }),
  modsImport: (source: string, gameId: number, folderId: number | null) => call<InstallReport>("mods_import", { source, gameId, folderId }),
  modsInboxAdd: (paths: string[]) => call<number>("mods_inbox_add", { paths }),
  modsInboxList: () => call<ModInboxItem[]>("mods_inbox_list"),
  modsInboxAssign: (id: number, gameId: number, folderId: number | null) => call<InstallReport>("mods_inbox_assign", { id, gameId, folderId }),
  modsInboxRemove: (id: number) => call<void>("mods_inbox_remove", { id }),
  modsConflicts: (gameId: number) => call<ModConflict[]>("mods_conflicts", { gameId }),
  gameBadges: (gameId: number) => call<GameBadges>("game_badges", { gameId }),
  minecraftOverview: () => call<MinecraftOverview>("minecraft_overview"),
  minecraftMods: (profileId: string) => call<MinecraftMod[]>("minecraft_mods", { profileId }),
  minecraftSetModsEnabled: (profileId: string, files: string[], enabled: boolean) =>
    call<number>("minecraft_set_mods_enabled", { profileId, files, enabled }),
  minecraftInstallMods: (profileId: string, sources: string[]) => call<string[]>("minecraft_install_mods", { profileId, sources }),
  minecraftRemoveMod: (profileId: string, file: string) => call<string>("minecraft_remove_mod", { profileId, file }),
  /** What happened: this very profile starts, it is chosen in the launcher, or only the launcher opens. */
  minecraftLaunch: (profileId: string, launcherOnly = false) =>
    call<"direct" | "preselected" | "launcher">("minecraft_launch", { profileId, launcherOnly }),
  minecraftOpenFolder: (profileId: string) => call<void>("minecraft_open_folder", { profileId }),
  minecraftDirs: () => call<string[]>("minecraft_dirs"),
  minecraftDirAdd: (path: string) => call<void>("minecraft_dir_add", { path }),
  minecraftDirRemove: (path: string) => call<void>("minecraft_dir_remove", { path }),
  achievementsForGame: (gameId: number) => call<Achievement[]>("achievements_for_game", { gameId }),
  /** `force`: load everything again, even games synced today (manual sync). */
  achievementsSync: (gameId: number | null, force = true) => call<SyncReport>("achievements_sync", { gameId, force }),
  dlcsForGame: (gameId: number) => call<Dlc[]>("dlcs_for_game", { gameId }),
  dlcOpenStore: (externalId: string) => call<void>("dlc_open_store", { externalId }),
  savesOverview: () => call<SaveGameOverview[]>("saves_overview"),
  achievementsSyncCancel: () => call<void>("achievements_sync_cancel"),
  challenges: (gameId: number | null) => call<Challenge[]>("challenges_list", { gameId }),
  createChallenge: (input: ChallengeInput) => call<Challenge>("challenge_create", { input }),
  updateChallenge: (id: number, input: ChallengeInput) => call<Challenge>("challenge_update", { id, input }),
  setChallengeDone: (id: number, done: boolean) => call<Challenge>("challenge_set_done", { id, done }),
  deleteChallenge: (id: number) => call<void>("challenge_delete", { id }),

  mediaQuery: (query: MediaQuery) => call<MediaPage>("media_query", { query }),
  mediaGames: () => call<NamedItem[]>("media_games"),
  mediaUpdate: (id: number, update: MediaUpdate) => call<MediaItem>("media_update", { id, update }),
  mediaRemove: (ids: number[]) => call<number>("media_remove", { ids }),
  mediaImport: (paths: string[]) => call<number>("media_import", { paths }),
  mediaScan: () => call<MediaScanReport>("media_scan"),
  mediaThumbnail: (id: number) => call<string | null>("media_thumbnail", { id }),
  mediaOpen: (id: number) => call<void>("media_open", { id }),
  mediaReveal: (id: number) => call<void>("media_reveal", { id }),
  mediaSuggestedDirs: () => call<SuggestedFolder[]>("media_suggested_dirs"),

  backupsOverview: () => call<BackupOverview>("backups_overview"),
  backupCreate: () => call<BackupInfo>("backup_create"),
  backupDelete: (fileName: string) => call<void>("backup_delete", { fileName }),
  backupRestore: (fileName: string) => call<void>("backup_restore", { fileName }),
  backupOpenFolder: () => call<void>("backup_open_folder"),

  trackingRunning: () => call<RunningGame[]>("tracking_running"),
  sessions: (gameId: number) => call<Session[]>("sessions_list", { gameId }),
  deleteSession: (id: number) => call<void>("session_delete", { id }),
  correctSession: (id: number, minutes: number) => call<void>("session_correct", { id, minutes }),

  yearReview: (year: number) => call<YearReview>("year_review", { year }),
  /** `data`: PNG as Base64. Returns the path in Pictures\\GAMEVAULT. */
  pictureSave: (name: string, data: string) => call<string>("picture_save", { name, data }),
  pictureReveal: (path: string) => call<void>("picture_reveal", { path }),

  beatTimes: (gameId: number) => call<BeatTimes>("beat_times_get", { gameId }),
  setBeatTimes: (gameId: number, times: BeatTimes) => call<void>("beat_times_set", { gameId, times }),
  /** Opens howlongtobeat.com with a search for the game. */
  lookupBeatTimes: (gameId: number) => call<void>("beat_times_lookup", { gameId }),
  series: () => call<GameSeries[]>("series_list"),
  /** `null`: the game belongs to no series. */
  setSeries: (gameId: number, name: string | null) => call<void>("series_set", { gameId, name }),
  resetSeries: (gameId: number) => call<void>("series_reset", { gameId }),
  renameSeries: (gameIds: number[], name: string) => call<void>("series_rename", { gameIds, name }),
  sessionSummary: (sessionId: number) => call<SessionSummary>("session_summary", { sessionId }),
  milestones: () => call<Milestone[]>("milestones_pending"),
  milestoneSeen: (gameId: number, kind: string) => call<void>("milestone_seen", { gameId, kind }),
  discordStatus: () => call<DiscordStatus>("discord_status"),
  discordTest: () => call<DiscordStatus>("discord_test"),
  discordPortal: () => call<void>("discord_portal"),
  designs: () => call<DesignOverview>("designs_list"),
  designSave: (name: string) => call<SavedDesign>("design_save", { name }),
  designRead: (path: string) => call<Design>("design_read", { path }),
  designImport: (path: string) => call<Design>("design_import", { path }),
  designApply: (file: string) => call<Design>("design_apply", { file }),
  designUndo: () => call<void>("design_undo"),
  designRemove: (file: string) => call<void>("design_remove", { file }),
  designReveal: (file: string) => call<void>("design_reveal", { file }),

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

/** Native file picker for several files. Returns `[]` when cancelled. */
export async function pickFiles(filterName: string, extensions: string[]): Promise<string[]> {
  if (!hasBackend) {
    const r = window.prompt(`${filterName} (${extensions.join(", ")})`);
    return r ? [r] : [];
  }
  const { open } = await import("@tauri-apps/plugin-dialog");
  const res = await open({ multiple: true, directory: false, filters: [{ name: filterName, extensions }] });
  if (Array.isArray(res)) return res;
  return typeof res === "string" ? [res] : [];
}

/** Native picker for several files or folders (mods). */
export async function pickPaths(directory: boolean): Promise<string[]> {
  if (!hasBackend) {
    const r = window.prompt(directory ? "Folder" : "File");
    return r ? [r] : [];
  }
  const { open } = await import("@tauri-apps/plugin-dialog");
  const res = await open({ multiple: true, directory });
  if (Array.isArray(res)) return res;
  return typeof res === "string" ? [res] : [];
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

/** Sends bytes (a picture or a piece of a video) without turning them into text. */
export async function sendBytes<T>(cmd: "mirror_shot" | "mirror_record_chunk", data: Uint8Array): Promise<T> {
  if (!hasBackend) return call<T>(cmd, {});
  return friendly(() => tauriInvoke<T>(cmd, data));
}

/** Is this the small window with the phone screen? */
export const isMiniWindow: boolean = (() => {
  if (!hasBackend) return typeof location !== "undefined" && new URLSearchParams(location.search).has("mini");
  const w = window as unknown as { __TAURI_INTERNALS__?: { metadata?: { currentWindow?: { label?: string } } } };
  return w.__TAURI_INTERNALS__?.metadata?.currentWindow?.label === "mirror-mini";
})();

/** Receives the phone's screen frames (binary) for the Mirror page. */
export async function mirrorAttach(onFrame: (buf: ArrayBuffer) => void): Promise<MirrorSession | null> {
  if (!hasBackend) return (await import("./mockBackend")).mockMirror(onFrame);
  const { Channel, invoke } = await import("@tauri-apps/api/core");
  const ch = new Channel<unknown>();
  ch.onmessage = (m) => {
    if (m instanceof ArrayBuffer) onFrame(m);
    else if (ArrayBuffer.isView(m)) onFrame(m.buffer.slice(m.byteOffset, m.byteOffset + m.byteLength) as ArrayBuffer);
    else if (Array.isArray(m)) onFrame(new Uint8Array(m as number[]).buffer);
  };
  return invoke<MirrorSession | null>("mirror_attach", { channel: ch });
}
