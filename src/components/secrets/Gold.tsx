import { useEffect, useRef, useState } from "react";
import { gild, useGold } from "../../stores/secrets";
import type { GameSummary } from "../../types/api";
import "../../styles/gold.css";

const HOLD_MS = 5000;

/** Lies over the cover of a finished game (its parent is the area that is held). */
export function Gold({ game }: { game: Pick<GameSummary, "id" | "completionStatus"> }) {
  const done = game.completionStatus === "completed";
  const gold = useGold((s) => s.ids.has(game.id));
  if (!done) return null;
  return gold ? <span aria-hidden className="gold-cover" data-state="gold" /> : <Holding id={game.id} />;
}

function Holding({ id }: { id: number }) {
  const ref = useRef<HTMLSpanElement>(null);
  const [held, setHeld] = useState(false);

  useEffect(() => {
    const area = ref.current?.parentElement;
    if (!area) return;
    let timer: ReturnType<typeof setTimeout> | undefined;
    let at = { x: 0, y: 0 };
    const stop = () => {
      clearTimeout(timer);
      timer = undefined;
      setHeld(false);
    };
    const down = (e: PointerEvent) => {
      if (e.button !== 0) return;
      at = { x: e.clientX, y: e.clientY };
      setHeld(true);
      timer = setTimeout(() => {
        // Letting go afterwards must not open the game.
        const eat = (c: Event) => {
          c.preventDefault();
          c.stopPropagation();
        };
        addEventListener("click", eat, { capture: true, once: true });
        addEventListener("pointerup", () => setTimeout(() => removeEventListener("click", eat, true), 50), { once: true });
        gild(id);
      }, HOLD_MS);
    };
    const move = (e: PointerEvent) => {
      if (timer && Math.hypot(e.clientX - at.x, e.clientY - at.y) > 14) stop();
    };
    area.addEventListener("pointerdown", down);
    area.addEventListener("pointermove", move);
    area.addEventListener("pointerleave", stop);
    addEventListener("pointerup", stop);
    addEventListener("pointercancel", stop);
    return () => {
      clearTimeout(timer);
      area.removeEventListener("pointerdown", down);
      area.removeEventListener("pointermove", move);
      area.removeEventListener("pointerleave", stop);
      removeEventListener("pointerup", stop);
      removeEventListener("pointercancel", stop);
    };
  }, [id]);

  return <span ref={ref} aria-hidden className="gold-cover" data-state={held ? "held" : "off"} />;
}
