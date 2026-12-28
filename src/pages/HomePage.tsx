import { useCallback, useEffect, useRef, useState, type ReactNode } from "react";
import { ArrowRight, ChevronDown, ChevronLeft, ChevronRight, ChevronUp, Clock, Download, Gamepad2, Heart, LibraryBig, PartyPopper, Pencil, Play, Plus, SlidersHorizontal, Sparkles, Trophy, X } from "lucide-react";
import { useLanguage, useT, type TKey } from "../i18n";
import { api, fileUrl, hasBackend } from "../lib/api";
import { cn } from "../lib/format";
import { Toggle } from "../components/ui/Form";
import { Modal } from "../components/ui/Modal";
import { data } from "../lib/data";
import { formatHours, formatPlaytime, formatRelative, hueFor } from "../lib/format";
import { launchGame, toggleFavorite } from "../lib/gameActions";
import { openDialog } from "../stores/dialogs";
import { useLibrary } from "../stores/library";
import { useNav } from "../stores/nav";
import { useNotifications } from "../stores/notifications";
import { useSettings } from "../stores/settings";
import { useIsRunning } from "../stores/tracking";
import { toast } from "../stores/toast";
import { isReviewSeason, openYear, reviewYear } from "../stores/year";
import { HOME_WIDGETS, type Dashboard, type GameDetails, type GameSummary, type HomeWidget, type LibraryOverview } from "../types/api";
import { GameCard } from "../components/games/GameCard";
import { GameCover } from "../components/games/GameCover";
import { useSlotImage } from "../lib/look";
import { Button } from "../components/ui/Button";
import { EmptyState, SectionHeader, Skeleton } from "../components/ui/Feedback";

interface HomeData {
  overview: LibraryOverview;
  recentlyPlayed: GameSummary[];
  recentlyAdded: GameSummary[];
  favorites: GameSummary[];
  /** The Roblox app and its (up to) 5 most recently played experiences. */
  roblox: { app: GameSummary; recent: GameSummary[]; total: number } | null;
  featured: GameDetails | null;
}

async function loadHome(featuredId: number | null): Promise<HomeData> {
  // Roblox experiences only appear in the Roblox section, never in the other rows.
  const [overview, recentlyPlayed, recentlyAdded, favorites, robloxAll] = await Promise.all([
    data.overview(),
    data.queryGames({ sort: "lastPlayed", sortDir: "desc", limit: 12, groupRoblox: true }),
    data.queryGames({ sort: "added", sortDir: "desc", limit: 12, groupRoblox: true }),
    data.queryGames({ favoritesOnly: true, sort: "title", limit: 20, groupRoblox: true }),
    data.queryGames({ platforms: ["roblox"], sort: "lastPlayed", sortDir: "desc" }),
  ]);
  const app = robloxAll.find((g) => g.isRobloxApp);
  const experiences = robloxAll.filter((g) => !g.isRobloxApp);
  const roblox = app ? { app, recent: experiences.slice(0, 5), total: experiences.length } : null;
  const played = recentlyPlayed.filter((g) => g.lastPlayedAt);
  // Featured: user choice -> last played -> newest.
  let featured: GameDetails | null = null;
  const candidates = [featuredId, played[0]?.id, recentlyAdded[0]?.id].filter((x): x is number => x != null);
  for (const id of candidates) {
    try {
      featured = await data.getGame(id);
      break;
    } catch {
      /* chosen game was removed – fall back to the next candidate */
    }
  }
  return { overview, recentlyPlayed: played, recentlyAdded, favorites, featured, roblox };
}

