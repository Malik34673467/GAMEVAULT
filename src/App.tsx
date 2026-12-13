import { lazy, Suspense, useEffect, useRef, useState } from "react";
import { AlertOctagon, Download, FlaskConical, FolderOpen } from "lucide-react";
import { currentLanguage, detectLanguage, translate, useT } from "./i18n";
import { api, fileUrl, hasBackend, onEvent } from "./lib/api";
import { applyColors } from "./lib/look";
import { data } from "./lib/data";
import { useLibrary } from "./stores/library";
import { useNav } from "./stores/nav";
import { useNotifications } from "./stores/notifications";
import { useSettings } from "./stores/settings";
import { toast } from "./stores/toast";
import { useTracking } from "./stores/tracking";
import { useUpdate } from "./stores/update";
import { SetupWizard } from "./components/setup/SetupWizard";
import type { AppInfo, PageState, UpdateInfo, UpdateProgress } from "./types/api";
import { DialogHost } from "./components/games/DialogHost";
import { RemoteHost } from "./components/layout/RemoteHost";
import { Sidebar } from "./components/layout/Sidebar";
import { TopBar } from "./components/layout/TopBar";
import { Button } from "./components/ui/Button";
import { Toasts } from "./components/ui/Feedback";
import { MenuHost } from "./components/ui/Menu";
import { ComingSoonPage } from "./pages/ComingSoonPage";
import { GameDetailsPage } from "./pages/GameDetailsPage";
import { HomePage } from "./pages/HomePage";
import { LibraryPage } from "./pages/LibraryPage";
import { SettingsPage } from "./pages/SettingsPage";
// Pages with charts and the gallery load on demand – keeps the start fast.
const StatisticsPage = lazy(() => import("./pages/StatisticsPage").then((m) => ({ default: m.StatisticsPage })));
const AchievementsPage = lazy(() => import("./pages/AchievementsPage").then((m) => ({ default: m.AchievementsPage })));
const GalleryPage = lazy(() => import("./pages/GalleryPage").then((m) => ({ default: m.GalleryPage })));
const ModsPage = lazy(() => import("./pages/ModsPage").then((m) => ({ default: m.ModsPage })));
const MinecraftPage = lazy(() => import("./pages/MinecraftPage").then((m) => ({ default: m.MinecraftPage })));
const BackupsPage = lazy(() => import("./pages/BackupsPage").then((m) => ({ default: m.BackupsPage })));
const HardwarePage = lazy(() => import("./pages/HardwarePage").then((m) => ({ default: m.HardwarePage })));
const GuardianPage = lazy(() => import("./pages/GuardianPage").then((m) => ({ default: m.GuardianPage })));
const AutomationPage = lazy(() => import("./pages/AutomationPage").then((m) => ({ default: m.AutomationPage })));
const DownloadsPage = lazy(() => import("./pages/DownloadsPage").then((m) => ({ default: m.DownloadsPage })));
const RemotePage = lazy(() => import("./pages/RemotePage").then((m) => ({ default: m.RemotePage })));
const MirrorPage = lazy(() => import("./pages/MirrorPage").then((m) => ({ default: m.MirrorPage })));
const StoragePage = lazy(() => import("./pages/StoragePage").then((m) => ({ default: m.StoragePage })));
import { BackupList, useBackups } from "./components/insights/Backups";
import logo from "./assets/logo-mark.svg";

type Boot = { state: "loading" } | { state: "ready" } | { state: "failed"; info: AppInfo | null; technical: string };

