// The moving part of the season decorations: snow, fireworks, bats. Everything is
// drawn on one or two canvases and stays cheap (few objects, prepared pictures).

import { clear } from "./canvas";
import type { Season } from "./seasons";

export interface Scene {
  /** Behind the cards. */
  back(ctx: CanvasRenderingContext2D, dt: number): void;
  /** In front of everything, only a few soft things. */
  front?(ctx: CanvasRenderingContext2D, dt: number): void;
}

interface Look {
  light: boolean;
  accent: string;
}

const TAU = Math.PI * 2;
const rand = (a: number, b: number) => a + Math.random() * (b - a);
const pick = <T>(list: readonly T[]): T => list[Math.floor(Math.random() * list.length)]!;

/** Soft round picture, drawn once and then only copied. */
function blob(size: number, color: string, hard = 0): HTMLCanvasElement {
  const c = document.createElement("canvas");
  c.width = c.height = size;
  const x = c.getContext("2d")!;
  const g = x.createRadialGradient(size / 2, size / 2, (size / 2) * hard, size / 2, size / 2, size / 2);
  g.addColorStop(0, color);
  g.addColorStop(1, clear(color));
  x.fillStyle = g;
  x.fillRect(0, 0, size, size);
  return c;
}

// ----- Winter ------------------------------------------------------------------------------------

function crystal(size: number, color: string): HTMLCanvasElement {
  const c = document.createElement("canvas");
  c.width = c.height = size;
  const x = c.getContext("2d")!;
  x.translate(size / 2, size / 2);
  x.strokeStyle = color;
  x.lineCap = "round";
  x.lineWidth = size / 18;
  const r = size * 0.42;
  for (let i = 0; i < 6; i++) {
    x.rotate(TAU / 6);
    x.beginPath();
    x.moveTo(0, 0);
    x.lineTo(0, -r);
    for (const [at, len] of [[0.45, 0.24], [0.72, 0.2]] as const) {
      x.moveTo(-r * len, -r * (at + len * 0.8));
      x.lineTo(0, -r * at);
      x.lineTo(r * len, -r * (at + len * 0.8));
    }
    x.stroke();
  }
  return c;
}

function winter(w: number, h: number, look: Look): Scene {
  const color = look.light ? "#8ea6cf" : "#ffffff";
  const dot = blob(32, color, 0.35);
  const soft = blob(64, color, 0.1);
  const star = crystal(48, color);
  const count = Math.min(170, Math.round((w * h) / 11_500));
  const make = (top: boolean) => {
    const depth = Math.random();
    const isStar = depth > 0.86;
    return {
      x: rand(-30, w + 30),
      y: top ? rand(-40, -8) : rand(-20, h),
      r: isStar ? rand(6, 10) : 1.6 + depth * 3.4,
      v: 16 + depth * 40,
      sway: rand(6, 22),
      phase: rand(0, TAU),
      speed: rand(0.4, 1.1),
      spin: rand(-0.7, 0.7),
      alpha: 0.26 + depth * 0.6,
      isStar,
    };
  };
  const flakes = Array.from({ length: count }, () => make(false));
  const near = Array.from({ length: Math.max(4, Math.round(w / 220)) }, () => ({ x: rand(0, w), y: rand(0, h), r: rand(9, 20), v: rand(48, 82), phase: rand(0, TAU) }));
  let time = 0;
  let wind = 0;
  // A drift of snow along the lower edge, brightest at its crest.
  const hill = (x: number, shift: number) => 0.5 + 0.5 * Math.sin(x / 170 + shift) * Math.cos(x / 410 + shift * 2.1);
  const drift = (ctx: CanvasRenderingContext2D, height: number, shift: number, strength: number) => {
    const line = () => {
      ctx.beginPath();
      for (let x = -24; x <= w + 24; x += 24) ctx.lineTo(x, h - 3 - height * hill(x, shift));
    };
    const fill = ctx.createLinearGradient(0, h - height - 4, 0, h + height * 0.6);
    fill.addColorStop(0, color);
    fill.addColorStop(1, clear(color));
    ctx.fillStyle = fill;
    ctx.globalAlpha = strength;
    line();
    ctx.lineTo(w + 24, h + 4);
    ctx.lineTo(-24, h + 4);
    ctx.fill();
    ctx.strokeStyle = color;
    ctx.lineWidth = 1.5;
    ctx.globalAlpha = Math.min(1, strength * 1.5);
    line();
    ctx.stroke();
  };
  return {
    back(ctx, dt) {
      time += dt;
      wind = Math.sin(time * 0.13) * 14 + Math.sin(time * 0.41) * 6;
      drift(ctx, 38, 0.7, 0.2);
      drift(ctx, 22, 3.1, 0.36);
      flakes.forEach((f, i) => {
        f.y += f.v * dt;
        f.phase += f.speed * dt;
        f.x += (wind * (0.4 + f.v / 60) + Math.cos(f.phase) * f.sway) * dt;
        if (f.y > h + 12 || f.x < -60 || f.x > w + 60) flakes[i] = make(true);
        ctx.globalAlpha = f.alpha;
        if (f.isStar) {
          ctx.save();
          ctx.translate(f.x, f.y);
          ctx.rotate(f.phase * f.spin);
          ctx.drawImage(star, -f.r, -f.r, f.r * 2, f.r * 2);
          ctx.restore();
        } else ctx.drawImage(dot, f.x - f.r, f.y - f.r, f.r * 2, f.r * 2);
      });
      ctx.globalAlpha = 1;
    },
    front(ctx, dt) {
      ctx.globalAlpha = look.light ? 0.3 : 0.2;
      for (const f of near) {
        f.y += f.v * dt;
        f.phase += dt * 0.7;
        f.x += (wind * 1.6 + Math.cos(f.phase) * 26) * dt;
        if (f.y > h + 24) Object.assign(f, { y: -24, x: rand(0, w) });
        ctx.drawImage(soft, f.x - f.r, f.y - f.r, f.r * 2, f.r * 2);
      }
      ctx.globalAlpha = 1;
    },
  };
}