export function HomePage() {
  const t = useT();
  const featuredId = useSettings((s) => s.values.featuredGameId);
  const demo = useSettings((s) => s.values.demoMode);
  const version = useLibrary((s) => s.version);
  const [home, setHome] = useState<HomeData | null>(null);
  const widgets = useSettings((s) => s.values.homeWidgets);
  const [customize, setCustomize] = useState(false);

  useEffect(() => {
    let alive = true;
    loadHome(featuredId)
      .then((d) => alive && setHome(d))
      .catch(toast.error);
    return () => {
      alive = false;
    };
  }, [featuredId, demo, version]);

  if (!home) return <HomeSkeleton />;

  if (home.overview.totalGames === 0) {
    return <Welcome />;
  }

  const widget = (w: HomeWidget): ReactNode => {
    switch (w) {
      case "featured":
        return home.featured ? <FeaturedHero game={home.featured} /> : null;
      case "overview":
        return <OverviewTiles overview={home.overview} />;
      case "continue":
        return (
          <section>
            <SectionHeader title={t("home.continuePlaying")} />
            {home.recentlyPlayed.length ? (
              <Carousel games={home.recentlyPlayed} />
            ) : (
              <p className="rounded-xl border border-dashed border-line px-5 py-6 text-sm text-muted">{t("home.continueEmpty")}</p>
            )}
          </section>
        );
      case "roblox":
        return home.roblox ? (
          <section>
            <SectionHeader
              title={t("home.roblox")}
              action={<ShowAll onClick={() => useNav.getState().navigate("game", home.roblox!.app.id)} />}
            />
            <div className="grid grid-cols-[repeat(auto-fill,160px)] gap-4">
              <GameCard game={home.roblox.app} />
              {home.roblox.recent.map((g) => (
                <GameCard key={g.id} game={g} />
              ))}
            </div>
            {home.roblox.total > home.roblox.recent.length && (
              <p className="mt-2 text-xs text-muted">{t("home.robloxMore", { n: home.roblox.total - home.roblox.recent.length })}</p>
            )}
          </section>
        ) : null;
      case "recentlyAdded":
        return (
          <section>
            <SectionHeader
              title={t("home.recentlyAdded")}
              action={<ShowAll onClick={() => { useLibrary.getState().setView({ kind: "recentlyAdded" }); useNav.getState().navigate("library"); }} />}
            />
            <Carousel games={home.recentlyAdded} />
          </section>
        );
      case "favorites":
        return (
          <section>
            <SectionHeader
              title={t("home.favorites")}
              action={home.favorites.length > 0 && <ShowAll onClick={() => { useLibrary.getState().setView({ kind: "favorites" }); useNav.getState().navigate("library"); }} />}
            />
            {home.favorites.length ? (
              <Carousel games={home.favorites} />
            ) : (
              <p className="rounded-xl border border-dashed border-line px-5 py-6 text-sm text-muted">{t("home.favoritesEmpty")}</p>
            )}
          </section>
        );
      case "activity":
        return <RecentActivity />;
      case "weekStats":
        return <WeekStats />;
    }
  };

  return (
    <div className="space-y-10">
      <HomeBanner />
      <YearBanner />
      <div className="-mb-6 flex justify-end">
        <button type="button" onClick={() => setCustomize(true)} className="inline-flex items-center gap-1.5 text-xs text-muted hover:text-fg">
          <SlidersHorizontal className="size-3.5" /> {t("home.customize")}
        </button>
      </div>
      {widgets.map((w) => (
        <div key={w}>{widget(w)}</div>
      ))}
      {widgets.length === 0 && <p className="py-16 text-center text-sm text-muted">{t("home.allHidden")}</p>}
      {customize && <CustomizeHome onClose={() => setCustomize(false)} />}
    </div>
  );
}

/** Around New Year: the year in review is ready. */
function YearBanner() {
  const t = useT();
  const year = reviewYear();
  const key = `gv.year.${year}`;
  const [hidden, setHidden] = useState(() => {
    try {
      return localStorage.getItem(key) === "0";
    } catch {
      return false;
    }
  });
  if (hidden || !isReviewSeason()) return null;
  return (
    <section className="relative flex items-center gap-5 overflow-hidden rounded-2xl border border-accent/40 bg-gradient-to-r from-accent/30 via-accent/12 to-transparent px-6 py-5">
      <PartyPopper className="size-8 shrink-0 text-accent-2" />
      <div className="min-w-0 flex-1">
        <p className="text-[17px] font-semibold">{t("year.bannerTitle", { year })}</p>
        <p className="mt-0.5 text-sm text-fg-2">{t("year.bannerText")}</p>
      </div>
      <Button variant="primary" onClick={() => openYear(year)}>
        {t("year.bannerButton")}
      </Button>
      <button
        type="button"
        aria-label={t("year.hideBanner")}
        title={t("year.hideBanner")}
        className="rounded-lg p-1.5 text-muted hover:bg-elevated hover:text-fg"
        onClick={() => {
          setHidden(true);
          try {
            localStorage.setItem(key, "0");
          } catch {
            /* only hides it until the next start then */
          }
        }}
      >
        <X className="size-4" />
      </button>
    </section>
  );
}

