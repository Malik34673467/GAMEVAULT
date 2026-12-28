import { memo } from "react";
import { ArrowDown, ArrowUp, Heart, Puzzle } from "lucide-react";
import { useLanguage, useT, type TKey } from "../../i18n";
import { cn, formatPlaytime, formatRelative } from "../../lib/format";
import { gameMenuItems, launchGame } from "../../lib/gameActions";
import { useMenu } from "../ui/Menu";
import { useNav } from "../../stores/nav";
import { useSettings } from "../../stores/settings";
import { useLibrary } from "../../stores/library";
import type { CardSize, GameSummary, SortField } from "../../types/api";
import { GameCard } from "./GameCard";
import { GameCover } from "./GameCover";

const minWidth: Record<CardSize, number> = { small: 132, medium: 168, large: 212 };

export function GameGrid({ games, collectionId }: { games: GameSummary[]; collectionId?: number | null }) {
  const size = useSettings((s) => s.values.cardSize);
  return (
    <div
      className="grid gap-x-5 gap-y-6"
      style={{
        gridTemplateColumns: `repeat(auto-fill, minmax(${minWidth[size]}px, 1fr))`,
        // Close to the real height, so the scroll bar does not jump while cards appear.
        ["--gv-card-h" as string]: `${Math.round(minWidth[size] * 1.62 + 52)}px`,
      }}
    >
      {games.map((g) => (
        <GameCard key={g.id} game={g} collectionId={collectionId} />
      ))}
    </div>
  );
}

const columns: Array<{ key: SortField | "genre"; label: TKey; className: string; sortable: boolean }> = [
  { key: "title", label: "library.columns.title", className: "flex-[3] min-w-0", sortable: true },
  { key: "platform", label: "library.columns.platform", className: "w-36", sortable: true },
  { key: "installed", label: "library.columns.status", className: "w-36", sortable: true },
  { key: "playtime", label: "library.columns.playtime", className: "w-32", sortable: true },
  { key: "lastPlayed", label: "library.columns.lastPlayed", className: "w-36", sortable: true },
  { key: "genre", label: "library.columns.genre", className: "flex-[2] min-w-0 max-xl:hidden", sortable: false },
];

export function GameList({ games, collectionId }: { games: GameSummary[]; collectionId?: number | null }) {
  const t = useT();
  const sort = useSettings((s) => s.values.librarySort);
  const setSetting = useSettings((s) => s.set);

  const onSort = (field: SortField) => {
    const dir = sort.field === field && sort.dir === "asc" ? "desc" : "asc";
    void setSetting("librarySort", { field, dir }).then(() => useLibrary.getState().reload());
  };

  return (
    <div role="table" className="overflow-hidden rounded-xl border border-line bg-bg-2/60">
      <div role="row" className="flex items-center gap-4 border-b border-line px-4 py-2.5 text-xs font-medium text-muted">
        <div className="w-9" />
        {columns.map((c) => (
          <div key={c.key} role="columnheader" className={c.className}>
            {c.sortable ? (
              <button
                type="button"
                onClick={() => onSort(c.key as SortField)}
                className={cn("inline-flex items-center gap-1 hover:text-fg", sort.field === c.key && "text-fg")}
                aria-sort={sort.field === c.key ? (sort.dir === "asc" ? "ascending" : "descending") : "none"}
              >
                {t(c.label)}
                {sort.field === c.key &&
                  (sort.dir === "asc" ? <ArrowUp className="size-3.5" /> : <ArrowDown className="size-3.5" />)}
              </button>
            ) : (
              t(c.label)
            )}
          </div>
        ))}
      </div>
      {games.map((g) => (
        <ListRow key={g.id} game={g} collectionId={collectionId} />
      ))}
    </div>
  );
}

const ListRow = memo(function ListRow({ game, collectionId }: { game: GameSummary; collectionId?: number | null }) {
  const t = useT();
  const lang = useLanguage();
  const navigate = useNav((s) => s.navigate);
  return (
    <div
      role="row"
      data-game={game.id}
      tabIndex={0}
      onClick={() => navigate("game", game.id)}
      onDoubleClick={() => game.isInstalled && void launchGame(game)}
      onKeyDown={(e) => e.key === "Enter" && navigate("game", game.id)}
      onContextMenu={(e) => {
        e.preventDefault();
        useMenu.getState().show(e.clientX, e.clientY, gameMenuItems(game, { collectionId }));
      }}
      className="flex cursor-pointer items-center gap-4 border-b border-line/60 px-4 py-2 text-[13px] transition-colors last:border-b-0 hover:bg-elevated/60 focus:bg-elevated/60 focus:outline-none"
    >
      <div className="w-9 shrink-0">
        <GameCover title={game.title} path={game.coverPath} banner={game.bannerPath} rounded="rounded-md" showTitle={false} className="text-[7px]" />
      </div>
      <div className="flex min-w-0 flex-[3] items-center gap-2 font-medium">
        <span className="truncate">{game.title}</span>
        {game.isFavorite && <Heart className="size-3.5 shrink-0 fill-[#ff6b8b] text-[#ff6b8b]" aria-label={t("status.favorite")} />}
        {game.modsActive > 0 && (
          <span title={t("status.modsActive", { n: game.modsActive })} className="shrink-0 text-accent-2">
            <Puzzle className="size-3.5" aria-label={t("status.modded")} />
          </span>
        )}
      </div>
      <div className="w-36 truncate text-fg-2">{t(`platforms.${game.platformId}`)}</div>
      <div className="w-36">
        <span className={cn("inline-flex items-center gap-1.5", game.isInstalled ? "text-fg-2" : "text-muted")}>
          <span className={cn("size-1.5 rounded-full", game.isInstalled ? "bg-success" : "bg-muted")} />
          {game.isInstalled ? t("status.installed") : t("status.notInstalled")}
        </span>
      </div>
      <div className="w-32 text-fg-2">{formatPlaytime(game.playtimeSeconds, lang)}</div>
      <div className="w-36 text-fg-2">{formatRelative(game.lastPlayedAt, lang)}</div>
      <div className="min-w-0 flex-[2] truncate text-muted max-xl:hidden">{game.genres.join(", ") || "—"}</div>
    </div>
  );
});