// ----- New Year --------------------------------------------------------------------------------------

function newyear(w: number, h: number, look: Look): Scene {
  const palettes = [["#ffd66b", "#fff2c9"], [look.accent, "#ffffff"], ["#ff7a9c", "#ffd3dd"], ["#5ad1ff", "#d8f4ff"], ["#6ff0b0", "#e0ffef"]] as const;
  interface Spark { x: number; y: number; vx: number; vy: number; life: number; max: number; color: string; r: number }
  interface Rocket { x: number; y: number; vx: number; vy: number; colors: readonly string[]; kind: number }
  const rockets: Rocket[] = [];
  let sparks: Spark[] = [];
  let wait = 0.5;
  const start = () => {
    const goal = rand(0.12, 0.45) * h;
    rockets.push({ x: rand(0.12, 0.92) * w, y: h + 6, vx: rand(-26, 26), vy: -Math.sqrt(2 * 210 * (h - goal)), colors: pick(palettes), kind: Math.floor(rand(0, 3)) });
  };
  const burst = (r: Rocket) => {
    const n = r.kind === 1 ? 54 : 76;
    const power = rand(120, 190);
    for (let i = 0; i < n; i++) {
      const a = (i / n) * TAU + rand(-0.05, 0.05);
      // Ball, ring or falling willow.
      const p = power * (r.kind === 1 ? rand(0.94, 1.04) : Math.sqrt(Math.random()) * (r.kind === 2 ? 0.8 : 1.05));
      const max = r.kind === 2 ? rand(1.5, 2.4) : rand(0.9, 1.6);
      sparks.push({ x: r.x, y: r.y, vx: Math.cos(a) * p, vy: Math.sin(a) * p - 20, life: max, max, color: pick(r.colors), r: rand(1.3, 2.3) });
    }
  };
  return {
    back(ctx, dt) {
      wait -= dt;
      if (wait <= 0 && rockets.length < 3) {
        start();
        if (Math.random() < 0.3) start();
        wait = rand(1.1, 3.2);
      }
      ctx.lineCap = "round";
      for (let i = rockets.length - 1; i >= 0; i--) {
        const r = rockets[i]!;
        r.vy += 210 * dt;
        r.x += r.vx * dt;
        r.y += r.vy * dt;
        ctx.globalAlpha = 0.7;
        ctx.strokeStyle = r.colors[1]!;
        ctx.lineWidth = 2;
        ctx.beginPath();
        ctx.moveTo(r.x, r.y);
        ctx.lineTo(r.x - r.vx * 0.05, r.y - r.vy * 0.05);
        ctx.stroke();
        if (r.vy > -24) {
          burst(r);
          rockets.splice(i, 1);
        }
      }
      const slow = Math.pow(0.2, dt);
      sparks = sparks.filter((s) => (s.life -= dt) > 0);
      for (const s of sparks) {
        s.vx *= slow;
        s.vy = s.vy * slow + 46 * dt;
        s.x += s.vx * dt;
        s.y += s.vy * dt;
        const k = s.life / s.max;
        ctx.globalAlpha = Math.min(1, k * 1.5) * (look.light ? 0.75 : 0.9);
        ctx.strokeStyle = s.color;
        ctx.lineWidth = s.r * (0.5 + k * 0.7);
        ctx.beginPath();
        ctx.moveTo(s.x, s.y);
        ctx.lineTo(s.x - s.vx * 0.055, s.y - s.vy * 0.055);
        ctx.stroke();
      }
      ctx.globalAlpha = 1;
    },
  };
}

// ----- Halloween ----------------------------------------------------------------------------------------

