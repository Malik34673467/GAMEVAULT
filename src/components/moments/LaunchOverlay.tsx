import { useEffect } from "react";
import { useT, type TKey } from "../../i18n";
import { fileUrl } from "../../lib/api";
import { hueFor } from "../../lib/format";
import { endLaunch, useMoments } from "../../stores/moments";
import { GameCover } from "../games/GameCover";
import { LoadingTip } from "../vault/LoadingTip";

const BOLTS = [0, 45, 90, 135, 180, 225, 270, 315];
const TICKS = Array.from({ length: 72 }, (_, i) => i * 5);

/** The vault ring around the cover: the arc runs until the game is there, then it closes. */
function Ring() {
  return (
    <svg className="launch-ring" viewBox="0 0 600 600" aria-hidden>
      <defs>
        <linearGradient id="launch-arc" x1="0" y1="0" x2="1" y2="1">
          <stop offset="0" stopColor="color-mix(in oklab, var(--gv-accent) 45%, white)" />
          <stop offset="1" stopColor="var(--gv-accent)" />
        </linearGradient>
      </defs>
      <circle cx="300" cy="300" r="272" fill="rgb(9 10 14 / 0.42)" stroke="rgb(255 255 255 / 0.1)" strokeWidth="2" />
      <g className="launch-ticks">
        {TICKS.map((a) => (
          <line key={a} x1="300" y1="40" x2="300" y2={a % 45 === 0 ? 58 : 50} stroke="rgb(255 255 255 / 0.32)" strokeWidth={a % 45 === 0 ? 4 : 2} strokeLinecap="round" transform={`rotate(${a} 300 300)`} />
        ))}
      </g>
      <g className="launch-bolts">
        {BOLTS.map((a) => (
          <g key={a} transform={`rotate(${a} 300 300)`}>
            <rect className="launch-bolt" x="287" y="2" width="26" height="34" rx="7" fill="#c9cdd9" />
          </g>
        ))}
      </g>
      <circle cx="300" cy="300" r="286" fill="none" stroke="rgb(255 255 255 / 0.12)" strokeWidth="8" />
      <circle className="launch-arc" cx="300" cy="300" r="286" fill="none" stroke="url(#launch-arc)" strokeWidth="8" strokeLinecap="round" pathLength="100" />
    </svg>
  );
}

/** Blurred picture of the game behind everything (also used after playing). */
export function MomentBackdrop({ title, path }: { title: string; path: string | null | undefined }) {
  const url = fileUrl(path ?? null);
  const hue = hueFor(title);
  return (
    <>
      <div className="moment-back" style={{ background: `linear-gradient(130deg, hsl(${hue} 46% 24%), hsl(${(hue + 45) % 360} 42% 9%))` }} />
      {url && <div key={url} className="moment-back gv-fade-in" data-picture="true" style={{ backgroundImage: `url("${url.replace(/"/g, "%22")}")` }} />}
      <div className="moment-veil" />
    </>
  );
}

/** Start animation: big cover in the vault ring until the game runs. A click closes it. */
export function LaunchOverlay() {
  const t = useT();
  const launch = useMoments((s) => s.launch);
  const id = launch?.id;

  useEffect(() => {
    if (id == null) return;
    const close = () => endLaunch(id);
    // The click that started the game must not close it again.
    const arm = setTimeout(() => {
      window.addEventListener("keydown", close);
      window.addEventListener("pointerdown", close);
    }, 350);
    return () => {
      clearTimeout(arm);
      window.removeEventListener("keydown", close);
      window.removeEventListener("pointerdown", close);
    };
  }, [id]);

  if (!launch) return null;
  const g = launch.game;
  const platform = g && g.platformId !== "manual" ? t(`platforms.${g.platformId}` as TKey) : null;
  const text =
    launch.phase === "running" ? t("moments.launchRunning") : launch.phase === "waiting" && platform ? t("moments.launchVia", { launcher: platform }) : t("game.starting");
  return (
    <div className="moment launch" data-phase={launch.phase} data-leaving={launch.leaving} role="status">
      <MomentBackdrop title={launch.title} path={g ? (g.backgroundPath ?? g.bannerPath ?? g.coverPath) : null} />
      <div className="launch-stage">
        <Ring />
        <div className="launch-cover">
          <div className="launch-float">
            <GameCover title={launch.title} path={g?.coverPath ?? null} banner={g?.bannerPath} rounded="rounded-2xl" className="text-[22px] shadow-[0_30px_80px_-12px_rgb(0_0_0/0.85)]" />
          </div>
        </div>
      </div>
      <div className="launch-text">
        <p className="line-clamp-2 text-[30px] leading-tight font-bold tracking-tight">{launch.title}</p>
        <p key={text} className="gv-fade-in mt-2 text-[15px] text-white/70">
          {text}
        </p>
      </div>
      <LoadingTip className="absolute inset-x-0 bottom-8 text-center text-white/60" />
    </div>
  );
}