export default function App() {
  const [boot, setBoot] = useState<Boot>({ state: "loading" });

  useEffect(() => {
    (async () => {
      const info = await api.appInfo();
      if (info.startupError) {
        setBoot({ state: "failed", info, technical: info.startupError.technical });
        return;
      }
      const settings = useSettings.getState();
      await settings.load();
      if (!useSettings.getState().values.language) {
        await settings.set("language", detectLanguage()).catch(() => undefined);
      }
      const v = useSettings.getState().values;
      await restorePage(v.startPage === "home" ? { page: "home" } : v.startPage === "library" ? { page: "library" } : v.lastPage);
      setBoot({ state: "ready" });
      // Non-blocking: secondary data loads after the first paint.
      void useNotifications.getState().reload();
      void useLibrary.getState().reloadMeta();
      void useTracking.getState().init();
      void watchBackground();
      void useUpdate
        .getState()
        .loadStatus()
        .then(() => {
          const u = useUpdate.getState();
          if (u.status?.configured && useSettings.getState().values.autoUpdateCheck) void u.check(true);
        });
    })().catch((e: unknown) => setBoot({ state: "failed", info: null, technical: e instanceof Error ? e.message : String(e) }));
  }, []);

  useAppearance();

  if (boot.state === "loading") return <Splash />;
  if (boot.state === "failed") return <StartupError info={boot.info} technical={boot.technical} />;
  return <Shell />;
}

/** Reacts to background jobs: refreshed library, restore result, backup errors. */
async function watchBackground() {
  if (!hasBackend) return;
  const t = (k: string, p?: Record<string, string | number>) => translate(currentLanguage(), k, p);
  let timer: ReturnType<typeof setTimeout> | undefined;
  await onEvent("gv://library-changed", () => {
    clearTimeout(timer);
    timer = setTimeout(() => {
      useLibrary.getState().bump();
      void useLibrary.getState().reloadMeta();
    }, 400);
  });
  await onEvent<string>("gv://backup-failed", () => toast.warning(t("backups.autoFailed")));
  // Tray menu and background update checks.
  await onEvent<string>("gv://navigate", (page) => {
    if (page === "library" || page === "statistics") useNav.getState().navigate(page);
  });
  await onEvent("gv://check-update", () => void useUpdate.getState().check(false));
  await onEvent<UpdateInfo>("gv://update-available", (info) =>
    useUpdate.setState({ available: info, lastResult: "available", dismissed: false }),
  );
  await onEvent<string>("gv://update-installing", () =>
    useUpdate.setState({ installing: true, progress: { downloaded: 0, total: null } }),
  );
  await onEvent<UpdateProgress>("gv://update-progress", (p) => useUpdate.setState({ progress: p }));
  await onEvent("gv://update-failed", (error) => useUpdate.setState({ installing: false, progress: null, error }));
  try {
    const o = await api.backupsOverview();
    if (o.lastRestore?.ok) toast.success(t("backups.restored"));
    else if (o.lastRestore) toast.error(t("backups.restoreFailed"));
  } catch {
    /* backups are optional */
  }
}

/** Restores the last page; a remembered game that no longer exists falls back to the library. */
async function restorePage(last: PageState) {
  if (last.page === "game") {
    if (last.gameId == null) return useNav.getState().restore({ page: "library" });
    try {
      await data.getGame(last.gameId);
      useNav.getState().restore(last);
    } catch {
      useNav.getState().restore({ page: "library" });
    }
    return;
  }
  useNav.getState().restore(last);
}