/** One bat with a wingspan of `2 * s`; `flap` runs from -1 (down) to 1 (up). */
function bat(ctx: CanvasRenderingContext2D, s: number, flap: number) {
  const tip = -0.62 * s * flap;
  ctx.beginPath();
  ctx.moveTo(0, -0.1 * s);
  for (const side of [1, -1]) {
    if (side === -1) ctx.moveTo(0, -0.1 * s);
    ctx.lineTo(side * 0.07 * s, -0.24 * s);
    ctx.lineTo(side * 0.11 * s, -0.08 * s);
    ctx.quadraticCurveTo(side * 0.42 * s, -0.3 * s + tip * 0.42, side * s, tip);
    ctx.quadraticCurveTo(side * 0.8 * s, 0.1 * s + tip * 0.62, side * 0.66 * s, 0.24 * s + tip * 0.52);
    ctx.quadraticCurveTo(side * 0.52 * s, 0.04 * s + tip * 0.36, side * 0.38 * s, 0.26 * s + tip * 0.24);
    ctx.quadraticCurveTo(side * 0.26 * s, 0.08 * s + tip * 0.1, side * 0.1 * s, 0.2 * s);
    ctx.lineTo(0, 0.34 * s);
  }
  ctx.fill();
}

function halloween(w: number, h: number, look: Look): Scene {
  const orange = blob(256, look.light ? "rgb(240 130 40 / 0.5)" : "rgb(255 122 24 / 0.55)");
  const violet = blob(256, look.light ? "rgb(150 90 220 / 0.4)" : "rgb(128 62 214 / 0.55)");
  const ember = blob(24, "#ffb14a", 0.2);
  const fog = Array.from({ length: 9 }, (_, i) => ({ x: (i / 8) * w, r: rand(0.24, 0.44) * w, v: rand(-9, 9), phase: rand(0, TAU), img: i % 2 ? violet : orange }));
  const embers = Array.from({ length: Math.min(46, Math.round(w / 32)) }, () => ({ x: rand(0, w), y: rand(0, h), v: rand(9, 30), r: rand(1.6, 4), phase: rand(0, TAU) }));
  interface Bat { x: number; y: number; s: number; vx: number; phase: number; beat: number; wave: number }
  let bats: Bat[] = [];
  let wait = 1.4;
  let time = 0;
  const swarm = () => {
    const dir = Math.random() < 0.5 ? 1 : -1;
    const y = rand(0.1, 0.55) * h;
    const n = 2 + Math.floor(Math.random() * 5);
    for (let i = 0; i < n; i++) {
      const s = rand(11, 27);
      bats.push({ x: dir > 0 ? -40 - i * rand(24, 60) : w + 40 + i * rand(24, 60), y: y + rand(-60, 60), s, vx: dir * rand(110, 180), phase: rand(0, TAU), beat: rand(13, 19), wave: rand(0, TAU) });
    }
  };
  return {
    back(ctx, dt) {
      time += dt;
      for (const f of fog) {
        f.x += f.v * dt;
        if (f.x < -f.r) f.x = w + f.r;
        if (f.x > w + f.r) f.x = -f.r;
        ctx.globalAlpha = 0.34 + 0.1 * Math.sin(time * 0.3 + f.phase);
        ctx.drawImage(f.img, f.x - f.r, h - f.r * 0.42, f.r * 2, f.r * 0.95);
      }
      for (const e of embers) {
        e.y -= e.v * dt;
        e.phase += dt * 1.4;
        e.x += Math.sin(e.phase) * 14 * dt;
        if (e.y < -10) Object.assign(e, { y: h + 10, x: rand(0, w) });
        ctx.globalAlpha = Math.max(0, (e.y / h) * 0.75) * (0.6 + 0.4 * Math.sin(e.phase * 3));
        ctx.drawImage(ember, e.x - e.r, e.y - e.r, e.r * 2, e.r * 2);
      }
      wait -= dt;
      if (wait <= 0) {
        swarm();
        wait = rand(5, 11);
      }
      bats = bats.filter((b) => b.x > -500 && b.x < w + 500);
      for (const b of bats) {
        b.x += b.vx * dt;
        b.phase += b.beat * dt;
        b.wave += dt * 2.2;
        const y = b.y + Math.sin(b.wave) * 26;
        ctx.save();
        ctx.translate(b.x, y);
        ctx.rotate(Math.cos(b.wave) * 0.16 * Math.sign(b.vx));
        // A violet edge keeps them visible on black.
        ctx.globalAlpha = look.light ? 0.5 : 0.85;
        ctx.fillStyle = look.light ? "#3a2b52" : "#6b4d96";
        bat(ctx, b.s, Math.sin(b.phase));
        ctx.restore();
      }
      ctx.globalAlpha = 1;
    },
  };
}

export function createScene(season: Season, w: number, h: number, look: Look): Scene {
  return season === "winter" ? winter(w, h, look) : season === "newyear" ? newyear(w, h, look) : halloween(w, h, look);
}
