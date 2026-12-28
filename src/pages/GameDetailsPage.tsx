import { lazy, Suspense, useEffect, useState, type ReactNode } from "react";
import {
  Download,
  Edit3,
  FolderOpen,
  Heart,
  ImageMinus,
  ImagePlus,
  Package,
  Layers,
  MoreHorizontal,
  Play,
  Plus,
  Puzzle,
  Star,
  Trash2,
  Wallpaper,
  X,
} from "lucide-react";
import { useLanguage, useT } from "../i18n";
import { actions } from "../lib/actions";
import { api, fileUrl, pickFile } from "../lib/api";
import { data, isDemo } from "../lib/data";
import { cn, formatBytes, formatDate, formatPlaytime, formatRelative, hueFor } from "../lib/format";
import { canInstall, installGame, launchGame, openGameFolder, toggleFavorite } from "../lib/gameActions";
import { openMenuAt, type MenuItem } from "../components/ui/Menu";
import { openDialog } from "../stores/dialogs";
import { useLibrary } from "../stores/library";
import { openMods } from "../stores/modsPage";
import { useNav } from "../stores/nav";
import { useSettings } from "../stores/settings";
import { toast } from "../stores/toast";
import type { CompletionStatus, Dlc, GameDetails, GameSummary } from "../types/api";
import { STATUSES } from "../lib/status";
import { BeatTimeCard } from "../components/games/BeatTimeCard";
import { GameSeriesRow } from "../components/games/SeriesView";
import { StatusPill } from "../components/games/StatusPill";
import { GameGallery } from "../components/games/GameGallery";
import { GameCard } from "../components/games/GameCard";
import { GameCover } from "../components/games/GameCover";
const StatsTab = lazy(() => import("../components/games/StatsTab").then((m) => ({ default: m.StatsTab })));
import { ChallengeList, GameAchievements } from "../components/insights/AchievementParts";
import { GameBadgesCard } from "../components/insights/GameBadgesCard";
import { useTracking } from "../stores/tracking";
import { Button, IconButton } from "../components/ui/Button";
import { Badge, EmptyState, Skeleton } from "../components/ui/Feedback";
import { Select, TextArea } from "../components/ui/Form";

type Tab = "overview" | "gallery" | "stats" | "achievements" | "dlcs" | "personal";

export function GameDetailsPage({ gameId }: { gameId: number }) {
  const t = useT();
  const version = useLibrary((s) => s.version);
  const demo = useSettings((s) => s.values.demoMode);
  const [game, setGame] = useState<GameDetails | null>(null);
  const [missing, setMissing] = useState(false);
  const [tab, setTab] = useState<Tab>("overview");

  useEffect(() => {
    let alive = true;
    data
      .getGame(gameId)
      .then((g) => {
        if (!alive) return;
        setGame(g);
        setMissing(false);
      })
      .catch(() => alive && setMissing(true));
    return () => {
      alive = false;
    };
  }, [gameId, version, demo]);

  if (missing) {
    return (
      <EmptyState
        icon={<X />}
        title={t("game.notFound")}
        action={<Button onClick={() => useNav.getState().navigate("library")}>{t("nav.library")}</Button>}
      />
    );
  }
  if (!game || game.id !== gameId) return <DetailsSkeleton />;

  return (
    <div className="-mx-8 -mt-7">
      <Header game={game} />
      <div className="px-8">
        <div role="tablist" className="mb-7 flex gap-6 border-b border-line">
          {(["overview", "gallery", "stats", "achievements", "dlcs", "personal"] as Tab[]).map((id) => (
            <button
              key={id}
              role="tab"
              type="button"
              aria-selected={tab === id}
              onClick={() => setTab(id)}
              className={cn(
                "relative -mb-px border-b-2 pb-3 text-sm font-medium transition-colors",
                tab === id ? "border-accent text-fg" : "border-transparent text-muted hover:text-fg",
              )}
            >
              {t(`game.tabs.${id}`)}
            </button>
          ))}
        </div>
        {tab === "overview" && <Overview game={game} onGallery={() => setTab("gallery")} />}
        {tab === "gallery" && <GameGallery gameId={game.id} />}
        {tab === "stats" && (
          <Suspense fallback={null}>
            <StatsTab game={game} onChange={setGame} />
          </Suspense>
        )}
        {tab === "achievements" && <AchievementsTab game={game} />}
        {tab === "dlcs" && <DlcTab game={game} />}
        {tab === "personal" && <Personal game={game} onChange={setGame} />}
      </div>
    </div>
  );
}