/** Play time of the last 7 days. */
function WeekStats() {
  const t = useT();
  const lang = useLanguage();
  const version = useLibrary((s) => s.version);
  const [d, setD] = useState<Dashboard | null>(null);
  useEffect(() => {
    if (!hasBackend) return;
    const to = new Date();
    const from = new Date(Date.now() - 6 * 86400000);
    const day = (x: Date) => `${x.getFullYear()}-${String(x.getMonth() + 1).padStart(2, "0")}-${String(x.getDate()).padStart(2, "0")}`;
    api.statsDashboard({ from: day(from), to: day(to) }).then(setD).catch(() => setD(null));
  }, [version]);
  return (
    <section className="rounded-xl border border-line bg-card p-5">
      <SectionHeader
        title={t("home.weekStats")}
        action={<ShowAll onClick={() => useNav.getState().navigate("statistics")} />}
      />
      <div className="grid grid-cols-2 gap-4 sm:grid-cols-4">
        <Stat label={t("home.weekPlaytime")} value={d ? formatPlaytime(d.playtimeSeconds, lang) : "—"} />
        <Stat label={t("home.weekSessions")} value={d ? String(d.sessionCount) : "—"} />
        <Stat label={t("home.weekDays")} value={d ? `${d.activeDays} / 7` : "—"} />
        <Stat label={t("home.weekTop")} value={d?.mostPlayed?.title ?? "—"} />
      </div>
    </section>
  );
}

function Stat({ label, value }: { label: string; value: string }) {
  return (
    <div className="min-w-0">
      <p className="text-[11.5px] text-muted">{label}</p>
      <p className="mt-0.5 truncate text-lg font-semibold tabular-nums" title={value}>
        {value}
      </p>
    </div>
  );
}

function CustomizeHome({ onClose }: { onClose: () => void }) {
  const t = useT();
  const current = useSettings((s) => s.values.homeWidgets);
  const setSetting = useSettings((s) => s.set);
  const [order, setOrder] = useState<HomeWidget[]>([...current, ...HOME_WIDGETS.filter((w) => !current.includes(w))]);
  const [shown, setShown] = useState<Set<HomeWidget>>(new Set(current));
  const move = (i: number, dir: -1 | 1) => {
    const j = i + dir;
    if (j < 0 || j >= order.length) return;
    const next = [...order];
    [next[i], next[j]] = [next[j]!, next[i]!];
    setOrder(next);
  };
  const save = () => {
    setSetting("homeWidgets", order.filter((w) => shown.has(w)))
      .then(onClose)
      .catch(toast.error);
  };
  return (
    <Modal
      open
      onClose={onClose}
      title={t("home.customize")}
      width="sm"
      footer={
        <>
          <Button variant="ghost" onClick={() => { setOrder([...HOME_WIDGETS]); setShown(new Set(["featured", "overview", "continue", "roblox", "recentlyAdded", "favorites", "activity"])); }}>
            {t("common.reset")}
          </Button>
          <Button variant="primary" onClick={save}>
            {t("common.save")}
          </Button>
        </>
      }
    >
      <ul className="space-y-1.5">
        {order.map((w, i) => (
          <li key={w} className="flex items-center gap-3 rounded-lg border border-line px-3 py-2">
            <Toggle
              label={t(`home.widgets.${w}` as TKey)}
              checked={shown.has(w)}
              onChange={(v) => {
                const next = new Set(shown);
                if (v) next.add(w);
                else next.delete(w);
                setShown(next);
              }}
            />
            <span className={cn("flex-1 text-[13px]", !shown.has(w) && "text-muted")}>{t(`home.widgets.${w}` as TKey)}</span>
            <button type="button" aria-label="↑" disabled={i === 0} onClick={() => move(i, -1)} className="rounded p-1 text-muted hover:bg-elevated disabled:opacity-30">
              <ChevronUp className="size-4" />
            </button>
            <button type="button" aria-label="↓" disabled={i === order.length - 1} onClick={() => move(i, 1)} className="rounded p-1 text-muted hover:bg-elevated disabled:opacity-30">
              <ChevronDown className="size-4" />
            </button>
          </li>
        ))}
      </ul>
    </Modal>
  );
}

