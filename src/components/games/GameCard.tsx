import { memo } from "react";
import { Download, Heart, Play, Puzzle } from "lucide-react";
import { useLanguage, useT } from "../../i18n";
import { formatPlaytime, cn } from "../../lib/format";
import { canInstall, gameMenuItems, installGame, launchGame, toggleFavorite } from "../../lib/gameActions";
import { useMenu } from "../ui/Menu";
import { openMods } from "../../stores/modsPage";
import { useNav } from "../../stores/nav";
import { useSettings } from "../../stores/settings";
import { useIsRunning } from "../../stores/tracking";
import type { GameSummary } from "../../types/api";
import { Gold } from "../secrets/Gold";
import { Dust } from "./Dust";
import { GameCover } from "./GameCover";
import { openStatusMenu, StatusPill } from "./StatusPill";

export const GameCard = memo(function GameCard({ game, collectionId }: { game: GameSummary; collectionId?: number | null }) {
  const t = useT();
  const lang = useLanguage();
  const navigate = useNav((s) => s.navigate);
  const showPlaytime = useSettings((s) => s.values.showPlaytimeOnCards);
  const showPlatform = useSettings((s) => s.values.showPlatformOnCards);
  const showStatus = useSettings((s) => s.values.showStatusOnCards);
  const running = useIsRunning(game.id);

  return (
    <div
      data-game={game.id}
      className="gv-cv group relative"
      onContextMenu={(e) => {
        e.preventDefault();
        useMenu.getState().show(e.clientX, e.clientY, gameMenuItems(game, { collectionId }));
      }}
    >
      <div className="gv-card-hover relative rounded-xl">
        <button
          type="button"
          onClick={() => navigate("game", game.id)}
          onDoubleClick={() => game.isInstalled && void launchGame(game)}
          className="block w-full rounded-xl text-left"
          aria-label={game.title}
        >
          <div className={cn("relative", !game.isInstalled && "opacity-60 grayscale-[35%] transition group-hover:opacity-90 group-hover:grayscale-0")}>
            <GameCover title={game.title} path={game.coverPath} banner={game.bannerPath} pillOnTop={showStatus} pillBelow={game.modsActive > 0} className="ring-1 ring-white/5" />
            <Dust game={game} />
            <Gold game={game} />
            <div className="pointer-events-none absolute inset-0 rounded-xl bg-gradient-to-t from-black/55 via-transparent to-transparent opacity-0 transition-opacity duration-200 group-hover:opacity-100" />
          </div>
        </button>

        {running && (
          <span className="on-dark absolute bottom-2.5 left-2.5 inline-flex items-center gap-1.5 rounded-full bg-black/65 px-2 py-1 text-[11px] font-medium text-white backdrop-blur-sm">
            <span className="size-1.5 animate-pulse rounded-full bg-success" />
            {t("game.running")}
          </span>
        )}
        {game.isInstalled && !running && (
          <button
            type="button"
            onClick={() => void launchGame(game)}
            title={t("game.play")}
            aria-label={`${t("game.play")}: ${game.title}`}
            className="absolute bottom-2.5 left-2.5 flex size-10 translate-y-1 items-center justify-center rounded-full bg-accent text-accent-fg opacity-0 shadow-lg transition-all duration-200 group-focus-within:translate-y-0 group-focus-within:opacity-100 group-hover:translate-y-0 group-hover:opacity-100 hover:brightness-110"
          >
            <Play className="ml-0.5 size-4.5 fill-current" />
          </button>
        )}
        {canInstall(game) && (
          <button
            type="button"
            onClick={() => void installGame(game)}
            title={t("game.install")}
            aria-label={`${t("game.install")}: ${game.title}`}
            className="absolute bottom-2.5 left-2.5 flex size-10 translate-y-1 items-center justify-center rounded-full bg-black/70 text-white opacity-0 shadow-lg backdrop-blur-sm transition-all duration-200 group-focus-within:translate-y-0 group-focus-within:opacity-100 group-hover:translate-y-0 group-hover:opacity-100 hover:bg-accent hover:text-accent-fg"
          >
            <Download className="size-4.5" />
          </button>
        )}
        {showStatus && (
          <div
            className={cn(
              "absolute top-2 left-2 transition-[opacity,max-width] duration-150",
              // The whole word is readable; it only makes room when the heart shows up.
              game.isFavorite ? "max-w-[calc(100%-3.5rem)]" : "max-w-[calc(100%-1rem)] group-hover:max-w-[calc(100%-3.5rem)]",
              game.completionStatus === "none" && "opacity-0 group-hover:opacity-100 focus-within:opacity-100",
            )}
          >
            <StatusPill
              status={game.completionStatus}
              title={game.completionStatus === "none" ? t("completion.change") : `${t(`completion.${game.completionStatus}`)} · ${t("completion.change")}`}
              onClick={(e) => openStatusMenu(e, game.id, game.completionStatus)}
            />
          </div>
        )}
        {game.modsActive > 0 && (
          <button
            type="button"
            onClick={() => openMods(game.id)}
            title={t("status.modsActive", { n: game.modsActive })}
            className="on-dark absolute right-2 bottom-2.5 inline-flex items-center gap-1 rounded-full bg-black/65 px-2 py-0.5 text-[11px] leading-4 font-medium text-white backdrop-blur-sm transition hover:bg-black/80"
          >
            <Puzzle className="size-3 text-accent-2" />
            {t("status.modded")}
          </button>
        )}
        <button
          type="button"
          onClick={() => void toggleFavorite(game)}
          title={game.isFavorite ? t("game.unfavorite") : t("game.favorite")}
          aria-label={game.isFavorite ? t("game.unfavorite") : t("game.favorite")}
          aria-pressed={game.isFavorite}
          className={cn(
            "absolute top-2 right-2 flex size-8 items-center justify-center rounded-full bg-black/45 backdrop-blur-sm transition-opacity duration-150",
            game.isFavorite ? "text-[#ff6b8b] opacity-100" : "text-white/85 opacity-0 group-hover:opacity-100 focus:opacity-100",
          )}
        >
          <Heart className={cn("size-4", game.isFavorite && "fill-current")} />
        </button>
      </div>

      <div className="mt-2.5 px-0.5">
        <p className="truncate text-[13.5px] font-medium" title={game.title}>
          {game.title}
        </p>
        {(showPlaytime || showPlatform) && (
          <p className="mt-0.5 flex items-center gap-1.5 truncate text-xs text-muted">
            {showPlatform && <span>{t(`platforms.${game.platformId}`)}</span>}
            {showPlatform && showPlaytime && <span aria-hidden>·</span>}
            {showPlaytime && <span>{formatPlaytime(game.playtimeSeconds, lang)}</span>}
            {!game.isInstalled && (
              <>
                <span aria-hidden>·</span>
                <span>{t("status.notInstalled")}</span>
              </>
            )}
          </p>
        )}
      </div>
    </div>
  );
});
