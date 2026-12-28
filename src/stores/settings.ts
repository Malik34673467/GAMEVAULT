import { create } from "zustand";
import { api, onEvent } from "../lib/api";
import type { SettingKey, Settings } from "../types/api";

export const DEFAULT_SETTINGS: Settings = {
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
  closeToTray: true,
  trayHintShown: false,
  startWithWindows: false,
  startMinimized: true,
  autoInstallUpdates: false,
  notifyAchievements: true,
  notifySessionEnd: false,
  notifyUpdates: true,
  notifyBackups: true,
  globalShortcut: "Ctrl+Shift+G",
  homeWidgets: ["featured", "overview", "continue", "roblox", "recentlyAdded", "favorites", "activity"],
  uiDensity: "comfortable",
  saveBackupAuto: true,
  saveBackupKeep: 10,
  hwWidgets: ["cpu", "gpu", "ram", "temps", "cores", "fps", "system"],
  hwIntervalSec: 1,
  hwHistory: false,
  hwHistoryIntervalSec: 30,
  hwRetentionDays: 14,
  storageAlerts: true,
  storageMinFreeGb: 20,
  storageMinFreePct: 10,
  notifyGuardian: true,
  automationEnabled: true,
  guardianAutoScan: "weekly",
  minimizeOnLaunch: false,
  quietWhileGaming: false,
  playReminderMinutes: 0,
  uiScale: 100,
  startPage: "last",
  downloadDir: null,
  downloadParallel: 2,
  downloadLimitKbps: 0,
  notifyDownloads: true,
  remoteEnabled: false,
  remoteUsb: true,
  uiCorners: "round",
  uiTint: false,
  uiGlass: false,
  uiBackground: null,
  uiBackgroundDim: 60,
  uiBackgroundBlur: true,
  uiColors: {},
  uiImages: {},
  uiImageDim: 55,
  uiFont: "inter",
  appIcon: "violet",
  season: "auto",
  daySky: true,
  dustyCovers: true,
  unpackGames: true,
  unpackSeen: null,
  vaultRoom: true,
  remoteClipSync: false,
  remoteScheduleOn: false,
  remoteFrom: "08:00",
  remoteTo: "23:00",
  introAnimation: true,
  launchAnimation: true,
  sessionCredits: true,
  milestones: true,
  loadingTips: true,
  ownTips: [],
  shelfEnabled: true,
  secretsFound: [],
  tourState: "none",
  lastVersion: null,
  notifyMods: true,
  discordEnabled: false,
  discordAppId: null,
  remotePort: 47820,
  tempAlert: true,
  tempLimitC: 85,
  notifyCrash: true,
  mirrorAutoOpen: true,
};

/** Settings that the desktop shell (tray, autostart, shortcut) must re-read. */
const SHELL_KEYS: SettingKey[] = ["language", "startWithWindows", "globalShortcut", "appIcon", "discordEnabled", "discordAppId"];

interface SettingsState {
  values: Settings;
  loaded: boolean;
  load: () => Promise<void>;
  /** Optimistic update; reverts and rethrows if the backend rejects the value. */
  set: <K extends SettingKey>(key: K, value: Settings[K]) => Promise<void>;
  /** Back to the default value. */
  reset: (key: SettingKey) => Promise<void>;
}

export const useSettings = create<SettingsState>((set, get) => ({
  values: DEFAULT_SETTINGS,
  loaded: false,
  load: async () => {
    const stored = await api.settingsGetAll();
    set({ values: { ...DEFAULT_SETTINGS, ...stored }, loaded: true });
  },
  reset: async (key) => {
    await api.settingsReset(key);
    set((s) => ({ values: { ...s.values, [key]: DEFAULT_SETTINGS[key] } }));
    if (SHELL_KEYS.includes(key)) await api.shellApply().catch(() => null);
  },
  set: async (key, value) => {
    const previous = get().values[key];
    set((s) => ({ values: { ...s.values, [key]: value } }));
    try {
      await api.settingsSet(key, value);
      if (SHELL_KEYS.includes(key)) {
        const r = await api.shellApply().catch(() => null);
        if (r && key === "globalShortcut" && !r.shortcutOk) throw { code: "validation", reason: r.shortcutError ?? "shortcut_taken" };
      }
    } catch (e) {
      set((s) => ({ values: { ...s.values, [key]: previous } }));
      throw e;
    }
  },
}));

export const useSetting = <K extends SettingKey>(key: K): Settings[K] => useSettings((s) => s.values[key]);

// A paired phone changed a setting (Remote → PC modules): show it right away.
void onEvent<{ key: SettingKey; value: unknown }>("gv://settings-changed", (e) => {
  useSettings.setState((s) => ({ values: { ...s.values, [e.key]: e.value } }));
}).catch(() => undefined);