/** Applies theme, accent color, motion and language to <html>. */
function useAppearance() {
  const theme = useSettings((s) => s.values.theme);
  const accent = useSettings((s) => s.values.accentColor);
  const reduced = useSettings((s) => s.values.reducedMotion);
  const lang = useSettings((s) => s.values.language);

  useEffect(() => {
    const root = document.documentElement;
    const media = window.matchMedia("(prefers-color-scheme: light)");
    const apply = () => {
      root.dataset.theme = theme === "system" ? (media.matches ? "light" : "dark") : theme;
    };
    apply();
    media.addEventListener("change", apply);
    return () => media.removeEventListener("change", apply);
  }, [theme]);

  useEffect(() => {
    document.documentElement.style.setProperty("--gv-accent", accent);
  }, [accent]);

  useEffect(() => {
    document.documentElement.dataset.reducedMotion = String(reduced);
  }, [reduced]);
  const scale = useSettings((s) => s.values.uiScale);
  useEffect(() => {
    // Scales the whole interface (text, icons, spacing) like browser zoom.
    (document.documentElement.style as CSSStyleDeclaration & { zoom: string }).zoom = scale && scale !== 100 ? String(scale / 100) : "";
  }, [scale]);
  const density = useSettings((s) => s.values.uiDensity);
  useEffect(() => {
    document.documentElement.dataset.density = density;
  }, [density]);
  const colors = useSettings((s) => s.values.uiColors);
  useEffect(() => applyColors(colors), [colors]);
  const corners = useSettings((s) => s.values.uiCorners);
  const tint = useSettings((s) => s.values.uiTint);
  const glass = useSettings((s) => s.values.uiGlass);
  const bg = useSettings((s) => s.values.uiBackground);
  const dim = useSettings((s) => s.values.uiBackgroundDim);
  useEffect(() => {
    const d = document.documentElement.dataset;
    d.corners = corners ?? "round";
    d.tint = String(Boolean(tint));
    d.glass = String(Boolean(glass));
    d.bg = String(Boolean(bg));
    document.documentElement.style.setProperty("--gv-bg-dim", String((dim ?? 60) / 100));
  }, [corners, tint, glass, bg, dim]);

  useEffect(() => {
    if (lang) document.documentElement.lang = lang;
  }, [lang]);
}

/** Own background picture behind the whole app (Settings → Appearance). */
function Backdrop() {
  const bg = useSettings((s) => s.values.uiBackground);
  const blur = useSettings((s) => s.values.uiBackgroundBlur);
  const url = fileUrl(bg);
  if (!url) return null;
  return <div aria-hidden className="gv-backdrop" data-blur={String(blur)} style={{ backgroundImage: `url("${url.replace(/"/g, "%22")}")` }} />;
}

function Shell() {
  const t = useT();
  const current = useNav((s) => s.current);
  const demo = useSettings((s) => s.values.demoMode);
  const setupCompleted = useSettings((s) => s.values.setupCompleted);
  const setSetting = useSettings((s) => s.set);
  const update = useUpdate();
  const scroller = useRef<HTMLDivElement>(null);
  const pageKey = `${current.page}:${current.gameId ?? ""}`;

  // Data changes when demo mode is switched.
  useEffect(() => {
    useLibrary.getState().bump();
    void useNotifications.getState().reload();
  }, [demo]);

  useEffect(() => {
    scroller.current?.scrollTo({ top: 0 });
  }, [pageKey]);

  // Block the browser's own context menu outside of text fields (desktop feel).
  useEffect(() => {
    const onCtx = (e: MouseEvent) => {
      const el = e.target as HTMLElement;
      if (!el.closest("input, textarea, [data-selectable]")) e.preventDefault();
    };
    window.addEventListener("contextmenu", onCtx);
    return () => window.removeEventListener("contextmenu", onCtx);
  }, []);

  let page;
  switch (current.page) {
    case "home": page = <HomePage />; break;
    case "library": page = <LibraryPage />; break;
    case "settings": page = <SettingsPage />; break;
    case "statistics": page = <StatisticsPage />; break;
    case "achievements": page = <AchievementsPage />; break;
    case "gallery": page = <GalleryPage />; break;
    case "mods": page = <ModsPage />; break;
    case "minecraft": page = <MinecraftPage />; break;
    case "backups": page = <BackupsPage />; break;
    case "hardware": page = <HardwarePage />; break;
    case "storage": page = <StoragePage />; break;
    case "guardian": page = <GuardianPage />; break;
    case "automation": page = <AutomationPage />; break;
    case "downloads": page = <DownloadsPage />; break;
    case "remote": page = <RemotePage />; break;
    case "mirror": page = <MirrorPage />; break;
    case "game": page = current.gameId != null ? <GameDetailsPage gameId={current.gameId} /> : <LibraryPage />; break;
    default: page = <ComingSoonPage page={current.page} />;
  }

  return (
    <div className="flex h-full bg-bg text-fg">
      <Backdrop />
      <Sidebar />
      <div className="flex min-w-0 flex-1 flex-col">
        <TopBar />
        {demo && (
          <div className="flex items-center gap-3 border-b border-warning/25 bg-warning/10 px-6 py-2 text-[13px] text-warning">
            <FlaskConical className="size-4 shrink-0" />
            <span className="flex-1">{t("demo.banner")}</span>
            <button type="button" onClick={() => setSetting("demoMode", false).catch(toast.error)} className="font-medium underline-offset-2 hover:underline">
              {t("demo.leave")}
            </button>
          </div>
        )}
        {update.available && !update.dismissed && (
          <div className="flex items-center gap-3 border-b border-accent/25 bg-accent/10 px-6 py-2 text-[13px]">
            <Download className="size-4 shrink-0 text-accent" />
            <span className="flex-1">
              {update.installing
                ? update.progress?.total
                  ? t("update.downloading", { percent: Math.round((update.progress.downloaded / update.progress.total) * 100) })
                  : t("update.installing")
                : t("update.banner", { version: update.available.version })}
            </span>
            {!update.installing && (
              <>
                <button type="button" onClick={update.dismiss} className="text-fg-2 hover:text-fg">
                  {t("update.later")}
                </button>
                <button type="button" onClick={() => void update.install()} className="font-medium text-accent-2 hover:underline">
                  {t("update.install")}
                </button>
              </>
            )}
          </div>
        )}
        {!hasBackend && (
          <div className="border-b border-info/25 bg-info/10 px-6 py-1.5 text-xs text-info">
            {t("app.browserPreview")} – {t("app.browserPreviewHint")}
          </div>
        )}
        <main ref={scroller} className="min-h-0 flex-1 overflow-y-auto">
          <div key={pageKey} className={current.page === "library" || current.page === "mirror" ? "gv-page h-full px-8 py-7" : "gv-page px-8 py-7"}>
            <Suspense fallback={null}>{page}</Suspense>
          </div>
        </main>
      </div>
      <MenuHost />
      <DialogHost />
      <RemoteHost />
      {!setupCompleted && !demo && <SetupWizard />}
      <Toasts />
    </div>
  );
}

