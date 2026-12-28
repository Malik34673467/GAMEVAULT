import { useEffect, useRef, useState } from "react";
import { Bell, CheckCheck, ChevronLeft, ChevronRight, Copy, Loader2, Minus, Square, Trash2, X } from "lucide-react";
import { getCurrentWindow } from "@tauri-apps/api/window";
import { useLanguage, useT, type TKey } from "../../i18n";
import { hasBackend, onEvent } from "../../lib/api";
import { data } from "../../lib/data";
import { cn, formatRelative } from "../../lib/format";
import { useLibrary } from "../../stores/library";
import { openMods } from "../../stores/modsPage";
import { useNav } from "../../stores/nav";
import { useNotifications } from "../../stores/notifications";
import { useSettings } from "../../stores/settings";
import { IconButton } from "../ui/Button";
import { GlobalSearch } from "./GlobalSearch";
import { useSlotImage } from "../../lib/look";
import type { AppNotification, JobProgress } from "../../types/api";

function Breadcrumb() {
  const t = useT();
  const current = useNav((s) => s.current);
  const history = useNav((s) => s.history);
  const back = useNav((s) => s.back);
  const navigate = useNav((s) => s.navigate);
  const [gameTitle, setGameTitle] = useState<string | null>(null);
  const version = useLibrary((s) => s.version);

  useEffect(() => {
    if (current.page !== "game" || current.gameId == null) {
      setGameTitle(null);
      return;
    }
    let alive = true;
    data
      .getGame(current.gameId)
      .then((g) => alive && setGameTitle(g.title))
      .catch(() => alive && setGameTitle(null));
    return () => {
      alive = false;
    };
  }, [current, version]);

  return (
    <div className="flex min-w-0 items-center gap-1.5">
      <IconButton label={t("nav.back")} size="sm" onClick={back} disabled={history.length === 0}>
        <ChevronLeft className="size-4.5" />
      </IconButton>
      {current.page === "game" ? (
        <div className="flex min-w-0 items-center gap-1.5 text-sm">
          <button type="button" onClick={() => navigate("library")} className="text-fg-2 hover:text-fg">
            {t("nav.library")}
          </button>
          <ChevronRight className="size-3.5 shrink-0 text-muted" />
          <span className="truncate font-semibold">{gameTitle ?? "…"}</span>
        </div>
      ) : (
        <h1 className="truncate text-sm font-semibold">{t(`nav.${current.page}` as TKey)}</h1>
      )}
    </div>
  );
}

function notificationText(n: AppNotification, t: ReturnType<typeof useT>): string {
  const params = Object.fromEntries(Object.entries(n.params).map(([k, v]) => [k, String(v)]));
  const key = `notifications.kinds.${n.kind}` as TKey;
  const text = t(key, params);
  return text === key ? t("notifications.kinds.unknown") : text;
}

function NotificationBell() {
  const t = useT();
  const lang = useLanguage();
  const { items, reload, markAllRead, remove, clearAll } = useNotifications();
  const [open, setOpen] = useState(false);
  const box = useRef<HTMLDivElement>(null);
  const navigate = useNav((s) => s.navigate);
  const unread = items.filter((n) => !n.isRead).length;

  useEffect(() => {
    if (!open) return;
    const onDown = (e: MouseEvent) => !box.current?.contains(e.target as Node) && setOpen(false);
    const onKey = (e: KeyboardEvent) => e.key === "Escape" && setOpen(false);
    window.addEventListener("mousedown", onDown);
    window.addEventListener("keydown", onKey);
    return () => {
      window.removeEventListener("mousedown", onDown);
      window.removeEventListener("keydown", onKey);
    };
  }, [open]);

  return (
    <div ref={box} className="relative">
      <IconButton
        label={t("notifications.title")}
        active={open}
        onClick={() => {
          if (!open) void reload();
          setOpen(!open);
        }}
      >
        <Bell className="size-[18px]" />
        {unread > 0 && (
          <span className="absolute top-1.5 right-1.5 flex min-w-4 items-center justify-center rounded-full bg-accent px-1 text-[10px] leading-4 font-semibold text-accent-fg">
            {unread > 9 ? "9+" : unread}
          </span>
        )}
      </IconButton>
      {open && (
        <div className="gv-pop-in absolute top-11 right-0 z-40 w-[380px] overflow-hidden rounded-xl border border-line bg-elevated shadow-gv">
          <div className="flex items-center justify-between border-b border-line px-4 py-3">
            <span className="text-sm font-semibold">{t("notifications.title")}</span>
            <div className="flex gap-0.5">
              <IconButton size="sm" label={t("notifications.markAllRead")} onClick={() => void markAllRead()} disabled={unread === 0}>
                <CheckCheck className="size-4" />
              </IconButton>
              <IconButton size="sm" label={t("notifications.clearAll")} onClick={() => void clearAll()} disabled={items.length === 0}>
                <Trash2 className="size-4" />
              </IconButton>
            </div>
          </div>
          <div className="max-h-96 overflow-y-auto p-1.5">
            {items.length === 0 ? (
              <p className="px-3 py-8 text-center text-[13px] text-muted">{t("notifications.empty")}</p>
            ) : (
              items.map((n) => (
                <div key={n.id} className="group flex items-start gap-3 rounded-lg px-3 py-2.5 hover:bg-card">
                  <span className={cn("mt-1.5 size-2 shrink-0 rounded-full", n.isRead ? "bg-transparent" : "bg-accent")} />
                  <button
                    type="button"
                    className="min-w-0 flex-1 text-left"
                    onClick={() => {
                      const gameId = Number(n.params.gameId);
                      if (n.kind === "game_added" && Number.isFinite(gameId)) {
                        navigate("game", gameId);
                        setOpen(false);
                      }
                      if (n.kind === "mods_found" && Number.isFinite(gameId)) {
                        openMods(gameId);
                        setOpen(false);
                      }
                    }}
                  >
                    <p className="text-[13px] leading-snug">{notificationText(n, t)}</p>
                    <p className="mt-0.5 text-[11px] text-muted">{formatRelative(n.createdAt, lang)}</p>
                  </button>
                  <button
                    type="button"
                    onClick={() => void remove(n.id)}
                    aria-label={t("notifications.remove")}
                    className="text-muted opacity-0 group-hover:opacity-100 hover:text-fg focus:opacity-100"
                  >
                    <X className="size-3.5" />
                  </button>
                </div>
              ))
            )}
          </div>
        </div>
      )}
    </div>
  );
}

