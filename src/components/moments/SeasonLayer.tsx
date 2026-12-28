import { useEffect, useRef, useState } from "react";
import { seasonFor, type Season } from "../../lib/seasons";
import { createScene } from "../../lib/seasonScenes";
import { useSettings } from "../../stores/settings";
import { useMayMove } from "../../stores/windowState";

/** The season of today; looks again every quarter of an hour (midnight on New Year's Eve). */
export function useSeason(): Season | null {
  const setting = useSettings((s) => s.values.season);
  const [season, setSeason] = useState(() => seasonFor(setting));
  useEffect(() => {
    const look = () => setSeason(seasonFor(setting));
    look();
    const timer = setInterval(look, 15 * 60_000);
    return () => clearInterval(timer);
  }, [setting]);
  return season;
}

const FRAME_MS = 1000 / 40;

/**
 * Snow, fireworks or bats behind the cards. Stands still while a game runs or nobody can
 * see the window, and is not there at all with "reduce animations".
 */
export function SeasonLayer() {
  const season = useSeason();
  const reduced = useSettings((s) => s.values.reducedMotion);
  const theme = useSettings((s) => s.values.theme);
  const accent = useSettings((s) => s.values.accentColor);
  const move = useMayMove();
  const back = useRef<HTMLCanvasElement>(null);
  const front = useRef<HTMLCanvasElement>(null);

  useEffect(() => {
    const b = back.current;
    const f = front.current;
    if (!season || !b || !f || !move) return;
    if (reduced || matchMedia("(prefers-reduced-motion: reduce)").matches) return;
    const light = document.documentElement.dataset.theme === "light";
    let raf = 0;
    let last = 0;
    let scene: ReturnType<typeof createScene>;
    let w = 0;
    let h = 0;
    const layers = [b, f].map((c) => ({ c, x: c.getContext("2d")! }));
    const size = () => {
      const scale = Math.min(window.devicePixelRatio || 1, 1.5);
      w = b.clientWidth;
      h = b.clientHeight;
      for (const { c, x } of layers) {
        c.width = Math.max(1, Math.round(w * scale));
        c.height = Math.max(1, Math.round(h * scale));
        x.setTransform(scale, 0, 0, scale, 0, 0);
      }
      scene = createScene(season, w, h, { light, accent });
    };
    size();
    const frame = (now: number) => {
      raf = requestAnimationFrame(frame);
      if (now - last < FRAME_MS) return;
      const dt = Math.min(0.06, (now - last) / 1000);
      last = now;
      layers[0]!.x.clearRect(0, 0, w, h);
      scene.back(layers[0]!.x, dt);
      if (scene.front) {
        layers[1]!.x.clearRect(0, 0, w, h);
        scene.front(layers[1]!.x, dt);
      }
    };
    last = performance.now();
    raf = requestAnimationFrame(frame);
    let settle: ReturnType<typeof setTimeout> | undefined;
    const resized = new ResizeObserver(() => {
      if (b.clientWidth === w && b.clientHeight === h) return;
      clearTimeout(settle);
      settle = setTimeout(size, 120);
    });
    resized.observe(b);
    return () => {
      cancelAnimationFrame(raf);
      clearTimeout(settle);
      resized.disconnect();
      layers.forEach(({ c, x }) => x.clearRect(0, 0, c.width, c.height));
    };
  }, [season, reduced, move, theme, accent]);

  if (!season) return null;
  return (
    <>
      <canvas ref={back} aria-hidden className="season-back" />
      <canvas ref={front} aria-hidden className="season-front" />
      {season === "halloween" && <Web />}
    </>
  );
}

/** Spider web in the upper right corner, with a spider that lets itself down now and then. */
function Web() {
  const rays = [0, 18, 36, 54, 72, 90];
  const at = (deg: number, r: number) => [200 - Math.sin((deg * Math.PI) / 180) * r, Math.cos((deg * Math.PI) / 180) * r] as const;
  return (
    <svg aria-hidden className="season-web" viewBox="0 0 200 200">
      <g fill="none" stroke="currentColor" strokeWidth="1.1" strokeLinecap="round">
        {rays.map((d) => {
          const [x, y] = at(d, 192);
          return <line key={d} x1="200" y1="0" x2={x} y2={y} />;
        })}
        {[38, 68, 98, 130, 164].map((r) =>
          rays.slice(1).map((d, i) => {
            const [x1, y1] = at(rays[i]!, r);
            const [x2, y2] = at(d, r);
            const [cx, cy] = at((rays[i]! + d) / 2, r * 0.84);
            return <path key={`${r}-${d}`} d={`M${x1} ${y1} Q${cx} ${cy} ${x2} ${y2}`} />;
          }),
        )}
      </g>
      <g className="season-spider">
        <line x1="104" y1="-160" x2="104" y2="40" stroke="currentColor" strokeWidth="1" />
        <g stroke="currentColor" strokeWidth="1.6" fill="none" strokeLinecap="round">
          {[-1, 1].map((s) => [0, 1, 2, 3].map((i) => <path key={`${s}${i}`} d={`M104 ${47 + i * 2} q${s * 8} ${-9 + i * 4} ${s * 12} ${-2 + i * 6}`} />))}
        </g>
        <ellipse cx="104" cy="54" rx="6.5" ry="8" fill="currentColor" />
        <circle cx="104" cy="44" r="4.4" fill="currentColor" />
      </g>
    </svg>
  );
}
