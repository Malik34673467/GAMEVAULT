import { fileUrl } from "./api";
import { drawCover, fit, loadPicture, mix, rounded } from "./canvas";
import { hueFor, initials } from "./format";
import type { YearReview } from "../types/api";

export interface PictureTexts {
  title: string;
  hours: string;
  hoursLabel: string;
  topTitle: string;
  /** Play time per top game, same order as `topGames`. */
  gameTimes: string[];
  tiles: Array<{ label: string; value: string; detail?: string }>;
  footer: string;
  name: string;
}

export const PICTURE_W = 1080;
export const PICTURE_H = 1350;
const FONT = '"Inter Variable", "Segoe UI", sans-serif';

/** Vault ring in the background, partly outside the picture. */
function ring(c: CanvasRenderingContext2D, x: number, y: number, r: number, accent: string) {
  c.save();
  c.translate(x, y);
  c.lineWidth = r * 0.13;
  c.strokeStyle = `${accent}3d`;
  c.beginPath();
  c.arc(0, 0, r, 0, Math.PI * 2);
  c.stroke();
  c.lineWidth = 3;
  c.strokeStyle = "rgba(255,255,255,0.10)";
  for (let i = 0; i < 60; i++) {
    c.rotate(Math.PI / 30);
    c.beginPath();
    c.moveTo(0, -r * 0.84);
    c.lineTo(0, -r * (i % 5 === 4 ? 0.74 : 0.79));
    c.stroke();
  }
  c.lineCap = "round";
  c.lineWidth = r * 0.085;
  c.strokeStyle = "rgba(255,255,255,0.07)";
  for (let i = 0; i < 3; i++) {
    c.rotate((Math.PI * 2) / 3);
    c.beginPath();
    c.moveTo(0, 0);
    c.lineTo(0, -r * 0.55);
    c.stroke();
  }
  c.restore();
}

function placeholder(c: CanvasRenderingContext2D, title: string, x: number, y: number, w: number, h: number, r: number) {
  const hue = hueFor(title);
  const g = c.createLinearGradient(x, y, x + w, y + h);
  g.addColorStop(0, `hsl(${hue} 42% 32%)`);
  g.addColorStop(1, `hsl(${(hue + 60) % 360} 32% 12%)`);
  rounded(c, x, y, w, h, r);
  c.fillStyle = g;
  c.fill();
  c.fillStyle = "rgba(255,255,255,0.85)";
  c.font = `700 ${Math.round(w * 0.3)}px ${FONT}`;
  c.textAlign = "center";
  c.textBaseline = "middle";
  c.fillText(initials(title), x + w / 2, y + h / 2);
  c.textAlign = "left";
  c.textBaseline = "alphabetic";
}

