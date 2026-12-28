import { useEffect, useRef, useState } from "react";
import { drawDust, dustLevel, isWiped, rememberWiped, wipe, WipeGrid } from "../../lib/dust";
import { useSettings } from "../../stores/settings";
import type { GameSummary } from "../../types/api";

/** Dust over a cover. The mouse wipes it off; clicks go through to the card. */
export function Dust({ game }: { game: GameSummary }) {
  const on = useSettings((s) => s.values.dustyCovers);
  const level = on && !isWiped(game.id) ? dustLevel(game) : 0;
  return level > 0 ? <DustCanvas id={game.id} level={level} /> : null;
}

function DustCanvas({ id, level }: { id: number; level: number }) {
  const canvas = useRef<HTMLCanvasElement>(null);
  const [clean, setClean] = useState(false);
  const [gone, setGone] = useState(false);

  useEffect(() => {
    const c = canvas.current;
    const area = c?.parentElement;
    if (!c || !area) return;
    // Large libraries: only what is on screen is drawn.
    const seen = new IntersectionObserver((entries) => {
      if (!entries.some((e) => e.isIntersecting)) return;
      seen.disconnect();
      drawDust(c, level, id);
    });
    seen.observe(c);
    const grid = new WipeGrid();
    let last: [number, number] | null = null;
    const move = (e: PointerEvent) => {
      const r = c.getBoundingClientRect();
      const at: [number, number] = [(e.clientX - r.left) / r.width, (e.clientY - r.top) / r.height];
      if (last) {
        wipe(c, last, at);
        if (grid.touch(last, at)) {
          rememberWiped(id);
          setClean(true);
          area.removeEventListener("pointermove", move);
        }
      }
      last = at;
    };
    const leave = () => (last = null);
    area.addEventListener("pointermove", move);
    area.addEventListener("pointerleave", leave);
    return () => {
      seen.disconnect();
      area.removeEventListener("pointermove", move);
      area.removeEventListener("pointerleave", leave);
    };
  }, [id, level]);

  if (gone) return null;
  return (
    <canvas
      ref={canvas}
      aria-hidden
      onTransitionEnd={() => setGone(true)}
      className="pointer-events-none absolute inset-0 size-full rounded-xl transition-opacity duration-500"
      style={{ opacity: clean ? 0 : 1 }}
    />
  );
}