function Profile() {
  const name = useSettings((s) => s.values.profileName);
  const navigate = useNav((s) => s.navigate);
  return (
    <button
      type="button"
      onClick={() => navigate("settings")}
      title={name}
      className="flex items-center gap-2 rounded-lg py-1 pr-2.5 pl-1 hover:bg-elevated"
    >
      <span className="flex size-7 items-center justify-center rounded-full bg-gradient-to-br from-accent-2 to-accent text-xs font-semibold text-accent-fg">
        {name.trim().charAt(0).toUpperCase() || "?"}
      </span>
      <span className="max-w-28 truncate text-[13px] font-medium text-fg-2">{name}</span>
    </button>
  );
}

function WindowControls() {
  const t = useT();
  const [maximized, setMaximized] = useState(false);
  useEffect(() => {
    if (!hasBackend) return;
    const win = getCurrentWindow();
    void win.isMaximized().then(setMaximized);
    const unlisten = win.onResized(() => void win.isMaximized().then(setMaximized));
    return () => void unlisten.then((f) => f());
  }, []);
  if (!hasBackend) return null;
  const win = getCurrentWindow();
  const btn = "flex h-full w-12 items-center justify-center text-fg-2 transition-colors hover:bg-elevated hover:text-fg";
  return (
    <div className="-mr-4 ml-2 flex h-full self-stretch">
      <button type="button" className={btn} aria-label={t("window.minimize")} title={t("window.minimize")} onClick={() => void win.minimize()}>
        <Minus className="size-4" />
      </button>
      <button type="button" className={btn} aria-label={t("window.maximize")} title={t("window.maximize")} onClick={() => void win.toggleMaximize()}>
        {maximized ? <Copy className="size-3.5 -scale-x-100" /> : <Square className="size-3.5" />}
      </button>
      <button
        type="button"
        className={cn(btn, "hover:bg-[#e81123] hover:text-white")}
        aria-label={t("window.close")}
        title={t("window.close")}
        onClick={() => void win.close()}
      >
        <X className="size-4.5" />
      </button>
    </div>
  );
}

/** Small hint while artwork/metadata or achievements load in the background. */
function JobIndicator() {
  const t = useT();
  const [job, setJob] = useState<JobProgress | null>(null);
  useEffect(() => {
    let stop: (() => void) | undefined;
    void onEvent<JobProgress>("gv://job", (p) => setJob(p.running && p.total > 0 ? p : null)).then((s) => (stop = s));
    return () => stop?.();
  }, []);
  if (!job) return null;
  return (
    <span className="mr-2 hidden items-center gap-1.5 rounded-full border border-line bg-card px-2.5 py-1 text-[11px] text-fg-2 lg:inline-flex">
      <Loader2 className="size-3 animate-spin text-accent" />
      {t(job.job === "enrich" ? "jobs.enrich" : "jobs.achievements", { done: job.done, total: job.total })}
    </span>
  );
}

export function TopBar() {
  const picture = useSlotImage("topbar");
  return (
    <header data-tauri-drag-region className="flex h-16 shrink-0 items-center gap-4 border-b border-line px-4" style={picture}>
      <div className="w-64 min-w-0 shrink-0">
        <Breadcrumb />
      </div>
      <div data-tauri-drag-region className="flex flex-1 justify-center">
        <GlobalSearch />
      </div>
      <div className="flex items-center gap-1.5">
        <JobIndicator />
        <NotificationBell />
        <Profile />
        <WindowControls />
      </div>
    </header>
  );
}
