import { useCallback, useEffect, useRef, useState } from "react";
import Matter from "matter-js";
import { useT } from "../../i18n";
import { data } from "../../lib/data";
import { motionReduced } from "../../lib/vault";
import { uiZoom } from "../../lib/zoom";
import type { GameSummary } from "../../types/api";
import { GameCover } from "../games/GameCover";
import { Button } from "../ui/Button";

interface Piece {
  game: GameSummary;
  /** Where it hung (middle), without the zoom of the interface. */
  x: number;
  y: number;
  w: number;
  /** The card it belongs to; null = falls in from above. */
  card: HTMLElement | null;
}

const MOST = 36;
const LEAST = 10;

/** The covers on the page come off the wall, pile up and can be thrown around. */
export function Gravity({ onClose }: { onClose: () => void }) {
  const t = useT();
  const root = useRef<HTMLDivElement>(null);
  const els = useRef<Array<HTMLDivElement | null>>([]);
  const [pieces, setPieces] = useState<Piece[] | null>(null);
  const tidyRef = useRef<() => void>(onClose);
  const tidy = useCallback(() => tidyRef.current(), []);

  // What is hanging on the page right now?
  useEffect(() => {
    let alive = true;
    const z = uiZoom();
    void data
      .queryGames({ sort: "playtime", sortDir: "desc" })
      .then((games) => {
        if (!alive) return;
        const known = new Map(games.map((g) => [g.id, g]));
        const seen = new Set<number>();
        const list: Piece[] = [];
        for (const card of document.querySelectorAll<HTMLElement>("main [data-game]")) {
          const game = known.get(Number(card.dataset.game));
          const r = (card.querySelector(".gv-card-hover") ?? card).getBoundingClientRect();
          const shape = r.height / Math.max(1, r.width);
          if (!game || seen.has(game.id) || list.length >= MOST || r.width < 40 || shape < 1.2 || r.bottom < 40 || r.top > innerHeight) continue;
          seen.add(game.id);
          list.push({ game, card, x: (r.left + r.width / 2) / z, y: (r.top + r.height / 2) / z, w: r.width / z });
        }
        const width = list[0]?.w ?? 110;
        for (const game of games) {
          if (list.length >= LEAST) break;
          if (seen.has(game.id)) continue;
          list.push({ game, card: null, x: (0.15 + Math.random() * 0.7) * (innerWidth / z), y: -200 - list.length * 90, w: Math.min(width, 140) });
        }
        if (list.length === 0) onClose();
        else setPieces(list);
      })
      .catch(onClose);
    return () => {
      alive = false;
    };
  }, [onClose]);

  useEffect(() => {
    const host = root.current;
    if (!pieces || !host) return;
    if (motionReduced()) {
      const id = setTimeout(onClose, 6000);
      tidyRef.current = onClose;
      return () => clearTimeout(id);
    }
    const z = uiZoom();
    const W = innerWidth / z;
    const H = innerHeight / z;
    for (const p of pieces) if (p.card) p.card.style.visibility = "hidden";

    const { Engine, Bodies, Body, Composite, Mouse, MouseConstraint } = Matter;
    const engine = Engine.create({ enableSleeping: true });
    engine.gravity.y = 1.15;
    const wall = { isStatic: true, friction: 0.9 };
    Composite.add(engine.world, [
      Bodies.rectangle(W / 2, H + 60, W * 3, 120, wall),
      Bodies.rectangle(-60, H / 2 - 1000, 120, H * 2 + 4000, wall),
      Bodies.rectangle(W + 60, H / 2 - 1000, 120, H * 2 + 4000, wall),
    ]);
    const bodies = pieces.map((p) => {
      const b = Bodies.rectangle(p.x, p.y, p.w, p.w * 1.5, { chamfer: { radius: 10 }, friction: 0.55, frictionAir: 0.008, restitution: 0.22, density: 0.0012 });
      Body.setAngularVelocity(b, (Math.random() - 0.5) * 0.09);
      return b;
    });
    Composite.add(engine.world, bodies);
    const mouse = Mouse.create(host);
    Mouse.setScale(mouse, { x: 1 / z, y: 1 / z });
    Composite.add(engine.world, MouseConstraint.create(engine, { mouse, constraint: { stiffness: 0.14, damping: 0.1 } }));

    const place = (i: number, x: number, y: number, a: number) => {
      const el = els.current[i];
      const p = pieces[i]!;
      if (el) el.style.transform = `translate(${x - p.w / 2}px, ${y - p.w * 0.75}px) rotate(${a}rad)`;
    };
    bodies.forEach((b, i) => place(i, b.position.x, b.position.y, b.angle));
    let raf = 0;
    let last = performance.now();
    let rest = 0;
    const frame = (now: number) => {
      // Always the same small steps, no matter how many Hz the monitor has.
      rest = Math.min(50, rest + now - last);
      last = now;
      while (rest >= 1000 / 120) {
        Engine.update(engine, 1000 / 120);
        rest -= 1000 / 120;
      }
      bodies.forEach((b, i) => !b.isSleeping && place(i, b.position.x, b.position.y, b.angle));
      raf = requestAnimationFrame(frame);
    };
    raf = requestAnimationFrame(frame);

    let timer: ReturnType<typeof setTimeout> | undefined;
    tidyRef.current = () => {
      if (timer) return;
      cancelAnimationFrame(raf);
      host.style.pointerEvents = "none";
      pieces.forEach((p, i) => {
        const el = els.current[i];
        if (!el) return;
        el.style.transition = "transform 480ms cubic-bezier(0.3, 0.8, 0.3, 1)";
        // A turn of 350° back to 0° would spin wildly: the short way round.
        const a = bodies[i]!.angle;
        place(i, p.x, p.card ? p.y : -300, Math.round(a / (2 * Math.PI)) * 2 * Math.PI);
      });
      timer = setTimeout(onClose, 500);
    };
    return () => {
      cancelAnimationFrame(raf);
      clearTimeout(timer);
      Engine.clear(engine);
      Mouse.clearSourceEvents(mouse);
      for (const p of pieces) if (p.card) p.card.style.visibility = "";
    };
  }, [pieces, onClose]);

  useEffect(() => {
    const onKey = (e: KeyboardEvent) => {
      if (e.key !== "Escape") return;
      e.preventDefault();
      e.stopPropagation();
      tidy();
    };
    addEventListener("keydown", onKey, true);
    addEventListener("resize", tidy);
    return () => {
      removeEventListener("keydown", onKey, true);
      removeEventListener("resize", tidy);
    };
  }, [tidy]);

  if (!pieces) return null;
  const calm = motionReduced();
  return (
    <div ref={root} className="fixed inset-0 z-[96] cursor-grab touch-none overflow-hidden select-none active:cursor-grabbing">
      {!calm &&
        pieces.map((p, i) => (
          <div
            key={p.game.id}
            ref={(el) => {
              els.current[i] = el;
            }}
            className="absolute top-0 left-0 shadow-lg will-change-transform"
            style={{ width: p.w }}
          >
            <GameCover title={p.game.title} path={p.game.coverPath} banner={p.game.bannerPath} className="ring-1 ring-white/10" />
          </div>
        ))}
      <div className="absolute top-20 left-1/2 flex -translate-x-1/2 items-center gap-3 rounded-xl border border-line bg-card py-2 pr-2 pl-4 text-sm shadow-xl">
        {t(calm ? "secrets.gravity.calm" : "secrets.gravity.hint")}
        <Button size="sm" onPointerDown={(e) => e.stopPropagation()} onMouseDown={(e) => e.stopPropagation()} onClick={tidy}>
          {t("secrets.gravity.tidy")}
        </Button>
      </div>
    </div>
  );
}