function Header({ game }: { game: GameDetails }) {
  const t = useT();
  const lang = useLanguage();
  const running = useTracking((s) => s.running[game.id]);
  const waiting = useTracking((s) => game.id in s.waiting);
  const logo = fileUrl(game.logoPath);
  const bg = fileUrl(game.backgroundPath);
  const coverBlur = !bg ? (fileUrl(game.coverPath) ?? fileUrl(game.bannerPath)) : null;
  const hue = hueFor(game.title);

  const chooseArtwork = async (kind: "cover" | "background") => {
    if (isDemo()) return toast.info(t("demo.blocked"));
    const path = await pickFile(t("game.imageFilter"), ["png", "jpg", "jpeg", "webp", "gif"]);
    if (!path) return;
    try {
      await actions.setArtwork(game.id, kind, path);
      toast.success(t("game.artworkUpdated"));
    } catch (e) {
      toast.error(e);
    }
  };

  const moreItems = (): MenuItem[] => [
    { label: t("game.changeCover"), icon: <ImagePlus />, onSelect: () => void chooseArtwork("cover") },
    { label: t("game.changeBackground"), icon: <Wallpaper />, onSelect: () => void chooseArtwork("background") },
    {
      label: t("game.resetCover"),
      icon: <ImageMinus />,
      disabled: !game.coverPath,
      onSelect: () => void actions.resetArtwork(game.id, "cover").catch(toast.error),
    },
    {
      label: t("game.resetBackground"),
      icon: <ImageMinus />,
      disabled: !game.backgroundPath,
      onSelect: () => void actions.resetArtwork(game.id, "background").catch(toast.error),
    },
    { type: "separator" },
    { label: t("game.addToCollection"), icon: <Layers />, onSelect: () => openDialog({ kind: "pickCollection", gameIds: [game.id] }) },
    { type: "separator" },
    {
      label: t("game.removeFromLibrary"),
      icon: <Trash2 />,
      danger: true,
      onSelect: () => openDialog({ kind: "removeGame", gameId: game.id, title: game.title }),
    },
  ];

  return (
    <section className="relative mb-8 overflow-hidden border-b border-line">
      <div className="absolute inset-0" style={{ background: `linear-gradient(120deg, hsl(${hue} 45% 22%), hsl(${(hue + 50) % 360} 40% 9%))` }} />
      {bg && <img src={bg} alt="" className="absolute inset-0 size-full object-cover" />}
      {coverBlur && <img src={coverBlur} alt="" className="absolute inset-0 size-full scale-125 object-cover opacity-50 blur-3xl" />}
      <div className="absolute inset-0 bg-gradient-to-t from-bg via-bg/75 to-bg/10" />

      <div className="relative flex items-end gap-8 px-8 pt-24 pb-8">
        <div className="w-48 shrink-0 shadow-2xl">
          <GameCover title={game.title} path={game.coverPath} banner={game.bannerPath} className="text-[18px] ring-1 ring-white/10" />
        </div>
        <div className="min-w-0 flex-1 pb-1">
          <div className="mb-3 flex flex-wrap items-center gap-2">
            <Badge>{t(`platforms.${game.platformId}`)}</Badge>
            <Badge tone={game.isInstalled ? "success" : "neutral"}>{game.isInstalled ? t("status.installed") : t("status.notInstalled")}</Badge>
            {game.completionStatus !== "none" && <StatusPill status={game.completionStatus} />}
            {game.modsActive > 0 && (
              <button type="button" onClick={() => openMods(game.id)} title={t("status.openMods")}>
                <Badge tone="accent" className="hover:bg-accent/20">
                  <Puzzle className="size-3" />
                  {t("status.modded")} · {game.modsActive}
                </Badge>
              </button>
            )}
            {running && (
              <Badge tone="success">
                <span className="size-1.5 animate-pulse rounded-full bg-success" />
                {t("game.runningSince", {
                  time: new Date(running.startedAtUnix * 1000).toLocaleTimeString(lang === "de" ? "de-DE" : "en-GB", { hour: "2-digit", minute: "2-digit" }),
                })}
              </Badge>
            )}
            {!running && waiting && <Badge>{t("game.waiting")}</Badge>}
          </div>
          {logo ? (
            <img src={logo} alt={game.title} className="mb-1 max-h-24 max-w-md object-contain object-left drop-shadow-lg" />
          ) : (
            <h1 className="text-[40px] leading-tight font-bold tracking-tight" data-selectable>
              {game.title}
            </h1>
          )}
          <div className="mt-2 flex flex-wrap gap-x-6 gap-y-1 text-sm text-fg-2">
            <span>
              {t("game.playtime")}: <span className="text-fg">{formatPlaytime(game.playtimeSeconds, lang)}</span>
            </span>
            <span>
              {t("game.lastPlayed")}: <span className="text-fg">{formatRelative(game.lastPlayedAt, lang)}</span>
            </span>
          </div>

          <div className="mt-6 flex flex-wrap items-center gap-2.5">
            {canInstall(game) ? (
              <Button variant="primary" size="lg" className="min-w-40" icon={<Download className="size-5" />} onClick={() => void installGame(game)}>
                {t("game.install").toUpperCase()}
              </Button>
            ) : (
            <Button
              variant="primary"
              size="lg"
              className="min-w-40"
              icon={<Play className="size-5 fill-current" />}
              disabled={(!game.launch && !game.launchUri) || !!running}
              title={!game.launch && !game.launchUri ? t("game.cannotPlayHint") : undefined}
              onClick={() => void launchGame(game)}
            >
              {running ? t("game.running").toUpperCase() : t("game.play").toUpperCase()}
            </Button>
            )}
            <IconButton
              label={game.isFavorite ? t("game.unfavorite") : t("game.favorite")}
              className="size-11 border border-line bg-elevated/70"
              aria-pressed={game.isFavorite}
              onClick={() => void toggleFavorite(game)}
            >
              <Heart className={cn("size-5", game.isFavorite && "fill-[#ff6b8b] text-[#ff6b8b]")} />
            </IconButton>
            <IconButton label={t("game.edit")} className="size-11 border border-line bg-elevated/70" onClick={() => openDialog({ kind: "editGame", gameId: game.id })}>
              <Edit3 className="size-5" />
            </IconButton>
            <IconButton
              label={t("game.openFolder")}
              className="size-11 border border-line bg-elevated/70"
              disabled={!game.installPath}
              onClick={() => void openGameFolder(game.id)}
            >
              <FolderOpen className="size-5" />
            </IconButton>
            <IconButton label={t("common.more")} className="size-11 border border-line bg-elevated/70" onClick={(e) => openMenuAt(e.currentTarget, moreItems())}>
              <MoreHorizontal className="size-5" />
            </IconButton>
            {!game.launch && !game.launchUri && <span className="ml-2 text-xs text-muted">{t("game.cannotPlay")}</span>}
          </div>
        </div>
      </div>
    </section>
  );
}

