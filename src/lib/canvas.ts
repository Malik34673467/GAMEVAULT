// Helpers for pictures drawn on a canvas (year in review).

/**
 * Loads a picture for drawing. Local covers come from another origin (asset protocol); with
 * `crossOrigin` the canvas stays exportable. `null` if it cannot be loaded.
 */
export function loadPicture(url: string | null): Promise<HTMLImageElement | null> {
  if (!url) return Promise.resolve(null);
  return new Promise((resolve) => {
    const img = new Image();
    img.crossOrigin = "anonymous";
    img.onload = () => resolve(img.naturalWidth > 0 ? img : null);
    img.onerror = () => resolve(null);
    img.src = url;
  });
}

/**
 * The same colour, fully see-through. The word "transparent" is see-through black: on bright
 * backgrounds a gradient towards it gets a dirty grey edge.
 */
export function clear(color: string): string {
  if (/^#[0-9a-f]{6}$/i.test(color)) return `${color}00`;
  const rgb = /^rgb\(\s*([\d.]+)[ ,]+([\d.]+)[ ,]+([\d.]+)/.exec(color);
  return rgb ? `rgb(${rgb[1]} ${rgb[2]} ${rgb[3]} / 0)` : "transparent";
}

export function rounded(c: CanvasRenderingContext2D, x: number, y: number, w: number, h: number, r: number) {
  c.beginPath();
  c.roundRect(x, y, w, h, r);
}

/** Like CSS `object-fit: cover`. */
export function drawCover(c: CanvasRenderingContext2D, img: HTMLImageElement, x: number, y: number, w: number, h: number, r: number) {
  const s = Math.max(w / img.naturalWidth, h / img.naturalHeight);
  const sw = w / s;
  const sh = h / s;
  c.save();
  rounded(c, x, y, w, h, r);
  c.clip();
  c.drawImage(img, (img.naturalWidth - sw) / 2, (img.naturalHeight - sh) / 2, sw, sh, x, y, w, h);
  c.restore();
}

/** Cuts a text so it fits, with "…" at the end. */
export function fit(c: CanvasRenderingContext2D, text: string, max: number): string {
  if (c.measureText(text).width <= max) return text;
  let s = text;
  while (s.length > 1 && c.measureText(`${s.trimEnd()}…`).width > max) s = s.slice(0, -1);
  return `${s.trimEnd()}…`;
}

/** Mixes two `#rrggbb` colours (0 = first, 1 = second). */
export function mix(a: string, b: string, t: number): string {
  const p = (s: string) => [1, 3, 5].map((i) => parseInt(s.slice(i, i + 2), 16));
  const [x, y] = [p(a), p(b)];
  return `#${x.map((v, i) => Math.round(v + (y[i]! - v) * t).toString(16).padStart(2, "0")).join("")}`;
}

export function toBase64(canvas: HTMLCanvasElement): string {
  return canvas.toDataURL("image/png").split(",")[1] ?? "";
}
