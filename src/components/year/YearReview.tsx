import { useCallback, useEffect, useMemo, useRef, useState, type ReactNode } from "react";
import { createPortal } from "react-dom";
import { ChevronLeft, ChevronRight, ClipboardCopy, FolderOpen, ImageDown, Pause, Play, X } from "lucide-react";
import { useLanguage, useT, type TKey } from "../../i18n";
import { api } from "../../lib/api";
import { toBase64 } from "../../lib/canvas";
import { locale, parseDay } from "../../lib/dates";
import { cn, formatPlaytime } from "../../lib/format";
import { useLogo } from "../../lib/logo";
import { motionReduced } from "../../lib/vault";
import { drawYearPicture, type PictureTexts } from "../../lib/yearPicture";
import { useSettings } from "../../stores/settings";
import { toast } from "../../stores/toast";
import { closeYear, openYear, useYear } from "../../stores/year";
import type { Bucket, YearReview as Review } from "../../types/api";
import { GameCover } from "../games/GameCover";
import { Button } from "../ui/Button";

const SLIDE_MS = 8000;

/** "Nachteule" and friends, by the hour played most. */
function dayPart(hour: number): "night" | "morning" | "afternoon" | "evening" {
  if (hour >= 22 || hour < 5) return "night";
  if (hour < 11) return "morning";
  return hour < 18 ? "afternoon" : "evening";
}

/** Counts up to a number once the slide is shown. */
function CountUp({ to, className }: { to: number; className?: string }) {
  const lang = useLanguage();
  const [v, setV] = useState(motionReduced() ? to : 0);
  useEffect(() => {
    if (motionReduced()) return setV(to);
    let frame = 0;
    const start = performance.now();
    const step = (now: number) => {
      const p = Math.min(1, (now - start) / 1400);
      setV(to * (1 - Math.pow(1 - p, 4)));
      if (p < 1) frame = requestAnimationFrame(step);
    };
    frame = requestAnimationFrame(step);
    return () => cancelAnimationFrame(frame);
  }, [to]);
  const digits = to > 0 && to < 10 && !Number.isInteger(to) ? 1 : 0;
  return <span className={cn("tabular-nums", className)}>{v.toLocaleString(locale(lang), { minimumFractionDigits: digits, maximumFractionDigits: digits })}</span>;
}

/** One hue, thin bars, the strongest month is labelled. */
function Months({ months }: { months: Bucket[] }) {
  const lang = useLanguage();
  const max = Math.max(...months.map((m) => m.seconds), 1);
  const best = months.findIndex((m) => m.seconds === max);
  const name = (i: number, style: "short" | "long") => new Date(2026, i, 1).toLocaleDateString(locale(lang), { month: style });
  return (
    <div className="flex h-56 items-end gap-3 border-b border-white/20">
      {months.map((m, i) => {
        const text = `${name(i, "long")}: ${formatPlaytime(m.seconds, lang)}`;
        return (
          <div key={m.key} title={text} aria-label={text} role="img" className="group relative flex h-full flex-1 flex-col items-center justify-end">
            <span className={cn("mb-1.5 text-[12px] font-semibold whitespace-nowrap text-white transition-opacity", i !== best && "opacity-0 group-hover:opacity-100")}>
              {m.seconds > 0 ? formatPlaytime(m.seconds, lang) : ""}
            </span>
            <span
              className="gv-year-bar w-full max-w-9 rounded-t-[4px]"
              style={{ height: `${m.seconds > 0 ? Math.max(1.5, (m.seconds / max) * 78) : 0}%`, background: "color-mix(in oklab, var(--gv-accent) 62%, white)", animationDelay: `${200 + i * 45}ms` }}
            />
            <span className="absolute -bottom-7 text-[12px] text-white/65">{name(i, "short").replace(".", "")}</span>
          </div>
        );
      })}
    </div>
  );
}

function Fact({ label, value, detail, delay }: { label: string; value: ReactNode; detail?: ReactNode; delay: number }) {
  return (
    <div className="gv-year-rise rounded-2xl border border-white/12 bg-white/7 px-6 py-5" style={{ animationDelay: `${delay}ms` }}>
      <p className="text-[13px] text-white/65">{label}</p>
      <p className="mt-1 text-[28px] leading-tight font-bold">{value}</p>
      {detail && <p className="mt-1 truncate text-sm text-white/70">{detail}</p>}
    </div>
  );
}