function ShowAll({ onClick }: { onClick: () => void }) {
  const t = useT();
  return (
    <button type="button" onClick={onClick} className="inline-flex items-center gap-1 text-[13px] text-fg-2 hover:text-fg">
      {t("home.showAll")} <ArrowRight className="size-3.5" />
    </button>
  );
}

function Welcome() {
  const t = useT();
  const setSetting = useSettings((s) => s.set);
  return (
    <div className="relative overflow-hidden rounded-2xl border border-line bg-card px-12 py-16">
      <div className="pointer-events-none absolute -top-40 -right-24 size-[520px] rounded-full bg-accent/20 blur-[120px]" />
      <div className="relative max-w-xl">
        <span className="inline-flex items-center gap-2 rounded-full border border-accent/30 bg-accent/10 px-3 py-1 text-xs font-medium text-accent-2">
          <Sparkles className="size-3.5" /> {t("app.tagline")}
        </span>
        <h2 className="mt-5 text-4xl font-bold tracking-tight">{t("home.welcomeTitle")}</h2>
        <p className="mt-3 text-[15px] leading-relaxed text-fg-2">{t("home.welcomeText")}</p>
        <div className="mt-8 flex gap-3">
          <Button variant="primary" size="lg" icon={<Download className="size-4.5" />} onClick={() => openDialog({ kind: "import" })}>
            {t("library.importSteam")}
          </Button>
          <Button size="lg" icon={<Plus className="size-4.5" />} onClick={() => openDialog({ kind: "addGame" })}>
            {t("home.addFirstGame")}
          </Button>
          <Button size="lg" onClick={() => setSetting("demoMode", true).catch(toast.error)}>
            {t("demo.tour")}
          </Button>
        </div>
      </div>
    </div>
  );
}

