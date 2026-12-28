import { useEffect, useRef } from "react";
import { clear } from "../../lib/canvas";
import { hourOf, moonPhase, skyAt, sunTimes } from "../../lib/sky";
import { useSettings } from "../../stores/settings";
import { useMayMove } from "../../stores/windowState";

interface Star {
  x: number;
  y: number;
  r: number;
  a: number;
  speed: number;
  at: number;
}

/** Always the same stars: the sky should not change with every start. */
function starField(): Star[] {
  let seed = 7;
  const rnd = () => (seed = (seed * 16807) % 2147483647) / 2147483647;
  return Array.from({ length: 230 }, () => ({ x: rnd(), y: rnd() ** 1.35, r: 0.45 + rnd() ** 3 * 1.35, a: 0.3 + rnd() * 0.6, speed: 0.3 + rnd() * 0.9, at: rnd() * 7 }));
}
const STARS = starField();

/** `?hour=21.5` in the browser preview: any time of day. */
const previewHour = () => {
  const h = new URLSearchParams(location.search).get("hour");
  return h == null ? null : Number(h);
};

/** Sky behind the whole app: sunrise, day, sunset, stars. An own background picture wins. */
export function DaySky() {
  const on = useSettings((s) => s.values.daySky && !s.values.uiBackground);
  const theme = useSettings((s) => s.values.theme);
  const reduced = useSettings((s) => s.values.reducedMotion);
  const move = useMayMove();
  const canvas = useRef<HTMLCanvasElement>(null);

  useEffect(() => {
    if (!on) return;
    document.documentElement.dataset.sky = "true";
    return () => void delete document.documentElement.dataset.sky;
  }, [on]);

  useEffect(() => {
    const c = canvas.current;
    const x = c?.getContext("2d");
    if (!on || !c || !x) return;
    const still = reduced || !move || matchMedia("(prefers-reduced-motion: reduce)").matches;
    const draw = () => {
      const scale = Math.min(window.devicePixelRatio || 1, 1.5);
      const w = c.clientWidth;
      const h = c.clientHeight;
      if (!w || !h) return;
      const pw = Math.round(w * scale);
      const ph = Math.round(h * scale);
      if (c.width !== pw || c.height !== ph) {
        c.width = pw;
        c.height = ph;
      }
      x.setTransform(scale, 0, 0, scale, 0, 0);
      const now = new Date();
      const root = document.documentElement.dataset.theme;
      const light = root === "light";
      const sky = skyAt(previewHour() ?? hourOf(now), sunTimes(now), light);
      const g = x.createLinearGradient(0, 0, 0, h);
      g.addColorStop(0, sky.top);
      g.addColorStop(0.55, sky.middle);
      g.addColorStop(1, sky.bottom);
      x.globalAlpha = 1;
      x.fillStyle = g;
      x.fillRect(0, 0, w, h);

      const spot = (cx: number, cy: number, r: number, color: string, alpha: number) => {
        const s = x.createRadialGradient(cx, cy, 0, cx, cy, r);
        s.addColorStop(0, color);
        s.addColorStop(1, clear(color));
        x.globalAlpha = alpha;
        x.fillStyle = s;
        x.fillRect(cx - r, cy - r, r * 2, r * 2);
      };
      /** Low on both sides, high in the middle. */
      const path = (p: number) => [w * (0.16 + 0.78 * p), h * (0.86 - 0.7 * Math.sin(Math.PI * Math.max(0, Math.min(1, p))))] as const;

      if (sky.glow > 0) spot(sky.sun != null && sky.sun > 0.5 ? w * 0.9 : w * 0.2, h * 1.02, Math.max(w, h) * 0.62, light ? "#ffb88c" : "#ff8a5c", sky.glow * (light ? 0.5 : 0.26));
      if (sky.sun != null) {
        const [sx, sy] = path(sky.sun);
        spot(sx, sy, h * 0.55, light ? "#fff3cf" : "#ffd9a0", light ? 0.75 : 0.16);
        spot(sx, sy, h * 0.05, "#fff4dc", light ? 0.9 : 0.4);
      }
      if (sky.stars > 0 && !light) {
        const t = still ? 0 : performance.now() / 1000;
        x.fillStyle = "#e9ecff";
        for (const s of STARS) {
          x.globalAlpha = sky.stars * s.a * (still ? 0.85 : 0.7 + 0.3 * Math.sin(t * s.speed + s.at));
          x.beginPath();
          x.arc(s.x * w, s.y * h, s.r, 0, 7);
          x.fill();
        }
      }
      if (sky.moon != null) {
        const [mx, my] = path(sky.moon);
        const alpha = (0.25 + 0.75 * sky.stars) * (light ? 0.6 : 1);
        spot(mx, my, h * 0.3, light ? "#ffffff" : "#aab6ff", alpha * 0.16);
        drawMoon(x, mx, my, Math.max(11, h * 0.021), moonPhase(now), alpha * 0.85, light);
      }
      // Text stands directly on the sky: keep it dark enough. AMOLED stays (almost) black.
      if (!light) {
        x.globalAlpha = root === "amoled" ? 0.62 : 0.24;
        x.fillStyle = "#000";
        x.fillRect(0, 0, w, h);
      }
      x.globalAlpha = 1;
    };
    draw();
    // Colours change slowly; only the stars need a few pictures per second.
    const night = () => {
      const now = new Date();
      return skyAt(previewHour() ?? hourOf(now), sunTimes(now)).stars > 0;
    };
    let timer: ReturnType<typeof setTimeout>;
    const next = () => {
      timer = setTimeout(
        () => {
          draw();
          next();
        },
        !still && night() ? 125 : 30_000,
      );
    };
    next();
    const resized = new ResizeObserver(draw);
    resized.observe(c);
    return () => {
      clearTimeout(timer);
      resized.disconnect();
    };
  }, [on, theme, reduced, move]);

  return on ? <canvas ref={canvas} aria-hidden className="season-back" /> : null;
}

/** The lit part of the moon, as seen from the northern half of the earth. */
function drawMoon(x: CanvasRenderingContext2D, cx: number, cy: number, r: number, phase: number, alpha: number, light: boolean) {
  const waxing = phase < 0.5;
  const k = Math.cos(phase * 2 * Math.PI);
  x.save();
  x.translate(cx, cy);
  x.rotate(-0.35);
  x.globalAlpha = alpha * 0.12;
  x.fillStyle = light ? "#8b92b8" : "#dfe4ff";
  x.beginPath();
  x.arc(0, 0, r, 0, 7);
  x.fill();
  x.globalAlpha = alpha;
  x.fillStyle = light ? "#ffffff" : "#e6e9fb";
  x.beginPath();
  x.arc(0, 0, r, -Math.PI / 2, Math.PI / 2, !waxing);
  x.ellipse(0, 0, Math.abs(k) * r, r, 0, Math.PI / 2, -Math.PI / 2, waxing ? k > 0 : k < 0);
  x.fill();
  x.restore();
}