/** Draws the picture to share (portrait, good for Discord, Instagram and WhatsApp). */
export async function drawYearPicture(canvas: HTMLCanvasElement, r: YearReview, text: PictureTexts, accent: string, logoUrl: string) {
  canvas.width = PICTURE_W;
  canvas.height = PICTURE_H;
  const c = canvas.getContext("2d")!;
  await document.fonts?.load(`700 40px ${FONT}`).catch(() => undefined);
  const [logo, ...covers] = await Promise.all([loadPicture(logoUrl), ...r.topGames.map((g) => loadPicture(fileUrl(g.coverPath ?? g.bannerPath)))]);
  const light = mix(accent, "#ffffff", 0.35);

  const bg = c.createLinearGradient(0, 0, PICTURE_W * 0.7, PICTURE_H);
  bg.addColorStop(0, mix(accent, "#0b0c10", 0.62));
  bg.addColorStop(0.55, mix(accent, "#0b0c10", 0.88));
  bg.addColorStop(1, "#0b0c10");
  c.fillStyle = bg;
  c.fillRect(0, 0, PICTURE_W, PICTURE_H);
  ring(c, 905, 215, 330, light);

  // Header
  if (logo) c.drawImage(logo, 64, 60, 72, 72);
  c.fillStyle = "#ffffff";
  c.font = `700 30px ${FONT}`;
  c.fillText("GAMEVAULT", 156, 92);
  c.fillStyle = "rgba(255,255,255,0.62)";
  c.font = `500 24px ${FONT}`;
  c.fillText(fit(c, text.name, 420), 156, 124);

  c.fillStyle = "rgba(255,255,255,0.8)";
  c.font = `600 44px ${FONT}`;
  c.fillText(text.title, 64, 236);
  c.fillStyle = "#ffffff";
  c.font = `800 176px ${FONT}`;
  c.fillText(String(r.year), 54, 396);

  // Hours
  c.font = `800 92px ${FONT}`;
  c.fillStyle = light;
  c.fillText(text.hours, 64, 520);
  const w = c.measureText(text.hours).width;
  c.fillStyle = "rgba(255,255,255,0.8)";
  c.font = `500 34px ${FONT}`;
  c.fillText(fit(c, text.hoursLabel, PICTURE_W - 64 - 92 - w), 64 + w + 24, 518);

  // Top games: the first one large, the others as a list.
  const top = 580;
  const [first, ...rest] = r.topGames;
  if (first) {
    c.fillStyle = "rgba(255,255,255,0.62)";
    c.font = `600 26px ${FONT}`;
    c.fillText(text.topTitle.toUpperCase(), 64, top + 20);
    const y = top + 48;
    const [cw, ch] = [280, 420];
    if (covers[0]) drawCover(c, covers[0], 64, y, cw, ch, 22);
    else placeholder(c, first.title, 64, y, cw, ch, 22);
    c.lineWidth = 2;
    c.strokeStyle = "rgba(255,255,255,0.16)";
    rounded(c, 64, y, cw, ch, 22);
    c.stroke();

    const x = 384;
    const max = PICTURE_W - x - 64;
    c.fillStyle = light;
    c.font = `800 34px ${FONT}`;
    c.fillText("1", x, y + 34);
    c.fillStyle = "#ffffff";
    c.font = `700 38px ${FONT}`;
    c.fillText(fit(c, first.title, max - 44), x + 44, y + 34);
    c.fillStyle = "rgba(255,255,255,0.7)";
    c.font = `500 28px ${FONT}`;
    c.fillText(text.gameTimes[0] ?? "", x + 44, y + 74);
    rest.slice(0, 4).forEach((g, i) => {
      const ry = y + 104 + i * 80;
      const pic = covers[i + 1];
      if (pic) drawCover(c, pic, x + 44, ry, 46, 66, 8);
      else placeholder(c, g.title, x + 44, ry, 46, 66, 8);
      c.fillStyle = "rgba(255,255,255,0.55)";
      c.font = `700 28px ${FONT}`;
      c.fillText(String(i + 2), x, ry + 43);
      c.fillStyle = "#ffffff";
      c.font = `600 28px ${FONT}`;
      c.fillText(fit(c, g.title, max - 110), x + 110, ry + 29);
      c.fillStyle = "rgba(255,255,255,0.62)";
      c.font = `500 23px ${FONT}`;
      c.fillText(text.gameTimes[i + 1] ?? "", x + 110, ry + 60);
    });
  }

  // Tiles
  const tiles = text.tiles.slice(0, 4);
  const ty = 1084;
  const gap = 20;
  const tw = (PICTURE_W - 128 - gap * (tiles.length - 1)) / Math.max(tiles.length, 1);
  tiles.forEach((t, i) => {
    const x = 64 + i * (tw + gap);
    rounded(c, x, ty, tw, 164, 20);
    c.fillStyle = "rgba(255,255,255,0.075)";
    c.fill();
    c.strokeStyle = "rgba(255,255,255,0.10)";
    c.lineWidth = 1.5;
    c.stroke();
    c.fillStyle = "rgba(255,255,255,0.62)";
    c.font = `500 21px ${FONT}`;
    c.fillText(fit(c, t.label, tw - 40), x + 20, ty + 40);
    c.fillStyle = "#ffffff";
    let size = 38;
    c.font = `700 ${size}px ${FONT}`;
    while (size > 24 && c.measureText(t.value).width > tw - 40) c.font = `700 ${--size}px ${FONT}`;
    c.fillText(fit(c, t.value, tw - 40), x + 20, ty + 92);
    if (t.detail) {
      c.fillStyle = "rgba(255,255,255,0.55)";
      c.font = `500 20px ${FONT}`;
      c.fillText(fit(c, t.detail, tw - 40), x + 20, ty + 130);
    }
  });

  c.fillStyle = "rgba(255,255,255,0.45)";
  c.font = `500 22px ${FONT}`;
  c.fillText(fit(c, text.footer, PICTURE_W - 128), 64, PICTURE_H - 44);
}