function FeaturedHero({ game }: { game: GameDetails }) {
  const t = useT();
  const lang = useLanguage();
  const navigate = useNav((s) => s.navigate);
  const bg = fileUrl(game.backgroundPath) ?? fileUrl(game.coverPath);
  const running = useIsRunning(game.id);
  const hue = hueFor(game.title);

  return (
    <section className="relative overflow-hidden rounded-2xl border border-line" aria-label={t("home.featured")}>
      <div
        className="absolute inset-0"
        style={{ background: `linear-gradient(120deg, hsl(${hue} 45% 22%), hsl(${(hue + 50) % 360} 40% 10%))` }}
      />
      {bg && (
        <img
          src={bg}
          alt=""
          className={game.backgroundPath ? "absolute inset-0 size-full object-cover" : "absolute inset-0 size-full scale-125 object-cover opacity-60 blur-2xl"}
        />
      )}
      <div className="absolute inset-0 bg-gradient-to-r from-black/85 via-black/55 to-black/10" />
      <div className="relative flex items-end gap-8 p-9">
        <div className="w-40 shrink-0 shadow-2xl">
          <GameCover title={game.title} path={game.coverPath} banner={game.bannerPath} className="text-[15px] ring-1 ring-white/10" />
        </div>
        <div className="min-w-0 flex-1 pb-1 text-white">
          <span className="text-xs font-semibold tracking-[0.18em] text-white/60 uppercase">{t("home.featured")}</span>
          <h2 className="mt-2 truncate text-4xl font-bold tracking-tight">{game.title}</h2>
          <div className="mt-3 flex flex-wrap items-center gap-x-6 gap-y-1 text-sm text-white/75">
            <span className="inline-flex items-center gap-1.5">
              <Clock className="size-4" /> {t("home.totalPlaytime")}: {formatPlaytime(game.playtimeSeconds, lang)}
            </span>
            <span>
              {t("home.lastPlayed")}: {formatRelative(game.lastPlayedAt, lang)}
            </span>
            <span>{t(`platforms.${game.platformId}`)}</span>
          </div>
          <div className="mt-6 flex items-center gap-2.5">
            <Button
              variant="primary"
              size="lg"
              icon={<Play className="size-4.5 fill-current" />}
              disabled={!game.isInstalled || running}
              title={!game.isInstalled ? t("game.cannotPlayHint") : undefined}
              onClick={() => void launchGame(game)}
            >
              {running ? t("game.running") : t("home.play")}
            </Button>
            <Button size="lg" className="border-white/15 bg-white/10 text-white hover:bg-white/20" onClick={() => navigate("game", game.id)}>
              {t("home.details")}
            </Button>
            <button
              type="button"
              onClick={() => void toggleFavorite(game)}
              aria-pressed={game.isFavorite}
              aria-label={game.isFavorite ? t("game.unfavorite") : t("game.favorite")}
              title={game.isFavorite ? t("game.unfavorite") : t("game.favorite")}
              className="flex size-11 items-center justify-center rounded-lg border border-white/15 bg-white/10 hover:bg-white/20"
            >
              <Heart className={game.isFavorite ? "size-4.5 fill-[#ff6b8b] text-[#ff6b8b]" : "size-4.5"} />
            </button>
          </div>
        </div>
        <button
          type="button"
          onClick={() => openDialog({ kind: "featuredGame" })}
          className="absolute top-5 right-5 inline-flex items-center gap-1.5 rounded-lg bg-black/35 px-3 py-1.5 text-xs text-white/80 backdrop-blur hover:bg-black/55 hover:text-white"
        >
          <Pencil className="size-3.5" /> {t("home.changeFeatured")}
        </button>
      </div>
    </section>
  );
}

function OverviewTiles({ overview }: { overview: LibraryOverview }) {
  const t = useT();
  const lang = useLanguage();
  const tiles: Array<{ icon: ReactNode; label: string; value: string; sub?: string }> = [
    { icon: <LibraryBig />, label: t("home.totalGames"), value: overview.totalGames.toLocaleString(lang) },
    { icon: <Clock />, label: t("home.playtime"), value: formatHours(overview.totalPlaytimeSeconds, lang) },
    { icon: <Gamepad2 />, label: t("home.playedThisWeek"), value: overview.gamesPlayedThisWeek.toLocaleString(lang) },
    {
      icon: <Trophy />,
      label: t("home.mostPlayed"),
      value: overview.mostPlayed?.title ?? "—",
      sub: overview.mostPlayed ? formatPlaytime(overview.mostPlayed.playtimeSeconds, lang) : undefined,
    },
  ];
  return (
    <section aria-label={t("home.overview")} className="grid grid-cols-2 gap-4 xl:grid-cols-4">
      {tiles.map((tile) => (
        <div key={tile.label} className="flex items-center gap-4 rounded-xl border border-line bg-card px-5 py-4">
          <div className="flex size-10 shrink-0 items-center justify-center rounded-lg bg-accent/12 text-accent [&>svg]:size-5">{tile.icon}</div>
          <div className="min-w-0">
            <p className="text-xs text-muted">{tile.label}</p>
            <p className="truncate text-xl font-semibold tracking-tight">{tile.value}</p>
            {tile.sub && <p className="text-xs text-fg-2">{tile.sub}</p>}
          </div>
        </div>
      ))}
    </section>
  );
}