function Splash() {
  return (
    <div className="flex h-full items-center justify-center bg-bg">
      <img src={logo} alt="GAMEVAULT" className="size-14 animate-pulse rounded-2xl" />
    </div>
  );
}

function StartupError({ info, technical }: { info: AppInfo | null; technical: string }) {
  const t = useT();
  return (
    <div data-tauri-drag-region className="flex h-full items-center justify-center bg-bg p-10 text-fg">
      <div className="max-w-lg rounded-2xl border border-line bg-card p-8">
        <AlertOctagon className="size-8 text-danger" />
        <h1 className="mt-4 text-xl font-bold">{t("errors.startupTitle")}</h1>
        <p className="mt-2 text-sm leading-relaxed text-fg-2">
          {info?.startupError ? t(`errors.${info.startupError.code}` as never) : t("errors.generic")} {t("errors.startupText")}
        </p>
        <details className="mt-5 rounded-lg border border-line bg-bg-2 p-3 text-xs">
          <summary className="cursor-pointer text-muted">{t("errors.technical")}</summary>
          <pre className="mt-2 font-mono break-words whitespace-pre-wrap text-fg-2" data-selectable>
            {technical}
          </pre>
        </details>
        {hasBackend && (
          <Button className="mt-5" icon={<FolderOpen className="size-4" />} onClick={() => api.openAppFolder("logs").catch(() => undefined)}>
            {t("settings.logDir")}
          </Button>
        )}
        <StartupRestore />
      </div>
    </div>
  );
}

/** When the database cannot be opened, offer the vault backups. */
function StartupRestore() {
  const t = useT();
  const { overview, reload } = useBackups();
  if (!overview || overview.backups.length === 0) return null;
  return (
    <div className="mt-6 border-t border-line pt-5">
      <p className="text-sm font-medium">{t("backups.startupTitle")}</p>
      <p className="mt-1 mb-3 text-xs text-muted">{t("backups.startupText")}</p>
      <BackupList overview={overview} onChanged={reload} compact />
    </div>
  );
}
