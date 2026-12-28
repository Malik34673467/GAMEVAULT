// Dust on games nobody played for a long time. A wiped cover stays clean for two weeks.

import type { GameSummary } from "../types/api";

const DAY = 86_400_000;
const FROM_DAYS = 60;
const FULL_DAYS = 420;
const CLEAN_DAYS = 14;
const KEY = "gv.dust";

/** 0 = clean, 0.3 = first dust, 1 = nobody was here for more than a year. */
export function dustLevel(game: Pick<GameSummary, "lastPlayedAt" | "addedAt">, now = Date.now()): number {
  const last = Date.parse(game.lastPlayedAt ?? game.addedAt);
  if (!Number.isFinite(last)) return 0;
  const days = (now - last) / DAY;
  return days < FROM_DAYS ? 0 : 0.3 + 0.7 * Math.min(1, (days - FROM_DAYS) / (FULL_DAYS - FROM_DAYS));
}

let wiped: Record<string, number> | null = null;

function load(): Record<string, number> {
  if (wiped) return wiped;
  try {
    const all = JSON.parse(localStorage.getItem(KEY) ?? "{}") as Record<string, number>;
    wiped = Object.fromEntries(Object.entries(all).filter(([, at]) => Date.now() - at < CLEAN_DAYS * DAY));
  } catch {
    wiped = {};
  }
  return wiped;
}

export const isWiped = (id: number) => id in load();

export function rememberWiped(id: number) {
  const all = load();
  all[id] = Date.now();
  try {
    localStorage.setItem(KEY, JSON.stringify(all));
  } catch {
    /* clean until the next start, then */
  }
}

const TW = 220;
const TH = 330;
let texture: HTMLCanvasElement | null = null;

/** Drawn once: grey film, fluff, a thick layer on top and a cobweb in the corner. */
function dustTexture(): HTMLCanvasElement {
  if (texture) return texture;
  const c = (texture = document.createElement("canvas"));
  c.width = TW;
  c.height = TH;
  const x = c.getContext("2d")!;
  let seed = 11;
  const rnd = () => (seed = (seed * 16807) % 2147483647) / 2147483647;
  x.fillStyle = "rgb(150 143 132 / 0.5)";
  x.fillRect(0, 0, TW, TH);
  // Clouds: thicker and thinner places.
  for (let i = 0; i < 90; i++) {
    const r = 14 + rnd() * 46;
    const px = rnd() * TW;
    const py = rnd() ** 1.3 * TH;
    const g = x.createRadialGradient(px, py, 0, px, py, r);
    g.addColorStop(0, `rgb(184 176 163 / ${0.05 + rnd() * 0.13})`);
    g.addColorStop(1, "rgb(184 176 163 / 0)");
    x.fillStyle = g;
    x.fillRect(px - r, py - r, r * 2, r * 2);
  }
  const top = x.createLinearGradient(0, 0, 0, TH);
  top.addColorStop(0, "rgb(196 189 176 / 0.42)");
  top.addColorStop(0.16, "rgb(196 189 176 / 0.12)");
  top.addColorStop(0.8, "rgb(196 189 176 / 0)");
  top.addColorStop(1, "rgb(196 189 176 / 0.26)");
  x.fillStyle = top;
  x.fillRect(0, 0, TW, TH);
  // Grains and small hairs.
  for (let i = 0; i < 2600; i++) {
    x.fillStyle = rnd() > 0.4 ? `rgb(222 216 205 / ${rnd() * 0.34})` : `rgb(70 66 60 / ${rnd() * 0.26})`;
    x.fillRect(rnd() * TW, rnd() * TH, 0.6 + rnd(), 0.6 + rnd());
  }
  x.lineWidth = 0.6;
  for (let i = 0; i < 26; i++) {
    const px = rnd() * TW;
    const py = rnd() * TH;
    x.strokeStyle = `rgb(226 220 210 / ${0.16 + rnd() * 0.26})`;
    x.beginPath();
    x.moveTo(px, py);
    x.quadraticCurveTo(px + (rnd() - 0.5) * 24, py + (rnd() - 0.5) * 24, px + (rnd() - 0.5) * 30, py + (rnd() - 0.5) * 30);
    x.stroke();
  }
  return c;
}

function cobweb(x: CanvasRenderingContext2D, size: number) {
  x.strokeStyle = "rgb(235 232 226 / 0.55)";
  x.lineWidth = 0.8;
  const rays = [2, 22, 45, 68, 88].map((d) => (d * Math.PI) / 180);
  const at = (a: number, r: number) => [TW - Math.cos(a) * r, TH - Math.sin(a) * r] as const;
  x.beginPath();
  for (const a of rays) {
    x.moveTo(TW, TH);
    x.lineTo(...at(a, size));
  }
  for (const r of [0.3, 0.52, 0.74, 0.94]) {
    rays.slice(1).forEach((a, i) => {
      const b = rays[i]!;
      x.moveTo(...at(b, size * r));
      x.quadraticCurveTo(...at((a + b) / 2, size * r * 0.84), ...at(a, size * r));
    });
  }
  x.stroke();
}

export function drawDust(canvas: HTMLCanvasElement, level: number, id: number) {
  canvas.width = TW;
  canvas.height = TH;
  const x = canvas.getContext("2d")!;
  x.globalAlpha = 0.34 + level * 0.52;
  // Mirrored for every other game, so neighbours do not look the same.
  if (id % 2) {
    x.translate(TW, 0);
    x.scale(-1, 1);
  }
  x.drawImage(dustTexture(), 0, 0);
  x.setTransform(1, 0, 0, 1, 0, 0);
  x.globalAlpha = 1;
  if (level > 0.75) cobweb(x, 86);
}

/** Wipes along a line; coordinates from 0 to 1. */
export function wipe(canvas: HTMLCanvasElement, from: [number, number], to: [number, number]) {
  const x = canvas.getContext("2d")!;
  x.globalCompositeOperation = "destination-out";
  x.lineCap = "round";
  // Soft edge: several strokes, each a little narrower.
  for (const [width, alpha] of [[74, 0.22], [58, 0.35], [40, 0.9]] as const) {
    x.strokeStyle = `rgb(0 0 0 / ${alpha})`;
    x.lineWidth = width;
    x.beginPath();
    x.moveTo(from[0] * TW, from[1] * TH);
    x.lineTo(to[0] * TW + 0.01, to[1] * TH);
    x.stroke();
  }
  x.globalCompositeOperation = "source-over";
}

/** Marks a coarse grid instead of reading pixels back; true once most of it was touched. */
export class WipeGrid {
  private readonly cells = new Set<number>();
  touch(from: [number, number], to: [number, number]): boolean {
    const steps = Math.max(1, Math.ceil(Math.hypot(to[0] - from[0], to[1] - from[1]) * 12));
    for (let i = 0; i <= steps; i++) {
      const cx = Math.floor((from[0] + ((to[0] - from[0]) * i) / steps) * 5);
      const cy = Math.floor((from[1] + ((to[1] - from[1]) * i) / steps) * 7);
      if (cx >= 0 && cx < 5 && cy >= 0 && cy < 7) this.cells.add(cy * 5 + cx);
    }
    return this.cells.size >= 16;
  }
}
