import type { ReactNode } from "react";
import {
  Pickaxe,
  Archive,
  BarChart3,
  ShieldCheck,
  Workflow,
  Download,
  Smartphone,
  Cpu,
  HardDrive,
  Home,
  Images,
  LibraryBig,
  PanelLeftClose,
  PanelLeftOpen,
  Puzzle,
  Settings as SettingsIcon,
  Trophy,
} from "lucide-react";
import { useT, type TKey } from "../../i18n";
import { cn } from "../../lib/format";
import { useLogo } from "../../lib/logo";
import { useNav } from "../../stores/nav";
import { clickCounter, openSecret } from "../../stores/secrets";
import { useSettings } from "../../stores/settings";
import { toast } from "../../stores/toast";
import type { PageName } from "../../types/api";
import { useSlotImage } from "../../lib/look";

interface NavEntry {
  page: PageName;
  label: TKey;
  icon: ReactNode;
  /** Planned for a later phase – shown, but marked. */
  soon?: boolean;
}

const main: NavEntry[] = [
  { page: "home", label: "nav.home", icon: <Home /> },
  { page: "library", label: "nav.library", icon: <LibraryBig /> },
  { page: "statistics", label: "nav.statistics", icon: <BarChart3 /> },
  { page: "achievements", label: "nav.achievements", icon: <Trophy /> },
  { page: "gallery", label: "nav.gallery", icon: <Images /> },
  { page: "mods", label: "nav.mods", icon: <Puzzle /> },
  { page: "minecraft", label: "nav.minecraft", icon: <Pickaxe /> },
  { page: "backups", label: "nav.backups", icon: <Archive /> },
];

/** "PC" group: tools for the computer itself (Phase 10). */
const pc: NavEntry[] = [
  { page: "hardware", label: "nav.hardware", icon: <Cpu /> },
  { page: "storage", label: "nav.storage", icon: <HardDrive /> },
  { page: "downloads", label: "nav.downloads", icon: <Download /> },
  { page: "remote", label: "nav.remote", icon: <Smartphone /> },
];

/** "Werkzeuge" group: Guardian and Automation (Phase 11). */
const tools: NavEntry[] = [
  { page: "guardian", label: "nav.guardian", icon: <ShieldCheck /> },
  { page: "automation", label: "nav.automation", icon: <Workflow /> },
];

const onLogo = clickCounter(7, () => openSecret("disco"));

export function Sidebar() {
  const t = useT();
  const logo = useLogo();
  const picture = useSlotImage("sidebar");
  const collapsed = useSettings((s) => s.values.sidebarCollapsed);
  const setSetting = useSettings((s) => s.set);
  const current = useNav((s) => s.current);
  const navigate = useNav((s) => s.navigate);

  const isActive = (p: PageName) => current.page === p || (p === "library" && current.page === "game");

  const item = (e: NavEntry) => (
    <button
      key={e.page}
      type="button"
      data-tour={`nav-${e.page}`}
      onClick={() => navigate(e.page)}
      title={collapsed ? t(e.label) : undefined}
      aria-current={isActive(e.page) ? "page" : undefined}
      className={cn(
        "group relative flex h-10 w-full items-center gap-3 rounded-lg px-3 text-sm font-medium transition-colors duration-150",
        isActive(e.page) ? "bg-accent/14 text-fg" : "text-fg-2 hover:bg-elevated/70 hover:text-fg",
      )}
    >
      {isActive(e.page) && <span className="absolute top-2 bottom-2 left-0 w-[3px] rounded-full bg-accent" />}
      <span className={cn("shrink-0 [&>svg]:size-[18px]", isActive(e.page) ? "text-accent" : e.soon && "opacity-70")}>{e.icon}</span>
      {!collapsed && (
        <>
          <span className={cn("truncate", e.soon && !isActive(e.page) && "text-muted")}>{t(e.label)}</span>
          {e.soon && (
            <span className="ml-auto rounded border border-line px-1.5 py-px text-[10px] font-medium tracking-wide text-muted uppercase">
              {t("nav.soon")}
            </span>
          )}
        </>
      )}
    </button>
  );

  return (
    <aside
      className="flex h-full shrink-0 flex-col border-r border-line bg-sidebar transition-[width] duration-200 ease-out"
      style={{ ...picture, width: collapsed ? "var(--gv-sidebar-w-collapsed)" : "var(--gv-sidebar-w)" }}
    >
      <div data-tauri-drag-region className={cn("flex h-16 shrink-0 items-center gap-2.5", collapsed ? "justify-center" : "px-5")}>
        <img src={logo} alt="" data-logo onClick={onLogo} className="size-8 rounded-lg" />
        {!collapsed && (
          <div className="pointer-events-none leading-none">
            <div className="text-[15px] font-bold tracking-[0.14em]">GAMEVAULT</div>
            <div className="mt-1 text-[8.5px] font-medium tracking-[0.1em] whitespace-nowrap text-muted">{t("app.tagline")}</div>
          </div>
        )}
      </div>

      <nav className="flex flex-1 flex-col gap-1 overflow-y-auto px-3 pt-3" aria-label="GAMEVAULT">
        {main.map(item)}
        {collapsed ? (
          <div className="mx-2 my-2 border-t border-line" />
        ) : (
          <p className="mt-4 mb-1 px-3 text-[10.5px] font-semibold tracking-[0.12em] text-muted uppercase">{t("nav.pcGroup")}</p>
        )}
        {pc.map(item)}
        {collapsed ? (
          <div className="mx-2 my-2 border-t border-line" />
        ) : (
          <p className="mt-4 mb-1 px-3 text-[10.5px] font-semibold tracking-[0.12em] text-muted uppercase">{t("nav.toolsGroup")}</p>
        )}
        {tools.map(item)}
      </nav>

      <div className="flex flex-col gap-1 border-t border-line p-3">
        {item({ page: "settings", label: "nav.settings", icon: <SettingsIcon /> })}
        <button
          type="button"
          onClick={() => setSetting("sidebarCollapsed", !collapsed).catch(toast.error)}
          title={collapsed ? t("nav.expand") : t("nav.collapse")}
          aria-label={collapsed ? t("nav.expand") : t("nav.collapse")}
          className="flex h-10 w-full items-center gap-3 rounded-lg px-3 text-sm text-muted hover:bg-elevated/70 hover:text-fg"
        >
          {collapsed ? <PanelLeftOpen className="size-[18px] shrink-0" /> : <PanelLeftClose className="size-[18px] shrink-0" />}
          {!collapsed && <span className="truncate">{t("nav.collapse")}</span>}
        </button>
      </div>
    </aside>
  );
}