function AchievementsTab({ game }: { game: GameDetails }) {
  const [keySet, setKeySet] = useState<boolean | null>(null);
  useEffect(() => {
    if (isDemo()) return setKeySet(false);
    api.integrationsInfo().then((i) => setKeySet(i.steamApiKeySet)).catch(() => setKeySet(false));
  }, []);
  return (
    <div className="space-y-8 pb-10">
      {keySet != null && <GameAchievements game={game} apiKeySet={keySet} />}
      {game.platformId === "steam" && keySet != null && <GameBadgesCard gameId={game.id} apiKeySet={keySet} />}
      <ChallengeList gameId={game.id} />
    </div>
  );
}

function InfoRow({ label, children }: { label: string; children: ReactNode }) {
  return (
    <div className="grid grid-cols-[150px_1fr] gap-4 py-2.5 text-[13px]">
      <dt className="text-muted">{label}</dt>
      <dd className="min-w-0 break-words text-fg" data-selectable>
        {children}
      </dd>
    </div>
  );
}

function DlcTab({ game }: { game: GameDetails }) {
  const t = useT();
  const [list, setList] = useState<Dlc[] | null>(null);
  const [filter, setFilter] = useState<"all" | "have" | "missing">("all");
  useEffect(() => {
    api.dlcsForGame(game.id).then(setList).catch(() => setList([]));
  }, [game.id]);
  if (list == null) return <Skeleton className="h-40 w-full" />;
  if (list.length === 0) {
    return (
      <div className="pb-10">
        <EmptyState icon={<Package />} title={t("dlc.noneTitle")} text={game.platformId === "steam" || game.platformId === "epic" ? t("dlc.none") : t("dlc.unsupported")} />
      </div>
    );
  }
  const have = (d: Dlc) => d.installed || d.owned === true;
  const shown = list.filter((d) => (filter === "all" ? true : filter === "have" ? have(d) : !have(d)));
  return (
    <div className="space-y-4 pb-10">
      <div className="flex flex-wrap items-center gap-3">
        <p className="text-sm text-fg-2">{t("dlc.summary", { have: list.filter(have).length, total: list.length })}</p>
        <div className="ml-auto flex gap-1 rounded-lg border border-line bg-bg-2 p-0.5">
          {(["all", "have", "missing"] as const).map((f) => (
            <button
              key={f}
              type="button"
              onClick={() => setFilter(f)}
              className={cn("rounded-md px-3 py-1 text-xs", filter === f ? "bg-elevated text-fg" : "text-muted hover:text-fg")}
            >
              {t(`dlc.filter.${f}`)}
            </button>
          ))}
        </div>
      </div>
      <ul className="divide-y divide-line/70 rounded-xl border border-line bg-card">
        {shown.map((d) => (
          <li key={d.externalId} className="flex items-center gap-3 px-4 py-2.5">
            <Package className={cn("size-4 shrink-0", have(d) ? "text-accent" : "text-muted")} />
            <span className="min-w-0 flex-1 truncate text-[13px]">{d.title}</span>
            {d.installed ? (
              <Badge tone="success">{t("dlc.installed")}</Badge>
            ) : d.owned ? (
              <Badge tone="accent">{t("dlc.owned")}</Badge>
            ) : (
              <span className="text-[11px] text-muted">{d.owned === false ? t("dlc.notOwned") : t("dlc.notInstalled")}</span>
            )}
            {game.platformId === "steam" && (
              <button type="button" className="text-[11px] text-accent-2 hover:underline" onClick={() => api.dlcOpenStore(d.externalId).catch(toast.error)}>
                {t("dlc.store")}
              </button>
            )}
          </li>
        ))}
      </ul>
      {game.platformId === "steam" && <p className="text-[11px] text-muted">{t("dlc.steamHint")}</p>}
    </div>
  );
}

