import { useEffect, useRef, useState } from "react";
import { Clock, Images, Info, Play, Sparkles, Trophy } from "lucide-react";
import { useLanguage, useT } from "../../i18n";
import { api, onEvent } from "../../lib/api";
import { locale } from "../../lib/dates";
import { cn, formatPlaytime } from "../../lib/format";
import { launchGame } from "../../lib/gameActions";
import { motionReduced } from "../../lib/vault";
import { closeCredits, useMoments, type Credits } from "../../stores/moments";
import { useNav } from "../../stores/nav";
import type { SessionSummary } from "../../types/api";
import { Thumb, Viewer } from "../../pages/GalleryPage";
import { GameCover } from "../games/GameCover";
import { AchievementIcon } from "../insights/AchievementParts";
import { Button } from "../ui/Button";
import { MomentBackdrop } from "./LaunchOverlay";

/** True once somebody is looking: after a game the window is often still in the background. */
export function useWatched(): boolean {
  const [seen, setSeen] = useState(() => document.hasFocus());
  useEffect(() => {
    if (seen) return;
    const on = () => setSeen(true);
    window.addEventListener("focus", on);
    window.addEventListener("pointermove", on, { once: true });
    return () => {
      window.removeEventListener("focus", on);
      window.removeEventListener("pointermove", on);
    };
  }, [seen]);
  return seen;
}

/** Playtime that runs up to its value. */
function Runtime({ seconds, go }: { seconds: number; go: boolean }) {
  const lang = useLanguage();
  const [shown, setShown] = useState(motionReduced() ? seconds : 0);
  useEffect(() => {
    if (!go || motionReduced()) return setShown(go ? seconds : 0);
    const start = performance.now();
    let raf = 0;
    const step = (now: number) => {
      const p = Math.min(1, (now - start) / 1100);
      setShown(seconds * (1 - Math.pow(1 - p, 3)));
      if (p < 1) raf = requestAnimationFrame(step);
    };
    raf = requestAnimationFrame(step);
    return () => cancelAnimationFrame(raf);
  }, [seconds, go]);
  return <>{formatPlaytime(Math.max(60, shown), lang)}</>;
}

const MAX_ACHIEVEMENTS = 4;
const MAX_PICTURES = 5;

/** The summary after playing: time, new achievements and screenshots of this round. */
export function SessionCredits() {
  const credits = useMoments((s) => s.credits);
  return credits ? <Card key={credits.sessionId} credits={credits} /> : null;
}

