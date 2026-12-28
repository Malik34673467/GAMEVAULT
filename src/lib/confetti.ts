// Confetti for milestones: a few hundred paper strips on a canvas, no library.

interface Piece {
  x: number;
  y: number;
  vx: number;
  vy: number;
  w: number;
  h: number;
  angle: number;
  spin: number;
  flip: number;
  flipSpeed: number;
  color: string;
}

const GRAVITY = 620;
const DRAG = 0.86;

/** Colours that fit the accent colour. */
export function partyColors(accent: string, gold = false): string[] {
  return gold ? ["#ffd66b", "#f5b547", "#fff2c9", accent, "#ffffff"] : [accent, "#ffffff", "#f5b547", "#4ea8f5", "#3ecf8e"];
}

function burst(x: number, y: number, count: number, angle: number, spread: number, power: number, colors: string[], random: () => number): Piece[] {
  return Array.from({ length: count }, () => {
    const a = angle + (random() - 0.5) * spread;
    const p = power * (0.35 + random() * 0.75);
    return {
      x,
      y,
      vx: Math.cos(a) * p,
      vy: Math.sin(a) * p,
      w: 6 + random() * 6,
      h: 9 + random() * 8,
      angle: random() * Math.PI * 2,
      spin: (random() - 0.5) * 9,
      flip: random() * Math.PI * 2,
      flipSpeed: 4 + random() * 8,
      color: colors[Math.floor(random() * colors.length)]!,
    };
  });
}

/** Starts two bursts from the lower corners. Returns a function that stops everything. */
export function confetti(canvas: HTMLCanvasElement, colors: string[]): () => void {
  const ctx = canvas.getContext("2d");
  if (!ctx) return () => undefined;
  const dpr = Math.min(window.devicePixelRatio || 1, 1.5);
  const w = canvas.clientWidth;
  const h = canvas.clientHeight;
  canvas.width = Math.round(w * dpr);
  canvas.height = Math.round(h * dpr);
  ctx.scale(dpr, dpr);
  const power = Math.min(1500, Math.max(w, h) * 1.25);
  let pieces: Piece[] = [];
  const fire = (n: number) => {
    pieces.push(...burst(-10, h * 0.86, n, -Math.PI / 3.1, 0.7, power, colors, Math.random));
    pieces.push(...burst(w + 10, h * 0.86, n, -Math.PI + Math.PI / 3.1, 0.7, power, colors, Math.random));
  };
  fire(95);
  const again = [setTimeout(() => fire(55), 420), setTimeout(() => fire(35), 1000)];
  let last = performance.now();
  let raf = 0;
  const frame = (now: number) => {
    const dt = Math.min(0.04, (now - last) / 1000);
    last = now;
    ctx.clearRect(0, 0, w, h);
    const slow = Math.pow(1 - DRAG, dt);
    pieces = pieces.filter((p) => p.y < h + 40);
    for (const p of pieces) {
      p.vx *= slow;
      p.vy = p.vy * slow + GRAVITY * dt;
      p.x += p.vx * dt + Math.sin(p.flip) * 24 * dt;
      p.y += p.vy * dt;
      p.angle += p.spin * dt;
      p.flip += p.flipSpeed * dt;
      ctx.save();
      ctx.translate(p.x, p.y);
      ctx.rotate(p.angle);
      ctx.scale(1, Math.cos(p.flip));
      ctx.fillStyle = p.color;
      ctx.fillRect(-p.w / 2, -p.h / 2, p.w, p.h);
      ctx.restore();
    }
    if (pieces.length > 0) raf = requestAnimationFrame(frame);
  };
  raf = requestAnimationFrame(frame);
  return () => {
    again.forEach(clearTimeout);
    cancelAnimationFrame(raf);
  };
}