/** On the Roblox app: all Roblox experiences, each with its own play button and time. */
function RobloxExperiences({ appId }: { appId: number }) {
  const t = useT();
  const version = useLibrary((s) => s.version);
  const [games, setGames] = useState<GameSummary[] | null>(null);
  useEffect(() => {
    data
      .queryGames({ platforms: ["roblox"], sort: "lastPlayed", sortDir: "desc" })
      .then((list) => setGames(list.filter((g) => g.id !== appId)))
      .catch(() => setGames([]));
  }, [version, appId]);
  const list = games ?? [];
  return (
    <section>
      <div className="mb-3 flex items-center justify-between gap-3">
        <h2 className="text-[15px] font-semibold">{t("game.robloxExperiences", { n: list.length })}</h2>
        <Button size="sm" icon={<Plus className="size-4" />} onClick={() => openDialog({ kind: "import" })}>
          {t("game.robloxAdd")}
        </Button>
      </div>
      {list.length === 0 ? (
        <p className="rounded-xl border border-dashed border-line px-5 py-6 text-sm text-muted">{t("game.robloxNone")}</p>
      ) : (
        <div className="grid grid-cols-[repeat(auto-fill,minmax(150px,1fr))] gap-4">
          {list.map((g) => (
            <GameCard key={g.id} game={g} />
          ))}
        </div>
      )}
    </section>
  );
}