function Card({ credits }: { credits: Credits }) {
  const t = useT();
  const lang = useLanguage();
  const watched = useWatched();
  const navigate = useNav((s) => s.navigate);
  const [data, setData] = useState<SessionSummary | null>(null);
  const [picture, setPicture] = useState<number | null>(null);
  const panel = useRef<HTMLDivElement>(null);

  // Screenshots and achievements arrive a few seconds after the game was closed.
  useEffect(() => {
    let alive = true;
    const load = () =>
      api
        .sessionSummary(credits.sessionId)
        .then((d) => alive && setData(d))
        .catch(() => alive && closeCredits());
    void load();
    const stops = [onEvent("gv://achievements-changed", load), onEvent("gv://media-changed", load)];
    return () => {
      alive = false;
      stops.forEach((s) => void s.then((f) => f()));
    };
  }, [credits.sessionId]);

  useEffect(() => {
    if (picture != null) return;
    const onKey = (e: KeyboardEvent) => e.key === "Escape" && closeCredits();
    window.addEventListener("keydown", onKey);
    return () => window.removeEventListener("keydown", onKey);
  }, [picture]);
  useEffect(() => {
    if (data) panel.current?.focus();
  }, [data != null]); // eslint-disable-line react-hooks/exhaustive-deps

  if (!data) return null;
  const { game } = data;
  const clock = (iso: string) => new Date(iso).toLocaleTimeString(locale(lang), { hour: "2-digit", minute: "2-digit" });
  const more = data.achievements.length - MAX_ACHIEVEMENTS;
  const morePictures = data.mediaTotal - MAX_PICTURES;
  const goTo = () => {
    closeCredits();
    navigate("game", game.id);
  };
  let row = 0;
  const roll = () => ({ animationDelay: `${140 + row++ * 110}ms` });

  return (
    <div className="moment credits gv-fade-in" data-go={watched} onMouseDown={closeCredits}>
      <MomentBackdrop title={game.title} path={data.backgroundPath ?? game.bannerPath ?? game.coverPath} />
      <div className="relative flex h-full items-center justify-center p-6">
        <div
          ref={panel}
          role="dialog"
          aria-modal="true"
          aria-label={t("moments.creditsFor", { title: game.title })}
          tabIndex={-1}
          onMouseDown={(e) => e.stopPropagation()}
          className="credits-card flex max-h-full w-full max-w-[860px] gap-8 overflow-hidden rounded-3xl border border-white/12 bg-[rgb(13_14_19/0.72)] p-8 shadow-[0_40px_120px_-20px_rgb(0_0_0/0.9)] outline-none"
        >
          <div className="hidden w-[232px] shrink-0 self-start md:block">
            <GameCover title={game.title} path={game.coverPath} banner={game.bannerPath} rounded="rounded-2xl" className="credits-cover text-[18px] shadow-[0_22px_60px_-14px_rgb(0_0_0/0.9)]" />
          </div>
          <div className="flex min-w-0 flex-1 flex-col">
            <p className="credits-row text-[13px] font-semibold text-accent-2" style={roll()}>
              {t("moments.creditsKicker", { n: data.sessionCount })}
            </p>
            <h2 className="credits-row mt-0.5 line-clamp-2 text-[24px] leading-tight font-bold tracking-tight" style={roll()}>
              {game.title}
            </h2>
            <div className="credits-row mt-4" style={roll()}>
              <p className="text-[46px] leading-none font-extrabold tracking-tight tabular-nums">
                <Runtime seconds={data.seconds} go={watched} />
              </p>
              <p className="mt-2.5 flex flex-wrap items-center gap-x-3 gap-y-1.5 text-[13.5px] text-white/65">
                <span className="tabular-nums">
                  {t("moments.creditsWhen", { from: clock(data.startedAt), to: clock(data.endedAt) })}
                </span>
                <span className="inline-flex items-center gap-1.5">
                  <Clock className="size-3.5" />
                  {t("moments.creditsTotal", { time: formatPlaytime(game.playtimeSeconds, lang) })}
                </span>
                {data.record && (
                  <span className="inline-flex items-center gap-1.5 rounded-md bg-accent/25 px-2 py-0.5 font-medium text-white">
                    <Sparkles className="size-3.5" />
                    {t("moments.creditsRecord")}
                  </span>
                )}
              </p>
            </div>

            <div className="gv-no-scrollbar mt-6 min-h-0 flex-1 space-y-6 overflow-y-auto">
              {data.achievements.length > 0 && (
                <section className="credits-row" style={roll()}>
                  <h3 className="mb-3 flex items-baseline gap-2 text-sm font-semibold">
                    <Trophy className="size-4 translate-y-0.5 text-warning" />
                    {t(data.achievements.length === 1 ? "moments.creditsAchievement" : "moments.creditsAchievements", { n: data.achievements.length })}
                    <span className="text-xs font-normal text-white/50 tabular-nums">
                      {t("moments.creditsOf", { n: data.achievementsUnlocked, total: data.achievementsTotal })}
                    </span>
                  </h3>
                  <ul className="grid grid-cols-1 gap-x-5 gap-y-3 lg:grid-cols-2">
                    {data.achievements.slice(0, MAX_ACHIEVEMENTS).map((a) => (
                      <li key={a.id} className="flex min-w-0 items-center gap-3" title={a.description ?? undefined}>
                        <AchievementIcon a={a} size={40} />
                        <div className="min-w-0">
                          <p className="truncate text-[13.5px] font-medium">{a.title}</p>
                          <p className={cn("text-xs", (a.rarityPercent ?? 100) < 10 ? "text-warning" : "text-white/50")}>
                            {a.rarityPercent != null ? t("moments.creditsRarity", { p: a.rarityPercent.toLocaleString(locale(lang), { maximumFractionDigits: 1 }) }) : a.description}
                          </p>
                        </div>
                      </li>
                    ))}
                  </ul>
                  {more > 0 && <p className="mt-3 text-xs text-white/50">{t(more === 1 ? "moments.creditsMoreOne" : "moments.creditsMore", { n: more })}</p>}
                </section>
              )}
              {data.media.length > 0 && (
                <section className="credits-row" style={roll()}>
                  <h3 className="mb-3 flex items-center gap-2 text-sm font-semibold">
                    <Images className="size-4 text-info" />
                    {t(data.mediaTotal === 1 ? "moments.creditsPicture" : "moments.creditsPictures", { n: data.mediaTotal })}
                  </h3>
                  <div className="grid grid-cols-5 gap-2">
                    {data.media.slice(0, MAX_PICTURES).map((m, i) => (
                      <button
                        key={m.id}
                        type="button"
                        aria-label={t("moments.openPicture", { n: i + 1 })}
                        onClick={() => setPicture(i)}
                        className="relative aspect-video overflow-hidden rounded-lg ring-1 ring-white/12 transition-transform duration-150 hover:scale-[1.04] hover:ring-white/40"
                      >
                        <Thumb item={m} className="size-full" />
                        {i === MAX_PICTURES - 1 && morePictures > 0 && (
                          <span className="absolute inset-0 flex items-center justify-center bg-black/60 text-sm font-semibold">+{morePictures + 1}</span>
                        )}
                      </button>
                    ))}
                  </div>
                </section>
              )}
            </div>

            <div className="credits-row mt-7 flex flex-wrap items-center gap-2" style={roll()}>
              <Button variant="primary" onClick={closeCredits}>
                {t("moments.creditsDone")}
              </Button>
              <Button variant="ghost" className="text-white/75 hover:bg-white/10 hover:text-white" icon={<Info className="size-4" />} onClick={goTo}>
                {t("moments.creditsGame")}
              </Button>
              <Button
                variant="ghost"
                className="text-white/75 hover:bg-white/10 hover:text-white"
                icon={<Play className="size-4 fill-current" />}
                onClick={() => {
                  closeCredits();
                  void launchGame(game);
                }}
              >
                {t("moments.creditsAgain")}
              </Button>
            </div>
          </div>
        </div>
      </div>
      {picture != null && data.media[picture] && (
        <div onMouseDown={(e) => e.stopPropagation()}>
          <Viewer
            items={data.media}
            index={picture}
            onIndex={setPicture}
            onClose={() => setPicture(null)}
            onChange={(m) => setData((d) => d && { ...d, media: d.media.map((x) => (x.id === m.id ? m : x)) })}
            onRemoved={(id) => {
              setPicture(null);
              setData((d) => d && { ...d, media: d.media.filter((x) => x.id !== id), mediaTotal: d.mediaTotal - 1 });
            }}
          />
        </div>
      )}
    </div>
  );
}
