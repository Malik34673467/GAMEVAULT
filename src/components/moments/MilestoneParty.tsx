import { useEffect, useRef, useState, type ReactNode } from "react";
import { Flag, Trophy } from "lucide-react";
import { useLanguage, useT } from "../../i18n";
import { confetti, partyColors } from "../../lib/confetti";
import { formatPlaytime } from "../../lib/format";
import { motionReduced } from "../../lib/vault";
import { milestoneDone } from "../../stores/moments";
import type { Milestone } from "../../types/api";
import { GameCover } from "../games/GameCover";
import { Button } from "../ui/Button";
import { MomentBackdrop } from "./LaunchOverlay";

const NOTCHES = Array.from({ length: 24 }, (_, i) => i * 15);

/** A coin in the style of the vault ring. Gold only for "all achievements". */
function Medal({ gold, children }: { gold: boolean; children: ReactNode }) {
  const light = gold ? "#ffe9ad" : "color-mix(in oklab, var(--gv-accent) 45%, white)";
  const dark = gold ? "#c98309" : "color-mix(in oklab, var(--gv-accent) 86%, black)";
  return (
    <div className="party-medal">
      <svg viewBox="0 0 200 200" aria-hidden>
        <defs>
          <linearGradient id={gold ? "medal-gold" : "medal-accent"} x1="0" y1="0" x2="1" y2="1">
            <stop offset="0" stopColor={light} />
            <stop offset="1" stopColor={dark} />
          </linearGradient>
        </defs>
        {NOTCHES.map((a) => (
          <rect key={a} x="93" y="0" width="14" height="22" rx="4" fill={dark} transform={`rotate(${a} 100 100)`} />
        ))}
        <circle cx="100" cy="100" r="92" fill={`url(#${gold ? "medal-gold" : "medal-accent"})`} />
        <circle cx="100" cy="100" r="76" fill="#15161c" />
        <circle cx="100" cy="100" r="68" fill="none" stroke={light} strokeOpacity="0.4" strokeWidth="2" strokeDasharray="2 6" />
        <path d="M34 74 A 70 70 0 0 1 100 30" fill="none" stroke="#fff" strokeOpacity="0.35" strokeWidth="4" strokeLinecap="round" />
      </svg>
      <div className="absolute inset-0 flex items-center justify-center" style={{ color: light }}>
        {children}
      </div>
    </div>
  );
}

/** Celebrates one milestone. Stays until it is closed – nobody should miss it. */
export function MilestoneParty({ milestone: m }: { milestone: Milestone }) {
  const t = useT();
  const lang = useLanguage();
  const canvas = useRef<HTMLCanvasElement>(null);
  const panel = useRef<HTMLDivElement>(null);
  const [leaving, setLeaving] = useState(false);
  const gold = m.kind === "perfect";
  const time = formatPlaytime(m.game.playtimeSeconds, lang);

  useEffect(() => {
    panel.current?.focus({ preventScroll: true });
    if (motionReduced() || !canvas.current) return;
    const accent = getComputedStyle(document.documentElement).getPropertyValue("--gv-accent").trim() || "#8b6cff";
    return confetti(canvas.current, partyColors(accent, gold));
  }, [gold]);

  const close = () => {
    if (leaving) return;
    setLeaving(true);
    setTimeout(() => milestoneDone(m), motionReduced() ? 0 : 220);
  };
  useEffect(() => {
    const onKey = (e: KeyboardEvent) => (e.key === "Escape" || e.key === "Enter") && close();
    window.addEventListener("keydown", onKey);
    return () => window.removeEventListener("keydown", onKey);
  });

  const text = {
    hours100: { title: t("moments.hours100"), text: t("moments.hours100Text", { title: m.game.title }) },
    completed: { title: t("moments.completed"), text: m.game.playtimeSeconds >= 60 ? t("moments.completedText", { title: m.game.title, time }) : m.game.title },
    perfect: { title: t("moments.perfect"), text: t("moments.perfectText", { title: m.game.title, n: m.achievements }) },
  }[m.kind];

  return (
    <div ref={panel} tabIndex={-1} className="moment party outline-none" data-leaving={leaving} data-gold={gold} role="dialog" aria-modal="true" aria-label={`${text.title}: ${m.game.title}`} onClick={close}>
      <MomentBackdrop title={m.game.title} path={m.game.bannerPath ?? m.game.coverPath} />
      <div className="party-rays" aria-hidden />
      <div className="relative flex h-full flex-col items-center justify-center px-8">
        <div className="party-cover">
          <GameCover title={m.game.title} path={m.game.coverPath} banner={m.game.bannerPath} rounded="rounded-2xl" className="text-[18px] shadow-[0_30px_80px_-14px_rgb(0_0_0/0.9)]" />
          <Medal gold={gold}>
            {m.kind === "hours100" ? (
              <span className="text-[calc(var(--medal)*0.3)] leading-none font-extrabold tracking-tight">100</span>
            ) : m.kind === "completed" ? (
              <Flag className="size-[38%] fill-current" strokeWidth={2.2} />
            ) : (
              <Trophy className="size-[40%]" strokeWidth={2.2} />
            )}
          </Medal>
        </div>
        <h1 className="party-title mt-[5vmin] text-center text-[min(9vmin,68px)] leading-none font-extrabold tracking-tight">{text.title}</h1>
        <p className="party-text mt-4 max-w-xl text-center text-[17px] leading-relaxed text-white/75">{text.text}</p>
        <Button variant="primary" size="lg" className="party-text mt-8 min-w-40" onClick={close}>
          {t("moments.onwards")}
        </Button>
      </div>
      <canvas ref={canvas} className="pointer-events-none absolute inset-0 size-full" aria-hidden />
    </div>
  );
}