/** Horizontal row with arrow buttons (a mouse wheel only scrolls vertically). */
function Carousel({ games }: { games: GameSummary[] }) {
  const t = useT();
  const ref = useRef<HTMLDivElement>(null);
  const [edges, setEdges] = useState({ left: false, right: false });
  const update = useCallback(() => {
    const el = ref.current;
    if (!el) return;
    setEdges({ left: el.scrollLeft > 4, right: el.scrollLeft + el.clientWidth < el.scrollWidth - 4 });
  }, []);
  useEffect(() => {
    update();
    const el = ref.current;
    if (!el) return;
    const ro = new ResizeObserver(update);
    ro.observe(el);
    return () => ro.disconnect();
  }, [update, games.length]);
  const scroll = (dir: -1 | 1) => {
    const el = ref.current;
    if (el) el.scrollBy({ left: dir * Math.max(el.clientWidth * 0.8, 200), behavior: "smooth" });
  };
  return (
    <div className="group/car relative">
      <div ref={ref} onScroll={update} className="gv-no-scrollbar -mx-1 flex gap-5 overflow-x-auto scroll-smooth px-1 pb-2">
        {games.map((g) => (
          <div key={g.id} className="w-40 shrink-0">
            <GameCard game={g} />
          </div>
        ))}
      </div>
      {edges.left && (
        <button
          type="button"
          aria-label={t("home.scrollLeft")}
          onClick={() => scroll(-1)}
          className="absolute top-[38%] -left-3 grid size-9 -translate-y-1/2 place-items-center rounded-full border border-line bg-elevated/95 text-fg shadow-lg hover:bg-elevated"
        >
          <ChevronLeft className="size-5" />
        </button>
      )}
      {edges.right && (
        <button
          type="button"
          aria-label={t("home.scrollRight")}
          onClick={() => scroll(1)}
          className="absolute top-[38%] -right-3 grid size-9 -translate-y-1/2 place-items-center rounded-full border border-line bg-elevated/95 text-fg shadow-lg hover:bg-elevated"
        >
          <ChevronRight className="size-5" />
        </button>
      )}
    </div>
  );
}

function RecentActivity() {
  const t = useT();
  const lang = useLanguage();
  const items = useNotifications((s) => s.items);
  const navigate = useNav((s) => s.navigate);
  const activity = items.filter((n) => n.kind === "game_added").slice(0, 6);
  return (
    <section>
      <SectionHeader title={t("home.recentActivity")} />
      <div className="rounded-xl border border-line bg-card p-2">
        {activity.length === 0 ? (
          <EmptyState compact icon={<Sparkles />} title={t("home.activityEmpty")} />
        ) : (
          activity.map((n) => (
            <button
              key={n.id}
              type="button"
              onClick={() => navigate("game", Number(n.params.gameId))}
              className="flex w-full items-start gap-3 rounded-lg px-3 py-2.5 text-left hover:bg-elevated"
            >
              <span className="mt-0.5 flex size-7 shrink-0 items-center justify-center rounded-md bg-success/12 text-success">
                <Plus className="size-4" />
              </span>
              <span className="min-w-0">
                <span className="block text-[13px] leading-snug">
                  {t("notifications.kinds.game_added", { title: String(n.params.title ?? "") })}
                </span>
                <span className="text-[11px] text-muted">{formatRelative(n.createdAt, lang)}</span>
              </span>
            </button>
          ))
        )}
      </div>
    </section>
  );
}

function HomeSkeleton() {
  return (
    <div className="space-y-10">
      <Skeleton className="h-72 rounded-2xl" />
      <div className="grid grid-cols-4 gap-4">
        {[0, 1, 2, 3].map((i) => (
          <Skeleton key={i} className="h-20 rounded-xl" />
        ))}
      </div>
      <div className="flex gap-5">
        {[0, 1, 2, 3, 4, 5].map((i) => (
          <Skeleton key={i} className="aspect-[2/3] w-40 rounded-xl" />
        ))}
      </div>
    </div>
  );
}

/** Own picture at the top of the home page (Settings → Appearance → Own pictures). */
function HomeBanner() {
  const t = useT();
  const picture = useSlotImage("home", 25);
  const name = useSettings((s) => s.values.profileName);
  if (!picture) return null;
  return (
    <div className="relative flex h-44 items-end overflow-hidden rounded-xl border border-line p-6" style={picture}>
      <div className="absolute inset-0 bg-gradient-to-t from-[var(--gv-bg-solid)]/80 to-transparent" />
      <p className="relative text-2xl font-bold tracking-tight text-white drop-shadow">{t("home.hello", { name })}</p>
    </div>
  );
}