function Overview({ game, onGallery }: { game: GameDetails; onGallery: () => void }) {
  const t = useT();
  const lang = useLanguage();
  const collections = useLibrary((s) => s.collections);
  const setView = useLibrary((s) => s.setView);
  const navigate = useNav((s) => s.navigate);
  const none = <span className="text-muted">—</span>;
  const mine = collections.filter((c) => game.collectionIds.includes(c.id));

  return (
    <div className="grid grid-cols-1 gap-10 pb-10 xl:grid-cols-[1fr_420px]">
      <div className="min-w-0 space-y-8">
        {game.platformId === "roblox" && game.platformGameId === "app" && <RobloxExperiences appId={game.id} />}
        <section>
          <h2 className="mb-3 text-[15px] font-semibold">{t("game.about")}</h2>
          {game.description ? (
            <p className="max-w-3xl text-sm leading-relaxed whitespace-pre-line text-fg-2" data-selectable>
              {game.description}
            </p>
          ) : (
            <p className="text-sm text-muted">{t("game.noDescription")}</p>
          )}
        </section>
        <GameGallery gameId={game.id} preview onShowAll={onGallery} />
        {game.platformId !== "roblox" && <GameSeriesRow gameId={game.id} />}
        <section>
          <h2 className="mb-3 text-[15px] font-semibold">{t("game.collectionsTitle")}</h2>
          <div className="flex flex-wrap gap-2">
            {mine.map((c) => (
              <button
                key={c.id}
                type="button"
                onClick={() => {
                  setView({ kind: "collection", id: c.id });
                  navigate("library");
                }}
                className="inline-flex items-center gap-1.5 rounded-lg border border-line bg-card px-3 py-1.5 text-[13px] hover:border-line-strong"
              >
                <Layers className="size-3.5 text-muted" /> {c.name}
              </button>
            ))}
            <button
              type="button"
              onClick={() => openDialog({ kind: "pickCollection", gameIds: [game.id] })}
              className="inline-flex items-center gap-1.5 rounded-lg border border-dashed border-line px-3 py-1.5 text-[13px] text-muted hover:border-line-strong hover:text-fg"
            >
              <Plus className="size-3.5" /> {t("game.addToCollection")}
            </button>
          </div>
        </section>
      </div>

      <div className="space-y-6">
      {game.platformId !== "roblox" && <BeatTimeCard game={game} />}
      <section className="rounded-xl border border-line bg-card px-5 py-3">
        <h2 className="pt-2 pb-1 text-[15px] font-semibold">{t("game.info")}</h2>
        <dl className="divide-y divide-line/70">
          <InfoRow label={t("game.developer")}>{game.developer ?? none}</InfoRow>
          <InfoRow label={t("game.publisher")}>{game.publisher ?? none}</InfoRow>
          <InfoRow label={t("game.releaseDate")}>{game.releaseDate ? formatDate(game.releaseDate, lang) : none}</InfoRow>
          <InfoRow label={t("game.genres")}>{game.genres.length ? game.genres.join(", ") : none}</InfoRow>
          <InfoRow label={t("game.tags")}>{game.tags.length ? game.tags.map((x) => `#${x}`).join("  ") : none}</InfoRow>
          <InfoRow label={t("game.platform")}>{t(`platforms.${game.platformId}`)}</InfoRow>
          <InfoRow label={t("game.installPath")}>
            {game.installPath ? <span className="font-mono text-xs">{game.installPath}</span> : none}
          </InfoRow>
          {game.launchUri && (
            <InfoRow label={t("game.launchUri")}>
              <span className="font-mono text-xs">{game.launchUri}</span>
            </InfoRow>
          )}
          {game.launch && (
            <InfoRow label={t("game.executable")}>
              <span className="font-mono text-xs">{game.launch.executablePath}</span>
            </InfoRow>
          )}
          {game.launch?.arguments && (
            <InfoRow label={t("game.arguments")}>
              <span className="font-mono text-xs">{game.launch.arguments}</span>
            </InfoRow>
          )}
          {game.sizeBytes != null && <InfoRow label={t("game.size")}>{formatBytes(game.sizeBytes, lang)}</InfoRow>}
          <InfoRow label={t("game.playtime")}>
            {formatPlaytime(game.playtimeSeconds, lang)}
            {game.externalPlaytimeSeconds != null && (
              <span className="block text-xs text-muted">
                {t("game.playtimeSources", {
                  tracked: formatPlaytime(game.trackedSeconds, lang),
                  steam: formatPlaytime(game.externalPlaytimeSeconds, lang),
                })}
              </span>
            )}
            {game.sessionCount === 0 && game.externalPlaytimeSeconds == null && <span className="block text-xs text-muted">{t("game.notTracked")}</span>}
          </InfoRow>
          <InfoRow label={t("game.lastPlayed")}>{formatRelative(game.lastPlayedAt, lang)}</InfoRow>
          <InfoRow label={t("game.addedAt")}>{formatDate(game.addedAt, lang)}</InfoRow>
        </dl>
      </section>
      </div>
    </div>
  );
}

