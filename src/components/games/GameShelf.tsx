import { memo, useEffect, useLayoutEffect, useMemo, useRef, useState } from "react";
import { fileUrl } from "../../lib/api";
import { cn, hueFor } from "../../lib/format";
import { gameMenuItems, launchGame } from "../../lib/gameActions";
import { fillShelves, spine } from "../../lib/shelf";
import { STATUS_COLOR } from "../../lib/status";
import { useNav } from "../../stores/nav";
import { useSettings } from "../../stores/settings";
import type { CardSize, GameSummary } from "../../types/api";
import { useMenu } from "../ui/Menu";
import { GameCover } from "./GameCover";

const COVER: Record<CardSize, number> = { small: 118, medium: 146, large: 182 };

/** The library as a shelf: game boxes stand side by side and turn their cover on hover. */
export function GameShelf({ games, collectionId }: { games: GameSummary[]; collectionId?: number | null }) {
  const size = useSettings((s) => s.values.cardSize);
  const host = useRef<HTMLDivElement>(null);
  const [width, setWidth] = useState(0);
  useLayoutEffect(() => setWidth(host.current?.clientWidth ?? 0), []);
  useEffect(() => {
    const el = host.current;
    if (!el) return;
    const o = new ResizeObserver(() => setWidth(el.clientWidth));
    o.observe(el);
    return () => o.disconnect();
  }, []);
  const cover = COVER[size];
  // Room for one box that turns around, so nothing moves out of the shelf.
  const rows = useMemo(() => (width > 0 ? fillShelves(games, width - cover - 40) : []), [games, width, cover]);
  return (
    <div ref={host} className="gv-shelf pb-6" style={{ ["--w" as string]: `${cover}px`, ["--h" as string]: `${Math.round(cover * 1.5)}px` }}>
      {rows.map((row, i) => (
        <div key={i} className="gv-shelf-row">
          <div className="gv-shelf-boxes">
            {row.map((g) => (
              <Box key={g.id} game={g} collectionId={collectionId} />
            ))}
          </div>
        </div>
      ))}
    </div>
  );
}

const Box = memo(function Box({ game, collectionId }: { game: GameSummary; collectionId?: number | null }) {
  const navigate = useNav((s) => s.navigate);
  const { depth, lift } = spine(game.title);
  const hue = hueFor(game.title);
  const url = fileUrl(game.coverPath ?? game.bannerPath);
  return (
    <button
      type="button"
      data-game={game.id}
      onClick={() => navigate("game", game.id)}
      onDoubleClick={() => game.isInstalled && void launchGame(game)}
      onContextMenu={(e) => {
        e.preventDefault();
        useMenu.getState().show(e.clientX, e.clientY, gameMenuItems(game, { collectionId }));
      }}
      aria-label={game.title}
      className={cn("gv-box", !game.isInstalled && "gv-box-off")}
      style={{ ["--d" as string]: `${depth}px`, ["--cut" as string]: `${lift}px` }}
    >
      <span className="gv-box-body">
        <span
          className="gv-box-spine"
          style={{
            backgroundColor: `hsl(${hue} 34% 20%)`,
            backgroundImage: url ? `linear-gradient(90deg, rgb(0 0 0 / 0.62), rgb(0 0 0 / 0.3) 45%, rgb(0 0 0 / 0.66)), url("${url.replace(/"/g, "%22")}")` : `linear-gradient(180deg, hsl(${hue} 42% 32%), hsl(${(hue + 50) % 360} 36% 14%))`,
          }}
        >
          <span className="gv-box-title">{game.title}</span>
          <span className="gv-box-dot" style={{ background: game.completionStatus === "none" ? "rgb(255 255 255 / 0.28)" : STATUS_COLOR[game.completionStatus] }} />
        </span>
        <span className="gv-box-front">
          <GameCover title={game.title} path={game.coverPath} banner={game.bannerPath} rounded="rounded-none" className="!aspect-auto h-full" />
        </span>
      </span>
    </button>
  );
});