const Big = ({ children, delay = 0 }: { children: ReactNode; delay?: number }) => (
  <h2 className="gv-year-rise text-[44px] leading-[1.12] font-bold tracking-tight text-balance" style={{ animationDelay: `${delay}ms` }}>
    {children}
  </h2>
);

const Small = ({ children, delay = 300 }: { children: ReactNode; delay?: number }) => (
  <p className="gv-year-rise mt-5 max-w-2xl text-lg leading-relaxed text-white/75" style={{ animationDelay: `${delay}ms` }}>
    {children}
  </p>
);

export function YearReview() {
  const year = useYear((s) => s.year);
  return year == null ? null : <Story key={year} year={year} />;
}

function Story({ year }: { year: number }) {
  const t = useT();
  const logo = useLogo();
  const lang = useLanguage();
  const name = useSettings((s) => s.values.profileName);
  const [r, setR] = useState<Review | null>(null);
  const [i, setI] = useState(0);
  const [paused, setPaused] = useState(motionReduced());

  useEffect(() => {
    api
      .yearReview(year)
      .then(setR)
      .catch((e) => {
        toast.error(e);
        closeYear();
      });
  }, [year]);

  const day = useCallback((d: string) => parseDay(d).toLocaleDateString(locale(lang), { day: "numeric", month: "long" }), [lang]);
  const hours = r ? r.seconds / 3600 : 0;
  /** Counting started during this year – then the numbers do not cover all of it. */
  const since = r?.trackedSince && r.trackedSince > `${year}-01-07` ? day(r.trackedSince) : null;
  const weekday = (n: number) => new Date(2026, 0, 4 + n).toLocaleDateString(locale(lang), { weekday: "long" });

  const slides = useMemo<Array<{ id: string; body: ReactNode }>>(() => {
    if (!r) return [];
    if (r.seconds === 0 && r.achievements === 0) {
      return [{ id: "empty", body: <><Big>{t("year.emptyTitle", { year })}</Big><Small>{t("year.emptyText")}</Small></> }];
    }
    const list: Array<{ id: string; body: ReactNode }> = [
      {
        id: "intro",
        body: (
          <>
            <p className="gv-year-rise text-2xl font-semibold text-white/80">{t("year.introKicker", { name })}</p>
            <p className="gv-year-rise mt-1 text-[min(30vh,240px)] leading-[0.95] font-extrabold tracking-tighter" style={{ animationDelay: "160ms" }}>
              {year}
            </p>
            <Small delay={500}>{since ? t("year.since", { date: since }) : t("year.introText")}</Small>
          </>
        ),
      },
    ];
    if (r.seconds > 0) {
      list.push({
        id: "time",
        body: (
          <>
            <p className="gv-year-rise text-xl text-white/75">{t("year.timeKicker")}</p>
            <p className="mt-1 flex flex-wrap items-baseline gap-x-5">
              <CountUp to={hours >= 10 ? Math.round(hours) : Math.round(hours * 10) / 10} className="text-[min(26vh,200px)] leading-none font-extrabold tracking-tighter" />
              <span className="gv-year-rise text-4xl font-bold" style={{ animationDelay: "250ms" }}>{t("year.hours")}</span>
            </p>
            <Small delay={650}>
              {hours >= 24 ? `${t("year.asDays", { days: (hours / 24).toLocaleString(locale(lang), { maximumFractionDigits: 1 }) })} ` : ""}
              {t("year.timeText", { sessions: r.sessions, days: r.activeDays, games: r.gamesPlayed })}
            </Small>
          </>
        ),
      });
    }
    if (r.topGames.length > 0) {
      const [first, ...rest] = r.topGames;
      list.push({
        id: "top",
        body: (
          <div className="flex flex-wrap items-center gap-14">
            <div className="gv-year-rise w-[min(32vh,270px)] shrink-0 drop-shadow-2xl" style={{ animationDelay: "120ms" }}>
              <GameCover title={first!.title} path={first!.coverPath} banner={first!.bannerPath} className="text-[24px] ring-1 ring-white/20" />
            </div>
            <div className="min-w-72 flex-1">
              <p className="gv-year-rise text-xl text-white/75">{t("year.topKicker")}</p>
              <Big delay={150}>{first!.title}</Big>
              <p className="gv-year-rise mt-2 text-xl text-white/80" style={{ animationDelay: "250ms" }}>{formatPlaytime(first!.seconds, lang)}</p>
              <ol className="mt-7 space-y-3" start={2}>
                {rest.map((g, n) => (
                  <li key={g.gameId} className="gv-year-rise flex items-center gap-4" style={{ animationDelay: `${450 + n * 110}ms` }}>
                    <span className="w-5 text-lg font-bold text-white/50">{n + 2}</span>
                    <span className="w-9 shrink-0">
                      <GameCover title={g.title} path={g.coverPath} banner={g.bannerPath} rounded="rounded-md" showTitle={false} className="text-[8px]" />
                    </span>
                    <span className="min-w-0 flex-1 truncate text-lg font-semibold">{g.title}</span>
                    <span className="shrink-0 text-white/70">{formatPlaytime(g.seconds, lang)}</span>
                  </li>
                ))}
              </ol>
            </div>
          </div>
        ),
      });
    }
    if (r.longest) {
      list.push({
        id: "records",
        body: (
          <>
            <Big>{t("year.recordsTitle")}</Big>
            <div className="mt-9 grid max-w-3xl grid-cols-2 gap-4">
              <Fact delay={200} label={t("year.longest")} value={formatPlaytime(r.longest.seconds, lang)} detail={`${r.longest.title} · ${new Date(r.longest.startedAt).toLocaleDateString(locale(lang), { day: "numeric", month: "long" })}`} />
              {r.busiestDay && <Fact delay={310} label={t("year.busiest")} value={day(r.busiestDay.key)} detail={formatPlaytime(r.busiestDay.seconds, lang)} />}
              {r.streakDays > 1 && <Fact delay={420} label={t("year.streak")} value={t("year.streakDays", { n: r.streakDays })} detail={t("year.streakText")} />}
              {r.topGenre && <Fact delay={530} label={t("year.genre")} value={r.topGenre.key} detail={formatPlaytime(r.topGenre.seconds, lang)} />}
              {r.completedGames > 0 && <Fact delay={640} label={t("year.completed")} value={r.completedGames} detail={t("year.completedText")} />}
              {r.screenshots > 0 && <Fact delay={750} label={t("year.screenshots")} value={r.screenshots.toLocaleString(locale(lang))} detail={t("year.screenshotsText")} />}
            </div>
          </>
        ),
      });
      list.push({
        id: "when",
        body: (
          <>
            <Big>{r.favoriteHour != null ? t(`year.part.${dayPart(r.favoriteHour)}` as TKey) : t("year.monthsTitle")}</Big>
            <Small delay={150}>
              {r.favoriteHour != null && r.favoriteWeekday != null && t("year.whenText", { from: r.favoriteHour, to: (r.favoriteHour + 1) % 24, weekday: weekday(r.favoriteWeekday) })}
            </Small>
            <div className="mt-10 mb-8 max-w-3xl">
              <Months months={r.months} />
            </div>
          </>
        ),
      });
    }
    if (r.achievements > 0) {
      list.push({
        id: "achievements",
        body: (
          <>
            <p className="gv-year-rise text-xl text-white/75">{t("year.achievementsKicker")}</p>
            <p className="mt-1 flex flex-wrap items-baseline gap-x-5">
              <CountUp to={r.achievements} className="text-[min(24vh,180px)] leading-none font-extrabold tracking-tighter" />
              <span className="gv-year-rise text-4xl font-bold" style={{ animationDelay: "250ms" }}>{t("year.achievements")}</span>
            </p>
            <div className="mt-8 grid max-w-3xl grid-cols-2 gap-4">
              {r.rarest && (
                <Fact
                  delay={500}
                  label={t("year.rarest")}
                  value={
                    <span className="flex items-center gap-3 text-[20px]">
                      {r.rarest.iconUrl && <img src={r.rarest.iconUrl} alt="" referrerPolicy="no-referrer" className="size-11 rounded-md" />}
                      <span className="line-clamp-2">{r.rarest.title}</span>
                    </span>
                  }
                  detail={t("year.rarestText", { game: r.rarest.gameTitle, percent: r.rarest.percent.toLocaleString(locale(lang), { maximumFractionDigits: 1 }) })}
                />
              )}
              {r.perfectGames > 0 && <Fact delay={620} label={t("year.perfect")} value={r.perfectGames} detail={t("year.perfectText")} />}
            </div>
          </>
        ),
      });
    }
    list.push({ id: "share", body: <Share r={r} since={since} /> });
    return list;
  }, [r, t, lang, name, year, since, hours, day]);

  const last = slides.length - 1;
  const go = useCallback((d: number) => setI((cur) => Math.max(0, Math.min(last, cur + d))), [last]);

  useEffect(() => {
    if (paused || !r || i >= last) return;
    const timer = setTimeout(() => go(1), SLIDE_MS);
    return () => clearTimeout(timer);
  }, [i, last, paused, r, go]);

  useEffect(() => {
    const onKey = (e: KeyboardEvent) => {
      if (e.key === "Escape") closeYear();
      else if (e.key === "ArrowRight" || e.key === "Enter") go(1);
      else if (e.key === "ArrowLeft") go(-1);
      else if (e.key === " ") setPaused((p) => !p);
      else return;
      e.preventDefault();
      e.stopPropagation();
    };
    window.addEventListener("keydown", onKey, true);
    return () => window.removeEventListener("keydown", onKey, true);
  }, [go]);

  return createPortal(
    <div role="dialog" aria-modal aria-label={t("year.title", { year })} className="gv-fade-in gv-year fixed inset-0 z-[120] flex flex-col overflow-hidden text-white" data-slide={i % 5}>
      <div className="gv-year-blob gv-year-blob-a" />
      <div className="gv-year-blob gv-year-blob-b" />
      <div className="relative flex items-center gap-1.5 px-7 pt-6" data-tauri-drag-region>
        {slides.map((s, n) => (
          <button key={s.id} type="button" onClick={() => setI(n)} aria-label={`${n + 1} / ${slides.length}`} aria-current={n === i} className="h-4 flex-1">
            <span className="block h-[3px] overflow-hidden rounded-full bg-white/22">
              <span
                key={`${n}-${i}-${paused}`}
                className="block h-full rounded-full bg-white"
                style={n < i || (n === i && (paused || n === last)) ? { width: "100%" } : n === i ? { animation: `gv-year-bar ${SLIDE_MS}ms linear both` } : { width: 0 }}
              />
            </span>
          </button>
        ))}
        <button type="button" onClick={() => setPaused((p) => !p)} title={paused ? t("year.play") : t("year.pause")} aria-label={paused ? t("year.play") : t("year.pause")} className="ml-3 rounded-lg p-2 text-white/75 hover:bg-white/12 hover:text-white">
          {paused ? <Play className="size-4.5" /> : <Pause className="size-4.5" />}
        </button>
        <button type="button" onClick={closeYear} title={t("common.close")} aria-label={t("common.close")} className="rounded-lg p-2 text-white/75 hover:bg-white/12 hover:text-white">
          <X className="size-5" />
        </button>
      </div>
      {r && r.years.length > 1 && (
        <div className="relative flex gap-1.5 px-7 pt-1">
          {r.years.map((y) => (
            <button key={y} type="button" onClick={() => openYear(y)} className={cn("rounded-full px-3 py-1 text-[13px] font-medium", y === year ? "bg-white/20" : "text-white/65 hover:bg-white/10")}>
              {y}
            </button>
          ))}
        </div>
      )}
      <div key={slides[i]?.id ?? "load"} className="relative mx-auto flex min-h-0 w-full max-w-5xl flex-1 flex-col justify-center overflow-y-auto px-16 py-8" aria-live="polite">
        {slides[i]?.body}
      </div>
      <div className="relative flex items-center justify-between px-7 pb-6">
        <button type="button" onClick={() => go(-1)} disabled={i === 0} aria-label={t("year.back")} title={t("year.back")} className="rounded-full p-3 text-white/80 hover:bg-white/12 disabled:opacity-0">
          <ChevronLeft className="size-6" />
        </button>
        <span className="flex items-center gap-2 text-[12px] font-semibold tracking-[0.16em] text-white/50">
          <img src={logo} alt="" className="size-5 rounded" /> GAMEVAULT
        </span>
        <button type="button" onClick={() => go(1)} disabled={i >= last} aria-label={t("year.next")} title={t("year.next")} className="rounded-full p-3 text-white/80 hover:bg-white/12 disabled:opacity-0">
          <ChevronRight className="size-6" />
        </button>
      </div>
    </div>,
    document.body,
  );
}