function Personal({ game, onChange }: { game: GameDetails; onChange: (g: GameDetails) => void }) {
  const t = useT();
  const [notes, setNotes] = useState(game.notes ?? "");
  const [tagInput, setTagInput] = useState("");
  const [savingNotes, setSavingNotes] = useState(false);

  useEffect(() => setNotes(game.notes ?? ""), [game.id, game.notes]);

  const save = async (update: Parameters<typeof actions.updatePersonal>[1]): Promise<boolean> => {
    try {
      onChange(await actions.updatePersonal(game.id, update));
      return true;
    } catch (e) {
      toast.error(e);
      return false;
    }
  };

  const addTag = () => {
    const tag = tagInput.trim();
    if (!tag) return;
    setTagInput("");
    if (game.tags.some((x) => x.toLowerCase() === tag.toLowerCase())) return;
    void save({ tags: [...game.tags, tag] });
  };

  const statuses: CompletionStatus[] = STATUSES;

  return (
    <div className="grid max-w-5xl grid-cols-1 gap-8 pb-10 lg:grid-cols-2">
      <p className="text-xs text-muted lg:col-span-2">{t("game.personalHint")}</p>

      <section className="rounded-xl border border-line bg-card p-5">
        <h3 className="mb-3 text-[13px] font-medium text-fg-2">{t("game.rating")}</h3>
        <div className="flex items-center gap-1" role="radiogroup" aria-label={t("game.rating")}>
          {Array.from({ length: 10 }, (_, i) => i + 1).map((n) => (
            <button
              key={n}
              type="button"
              role="radio"
              aria-checked={game.rating === n}
              aria-label={`${n}/10`}
              title={`${n}/10`}
              onClick={() => void save({ rating: game.rating === n ? null : n })}
              className="p-0.5"
            >
              <Star className={cn("size-5 transition-colors", game.rating != null && n <= game.rating ? "fill-warning text-warning" : "text-line-strong hover:text-muted")} />
            </button>
          ))}
          <span className="ml-3 text-sm text-fg-2">{game.rating != null ? `${game.rating}/10` : t("game.noRating")}</span>
        </div>

        <h3 className="mt-6 mb-2 text-[13px] font-medium text-fg-2">{t("game.completionStatus")}</h3>
        <Select value={game.completionStatus} onChange={(e) => void save({ completionStatus: e.target.value as CompletionStatus })} className="w-64">
          {statuses.map((s) => (
            <option key={s} value={s}>
              {t(`completion.${s}`)}
            </option>
          ))}
        </Select>

        <h3 className="mt-6 mb-2 text-[13px] font-medium text-fg-2">{t("game.tags")}</h3>
        <div className="flex flex-wrap items-center gap-1.5">
          {game.tags.map((tag) => (
            <span key={tag} className="inline-flex items-center gap-1 rounded-lg border border-line bg-elevated py-0.5 pr-1 pl-2.5 text-xs">
              #{tag}
              <button
                type="button"
                aria-label={`${t("common.remove")}: ${tag}`}
                onClick={() => void save({ tags: game.tags.filter((x) => x !== tag) })}
                className="rounded p-0.5 text-muted hover:text-fg"
              >
                <X className="size-3" />
              </button>
            </span>
          ))}
          <input
            value={tagInput}
            onChange={(e) => setTagInput(e.target.value)}
            onKeyDown={(e) => {
              if (e.key === "Enter" || e.key === ",") {
                e.preventDefault();
                addTag();
              }
            }}
            onBlur={addTag}
            maxLength={40}
            placeholder={t("game.addTag")}
            className="h-7 w-36 rounded-lg border border-dashed border-line bg-transparent px-2.5 text-xs placeholder:text-muted focus:border-accent focus:outline-none"
          />
        </div>
      </section>

      <section className="flex flex-col rounded-xl border border-line bg-card p-5">
        <h3 className="mb-2 text-[13px] font-medium text-fg-2">{t("game.notes")}</h3>
        <TextArea
          value={notes}
          onChange={(e) => setNotes(e.target.value)}
          placeholder={t("game.notesPlaceholder")}
          maxLength={20000}
          className="min-h-48 flex-1"
        />
        <div className="mt-3 flex justify-end">
          <Button
            variant="primary"
            size="sm"
            loading={savingNotes}
            disabled={notes === (game.notes ?? "")}
            onClick={async () => {
              setSavingNotes(true);
              const ok = await save({ notes: notes.trim() ? notes : null });
              setSavingNotes(false);
              if (ok) toast.success(t("game.notesSaved"));
            }}
          >
            {t("common.save")}
          </Button>
        </div>
      </section>
    </div>
  );
}

function DetailsSkeleton() {
  return (
    <div className="space-y-8">
      <div className="flex items-end gap-8 pt-16">
        <Skeleton className="aspect-[2/3] w-48 rounded-xl" />
        <div className="flex-1 space-y-4">
          <Skeleton className="h-10 w-1/2" />
          <Skeleton className="h-4 w-1/3" />
          <Skeleton className="h-11 w-60" />
        </div>
      </div>
      <Skeleton className="h-64 rounded-xl" />
    </div>
  );
}
