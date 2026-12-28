import { useEffect, useRef } from "react";
import { fileUrl, hasBackend } from "../../lib/api";
import { loadPicture, rounded } from "../../lib/canvas";
import { data } from "../../lib/data";
import { motionReduced } from "../../lib/vault";
import { uiZoom } from "../../lib/zoom";

const MS = 15_000;

interface Bit {
  x: number;
  y: number;
  vx: number;
  vy: number;
  r: number;
  turn: number;
  spin: number;
  phase: number;
  /** Heavy things fall faster and are carried less. */
  heavy: number;
  img: HTMLImageElement | null;
}

/** The window is a snow globe: everything whirls up and slowly comes down again. */
export function Globe({ onClose }: { onClose: () => void }) {
  const ref = useRef<HTMLCanvasElement>(null);

  useEffect(() => {
    const c = ref.current;
    const g = c?.getContext("2d");
    if (!c || !g) return;
    const calm = motionReduced();
    const light = document.documentElement.dataset.theme === "light";
    const scale = Math.min(devicePixelRatio || 1, 1.5);
    let W = 0;
    let H = 0;
    const size = () => {
      const z = uiZoom();
      W = innerWidth / z;
      H = innerHeight / z;
      c.width = Math.round(W * scale);
      c.height = Math.round(H * scale);
    };
    size();
    addEventListener("resize", size);

    const rnd = (a: number, b: number) => a + Math.random() * (b - a);
    const bit = (heavy: number, img: HTMLImageElement | null = null): Bit => ({
      x: rnd(0, W),
      // Lies on the ground before it is shaken; the calm version just falls.
      y: calm ? rnd(-H, 0) : H - rnd(0, 26),
      vx: calm ? 0 : rnd(-520, 520),
      vy: calm ? 0 : rnd(-1500, -350),
      r: img ? 30 : rnd(1.1, 3.6),
      turn: rnd(-0.5, 0.5),
      spin: calm ? 0 : rnd(-3, 3),
      phase: rnd(0, 7),
      heavy,
      img,
    });
    const bits = Array.from({ length: calm ? 40 : 300 }, () => bit(0));
    let alive = true;
    if (!calm) {
      void data
        .queryGames({ sort: "playtime", sortDir: "desc", limit: 12, groupRoblox: true })
        .then((games) => Promise.all(games.map((x) => loadPicture(fileUrl(x.coverPath)))))
        .then((pics) => alive && bits.push(...pics.filter((p) => p != null).map((p) => bit(1, p))))
        .catch(() => undefined);
    }

    // Moving the window goes on stirring.
    let push = 0;
    let stopMoves: (() => void) | undefined;
    if (hasBackend && !calm) {
      let last: number | null = null;
      void import("@tauri-apps/api/window")
        .then((m) =>
          m.getCurrentWindow().onMoved((e) => {
            if (last != null) push = Math.max(-900, Math.min(900, push + (last - e.payload.x) * 6));
            last = e.payload.x;
          }),
        )
        .then((u) => (alive ? (stopMoves = u) : u()));
    }

    const start = performance.now();
    let before = start;
    let raf = 0;
    const frame = (now: number) => {
      const dt = Math.min(0.04, (now - before) / 1000);
      before = now;
      const t = (now - start) / 1000;
      const storm = calm ? 0 : Math.max(0, 1 - t / 4.5) ** 1.5;
      push *= 1 - 3 * dt;
      g.setTransform(scale, 0, 0, scale, 0, 0);
      g.clearRect(0, 0, W, H);
      g.globalAlpha = Math.min(1, (MS / 1000 - t) / 2.5);
      for (const b of bits) {
        // Two whirls, turning against each other: fastest at a distance, calm in the middle.
        const left = b.x < W / 2;
        const dx = b.x - W * (left ? 0.27 : 0.73);
        const dy = b.y - H * 0.48;
        const d = Math.hypot(dx, dy) || 1;
        const far = d / (W * (0.1 + 0.022 * b.phase));
        const v = ((left ? 1 : -1) * storm * (b.heavy ? 520 : 900) * far * Math.exp(1 - far)) / d;
        const pull = storm * (b.heavy ? 0.5 : 0.9);
        // Every flake is carried a little differently, otherwise they fly in rows.
        const gust = 30 + storm * 260;
        const windX = -dy * v - dx * pull + Math.sin(t * (1.1 + b.phase * 0.13) + b.phase * 5 + b.y * 0.011) * gust + push;
        const windY = dx * v - dy * pull + Math.cos(t * (0.9 + b.phase * 0.17) + b.phase * 3 + b.x * 0.009) * gust * 0.7 + (b.heavy ? 120 : 34 + b.r * 17);
        const drag = (b.heavy ? 1.1 : 2.3) * dt;
        b.vx += (windX - b.vx) * drag;
        b.vy += (windY - b.vy) * drag;
        b.x += b.vx * dt;
        b.y += b.vy * dt;
        b.turn += b.spin * dt;
        b.spin *= 1 - 0.35 * dt;
        // Glass on all sides, the ground is soft.
        if (b.x < 0 || b.x > W) {
          b.x = Math.max(0, Math.min(W, b.x));
          b.vx *= -0.45;
        }
        if (b.y < 0 && !calm) {
          b.y = 0;
          b.vy = Math.abs(b.vy) * 0.3;
        }
        const ground = H - (b.img ? 22 : b.r);
        if (b.y > ground) {
          b.y = ground;
          b.vy = 0;
          b.vx *= 1 - 5 * dt;
          b.spin *= 1 - 6 * dt;
        }
        if (b.img) {
          const w = 44;
          const h = 66;
          g.save();
          g.translate(b.x, b.y);
          g.rotate(b.turn);
          rounded(g, -w / 2, -h / 2, w, h, 6);
          g.clip();
          const k = Math.max(w / b.img.naturalWidth, h / b.img.naturalHeight);
          g.drawImage(b.img, (-b.img.naturalWidth * k) / 2, (-b.img.naturalHeight * k) / 2, b.img.naturalWidth * k, b.img.naturalHeight * k);
          g.restore();
        } else {
          g.fillStyle = light ? "#8fa3c8" : "#f2f5ff";
          g.beginPath();
          g.arc(b.x, b.y, b.r, 0, 7);
          g.fill();
        }
      }
      if (now - start < MS) raf = requestAnimationFrame(frame);
      else onClose();
    };
    raf = requestAnimationFrame(frame);
    return () => {
      alive = false;
      cancelAnimationFrame(raf);
      removeEventListener("resize", size);
      stopMoves?.();
    };
  }, [onClose]);

  return <canvas ref={ref} aria-hidden className="pointer-events-none fixed inset-0 z-[96] size-full" />;
}