/** Last slide: the picture to share. */
function Share({ r, since }: { r: Review; since: string | null }) {
  const t = useT();
  const lang = useLanguage();
  const name = useSettings((s) => s.values.profileName);
  const accent = useSettings((s) => s.values.accentColor);
  const logo = useLogo();
  const canvas = useRef<HTMLCanvasElement>(null);
  const [ready, setReady] = useState(false);
  const [saved, setSaved] = useState<string | null>(null);
  const [busy, setBusy] = useState(false);

  useEffect(() => {
    const h = r.seconds / 3600;
    const n = (v: number, d = 0) => v.toLocaleString(locale(lang), { maximumFractionDigits: d });
    const text: PictureTexts = {
      title: t("year.pictureTitle"),
      hours: n(h, h < 10 ? 1 : 0),
      hoursLabel: t("year.pictureHours", { games: r.gamesPlayed }),
      topTitle: t("year.pictureTop"),
      gameTimes: r.topGames.map((g) => formatPlaytime(g.seconds, lang)),
      tiles: [
        ...(r.longest ? [{ label: t("year.longest"), value: formatPlaytime(r.longest.seconds, lang), detail: r.longest.title }] : []),
        { label: t("year.pictureDays"), value: n(r.activeDays), detail: r.streakDays > 1 ? t("year.pictureStreak", { n: r.streakDays }) : undefined },
        ...(r.achievements > 0 ? [{ label: t("year.achievements"), value: n(r.achievements), detail: r.perfectGames > 0 ? t("year.picturePerfect", { n: r.perfectGames }) : undefined }] : []),
        ...(r.topGenre ? [{ label: t("year.genre"), value: r.topGenre.key, detail: formatPlaytime(r.topGenre.seconds, lang) }] : []),
      ],
      footer: since ? t("year.pictureSince", { date: since }) : t("year.pictureFooter"),
      name,
    };
    let alive = true;
    if (canvas.current) void drawYearPicture(canvas.current, r, text, accent, logo).then(() => alive && setReady(true));
    return () => {
      alive = false;
    };
  }, [r, t, lang, name, accent, since, logo]);

  const save = async () => {
    if (!canvas.current) return;
    if (saved) return void api.pictureReveal(saved).catch(toast.error);
    setBusy(true);
    try {
      setSaved(await api.pictureSave(t("year.fileName", { year: r.year }), toBase64(canvas.current)));
      toast.success(t("year.saved"));
    } catch (e) {
      toast.error(e);
    } finally {
      setBusy(false);
    }
  };
  const copy = () => {
    canvas.current?.toBlob((blob) => {
      if (!blob) return;
      navigator.clipboard
        .write([new ClipboardItem({ "image/png": blob })])
        .then(() => toast.success(t("year.copied")))
        .catch(() => toast.warning(t("year.copyFailed")));
    }, "image/png");
  };

  return (
    <div className="flex items-center justify-center gap-14">
      <canvas ref={canvas} aria-label={t("year.title", { year: r.year })} role="img" className="gv-year-rise h-[min(66vh,640px)] w-auto rounded-2xl shadow-2xl ring-1 ring-white/15" />
      <div className="max-w-xs">
        <Big delay={200}>{t("year.shareTitle")}</Big>
        <Small delay={350}>{t("year.shareText")}</Small>
        <div className="gv-year-rise mt-7 flex flex-col items-start gap-3" style={{ animationDelay: "480ms" }}>
          <Button size="lg" variant="primary" disabled={!ready} loading={busy} icon={saved ? <FolderOpen className="size-4.5" /> : <ImageDown className="size-4.5" />} onClick={() => void save()}>
            {saved ? t("year.showFile") : t("year.save")}
          </Button>
          <Button size="lg" disabled={!ready} icon={<ClipboardCopy className="size-4.5" />} onClick={copy}>
            {t("year.copy")}
          </Button>
        </div>
      </div>
    </div>
  );
}
