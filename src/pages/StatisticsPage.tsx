import { useEffect, useMemo, useState } from "react";
import { BarChart3, CalendarDays, Clock, Gamepad2, Hourglass, ListOrdered, PartyPopper, Table2, Timer, Trophy } from "lucide-react";
import { useLanguage, useT, type TKey } from "../i18n";
import { api } from "../lib/api";
import { isDemo } from "../lib/data";
import { addDays, daysBetween, keysBetween, labelFor, locale, presetRange, today } from "../lib/dates";
import { cn, formatHours, formatPlaytime, formatRelative } from "../lib/format";
import { useLibrary } from "../stores/library";
import { useNav } from "../stores/nav";
import { useSettings } from "../stores/settings";
import { toast } from "../stores/toast";
import { openYear, reviewYear } from "../stores/year";
import type { Bucket, Dashboard, SessionRow, StatsPreset, StatsRange } from "../types/api";
import { ActivityCalendar, PlaytimeBars, PointsTable, RankedBars, StatTile, type Point } from "../components/insights/Charts";
import { GameCover } from "../components/games/GameCover";
import { PlatformBadge } from "../components/games/PlatformBadge";
import { Button } from "../components/ui/Button";
import { EmptyState, Skeleton } from "../components/ui/Feedback";

type Unit = "day" | "week" | "month";
const PRESETS: StatsPreset[] = ["today", "7d", "30d", "90d", "12m", "all"];

function defaultUnit(range: StatsRange, firstKey: string | undefined): Unit {
  const from = range.from ?? firstKey ?? today();
  const days = daysBetween(from, range.to ?? today());
  return days <= 45 ? "day" : days <= 200 ? "week" : "month";
}

function points(buckets: Bucket[], unit: Unit, range: StatsRange, lang: string): Point[] {
  const byKey = new Map(buckets.map((b) => [b.key, b]));
  const from = range.from ?? buckets[0]?.key ?? today();
  const to = range.to ?? today();
  const keys = keysBetween(unit === "month" ? from.slice(0, 10) : from, to, unit);
  return keys.map((k) => ({
    key: k,
    label: labelFor(k, unit, lang),
    seconds: byKey.get(k)?.seconds ?? 0,
    sessions: byKey.get(k)?.sessions ?? 0,
  }));
}

export function StatisticsPage() {
  const t = useT();
  const lang = useLanguage();
  const preset = useSettings((s) => s.values.statsRange);
  const setSetting = useSettings((s) => s.set);
  const version = useLibrary((s) => s.version);
  const demo = useSettings((s) => s.values.demoMode);
  const [custom, setCustom] = useState<StatsRange | null>(null);
  const range = useMemo(() => custom ?? presetRange(preset), [custom, preset]);
  const [dash, setDash] = useState<Dashboard | null>(null);
  const [calendar, setCalendar] = useState<Bucket[]>([]);
  const [unit, setUnit] = useState<Unit | null>(null);
  const [asTable, setAsTable] = useState(false);
  const [error, setError] = useState(false);

  useEffect(() => {
    if (demo || isDemo()) return;
    let alive = true;
    setError(false);
    api
      .statsDashboard(range)
      .then((d) => alive && setDash(d))
      .catch((e) => {
        if (alive) setError(true);
        toast.error(e);
      });
    return () => {
      alive = false;
    };
  }, [range, version, demo]);

  useEffect(() => {
    if (demo || isDemo()) return;
    const end = today();
    api.statsCalendar({ from: addDays(end, -371), to: end }).then(setCalendar).catch(() => setCalendar([]));
  }, [version, demo]);

  if (demo) {
    return <EmptyState icon={<BarChart3 />} title={t("statsPage.title")} text={t("statsPage.demo")} />;
  }

  const effectiveUnit = unit ?? defaultUnit(range, dash?.daily[0]?.key);
  const series =
    dash == null
      ? []
      : points(effectiveUnit === "day" ? dash.daily : effectiveUnit === "week" ? dash.weekly : dash.monthly, effectiveUnit, range, lang);
  const calendarMap = new Map(calendar.map((b) => [b.key, { seconds: b.seconds, sessions: b.sessions }]));
  const hours: Point[] = Array.from({ length: 24 }, (_, h) => {
    const key = String(h).padStart(2, "0");
    const b = dash?.hours.find((x) => x.key === key);
    return { key, label: `${key}:00`, seconds: b?.seconds ?? 0, sessions: b?.sessions ?? 0 };
  });

  return (
    <div className="space-y-6 pb-10">
      <header className="flex flex-wrap items-end justify-between gap-4">
        <div>
          <h1 className="text-[26px] font-bold tracking-tight">{t("statsPage.title")}</h1>
          <p className="mt-1 text-sm text-fg-2">{t("statsPage.subtitle")}</p>
        </div>
        <div className="flex flex-wrap items-center gap-2">
          <Button size="sm" variant="primary" icon={<PartyPopper className="size-4" />} onClick={() => openYear()}>
            {t("year.open", { year: reviewYear() })}
          </Button>
          <div className="flex rounded-lg border border-line bg-card p-0.5 text-xs">
            {PRESETS.map((p) => (
              <button
                key={p}
                type="button"
                onClick={() => {
                  setCustom(null);
                  setUnit(null);
                  void setSetting("statsRange", p).catch(toast.error);
                }}
                className={cn("rounded-md px-2.5 py-1.5", !custom && preset === p ? "bg-elevated text-fg" : "text-muted hover:text-fg")}
              >
                {t(`statsPage.presets.${p}` as TKey)}
              </button>
            ))}
          </div>
          <div className={cn("flex items-center gap-1.5 rounded-lg border bg-card px-2 py-1 text-xs", custom ? "border-accent/50" : "border-line")}>
            <CalendarDays className="size-3.5 text-muted" />
            <input
              type="date"
              aria-label={t("statsPage.from")}
              value={custom?.from ?? range.from ?? ""}
              max={custom?.to ?? today()}
              onChange={(e) => {
                setUnit(null);
                setCustom({ from: e.target.value || null, to: custom?.to ?? range.to ?? today() });
              }}
              className="bg-transparent text-fg outline-none [color-scheme:inherit]"
            />
            <span className="text-muted">–</span>
            <input
              type="date"
              aria-label={t("statsPage.to")}
              value={custom?.to ?? range.to ?? today()}
              min={custom?.from ?? undefined}
              max={today()}
              onChange={(e) => {
                setUnit(null);
                setCustom({ from: custom?.from ?? range.from, to: e.target.value || today() });
              }}
              className="bg-transparent text-fg outline-none"
            />
          </div>
        </div>
      </header>

      {!dash && !error ? (
        <div className="grid grid-cols-2 gap-4 lg:grid-cols-6">
          {Array.from({ length: 6 }, (_, i) => (
            <Skeleton key={i} className="h-20 rounded-xl" />
          ))}
          <Skeleton className="col-span-full h-72 rounded-xl" />
        </div>
      ) : dash ? (
        <>
          <div className="grid grid-cols-2 gap-4 lg:grid-cols-3 2xl:grid-cols-6">
            <StatTile icon={<Clock />} label={t("statsPage.playtime")} value={formatHours(dash.playtimeSeconds, lang)} />
            <StatTile icon={<ListOrdered />} label={t("statsPage.sessions")} value={dash.sessionCount.toLocaleString(locale(lang))} />
            <StatTile icon={<Timer />} label={t("statsPage.average")} value={dash.sessionCount ? formatPlaytime(dash.averageSessionSeconds, lang) : "—"} />
            <StatTile icon={<Hourglass />} label={t("statsPage.longest")} value={dash.sessionCount ? formatPlaytime(dash.longestSessionSeconds, lang) : "—"} />
            <StatTile icon={<Gamepad2 />} label={t("statsPage.gamesPlayed")} value={String(dash.gamesPlayed)} />
            <StatTile icon={<CalendarDays />} label={t("statsPage.activeDays")} value={String(dash.activeDays)} />
          </div>

          <div className="grid grid-cols-1 gap-4 lg:grid-cols-2">
            <Highlight
              label={t("statsPage.mostPlayed")}
              game={dash.mostPlayed && { id: dash.mostPlayed.gameId, title: dash.mostPlayed.title, cover: dash.mostPlayed.coverPath, banner: dash.mostPlayed.bannerPath }}
              detail={dash.mostPlayed ? `${formatPlaytime(dash.mostPlayed.seconds, lang)} · ${t("statsPage.sessionsN", { n: dash.mostPlayed.sessions })}` : ""}
            />
            <Highlight
              label={t("statsPage.lastPlayed")}
              game={dash.lastPlayed && { id: dash.lastPlayed.gameId, title: dash.lastPlayed.title, cover: null, banner: null }}
              detail={dash.lastPlayed ? formatRelative(dash.lastPlayed.at, lang) : ""}
            />
          </div>

          <section className="rounded-xl border border-line bg-card p-5">
            <div className="mb-4 flex flex-wrap items-center justify-between gap-3">
              <h2 className="text-[15px] font-semibold">{t("statsPage.playtimeOverTime")}</h2>
              <div className="flex items-center gap-2">
                <div className="flex rounded-lg border border-line p-0.5 text-xs">
                  {(["day", "week", "month"] as Unit[]).map((u) => (
                    <button
                      key={u}
                      type="button"
                      onClick={() => setUnit(u)}
                      className={cn("rounded-md px-2.5 py-1", effectiveUnit === u ? "bg-elevated text-fg" : "text-muted hover:text-fg")}
                    >
                      {t(`statsPage.units.${u}` as TKey)}
                    </button>
                  ))}
                </div>
                <button
                  type="button"
                  onClick={() => setAsTable((v) => !v)}
                  aria-pressed={asTable}
                  className={cn("inline-flex items-center gap-1 rounded-lg border px-2 py-1 text-xs", asTable ? "border-accent/50 text-fg" : "border-line text-muted hover:text-fg")}
                >
                  <Table2 className="size-3.5" /> {t("statsPage.table")}
                </button>
              </div>
            </div>
            {dash.sessionCount === 0 ? (
              <EmptyState compact icon={<BarChart3 />} title={t("statsPage.emptyRange")} text={t("statsPage.emptyRangeHint")} />
            ) : asTable ? (
              <PointsTable data={series} labelHeader={t(`statsPage.units.${effectiveUnit}` as TKey)} />
            ) : (
              <PlaytimeBars data={series} />
            )}
          </section>

          <section className="rounded-xl border border-line bg-card p-5">
            <div className="mb-3 flex items-baseline justify-between">
              <h2 className="text-[15px] font-semibold">{t("statsPage.calendar")}</h2>
              <span className="text-xs text-muted">{t("statsPage.calendarHint")}</span>
            </div>
            <ActivityCalendar days={calendarMap} end={today()} />
          </section>

          <div className="grid grid-cols-1 gap-4 xl:grid-cols-3">
            <section className="rounded-xl border border-line bg-card p-5 xl:col-span-1">
              <h2 className="mb-4 text-[15px] font-semibold">{t("statsPage.topGames")}</h2>
              <TopGames dash={dash} />
            </section>
            <section className="rounded-xl border border-line bg-card p-5">
              <h2 className="mb-4 text-[15px] font-semibold">{t("statsPage.platforms")}</h2>
              <RankedBars
                empty={t("statsPage.noData")}
                items={dash.platforms.map((p) => ({
                  key: p.key,
                  label: (
                    <span className="inline-flex items-center gap-2">
                      <PlatformBadge platform={p.key as never} /> {t(`platforms.${p.key}` as TKey)}
                    </span>
                  ),
                  seconds: p.seconds,
                  detail: p.games === 1 ? t("statsPage.gameOne") : t("statsPage.gamesN", { n: p.games }),
                }))}
              />
            </section>
            <section className="rounded-xl border border-line bg-card p-5">
              <h2 className="mb-4 text-[15px] font-semibold">{t("statsPage.genres")}</h2>
              <RankedBars
                empty={t("statsPage.noGenres")}
                items={dash.genres.map((g) => ({ key: g.key, label: g.key, seconds: g.seconds, detail: g.games === 1 ? t("statsPage.gameOne") : t("statsPage.gamesN", { n: g.games }) }))}
              />
            </section>
          </div>

          <section className="rounded-xl border border-line bg-card p-5">
            <h2 className="mb-4 text-[15px] font-semibold">{t("statsPage.timeOfDay")}</h2>
            {dash.sessionCount === 0 ? <p className="py-6 text-center text-xs text-muted">{t("statsPage.noData")}</p> : <PlaytimeBars data={hours} height={180} />}
          </section>

          <LibraryTotals dash={dash} />
          <SessionHistory range={range} />
        </>
      ) : (
        <EmptyState icon={<BarChart3 />} title={t("errors.generic")} />
      )}
    </div>
  );
}

function Highlight({ label, game, detail }: { label: string; game: { id: number; title: string; cover: string | null; banner: string | null } | null; detail: string }) {
  const t = useT();
  const navigate = useNav((s) => s.navigate);
  return (
    <div className="flex items-center gap-4 rounded-xl border border-line bg-card px-4 py-3">
      <Trophy className="size-5 shrink-0 text-accent" />
      <div className="min-w-0 flex-1">
        <p className="text-xs text-muted">{label}</p>
        {game ? (
          <button type="button" onClick={() => navigate("game", game.id)} className="block max-w-full truncate text-[15px] font-semibold hover:underline">
            {game.title}
          </button>
        ) : (
          <p className="text-[15px] font-semibold text-muted">{t("common.none")}</p>
        )}
      </div>
      <span className="shrink-0 text-xs text-fg-2">{detail}</span>
    </div>
  );
}

function TopGames({ dash }: { dash: Dashboard }) {
  const t = useT();
  const lang = useLanguage();
  const navigate = useNav((s) => s.navigate);
  const max = Math.max(...dash.topGames.map((g) => g.seconds), 1);
  if (dash.topGames.length === 0) return <p className="py-6 text-center text-xs text-muted">{t("statsPage.noData")}</p>;
  return (
    <ol className="space-y-2">
      {dash.topGames.map((g, i) => (
        <li key={g.gameId}>
          <button type="button" onClick={() => navigate("game", g.gameId)} className="flex w-full items-center gap-3 rounded-lg p-1 text-left hover:bg-elevated/60">
            <span className="w-4 text-right text-xs text-muted tabular-nums">{i + 1}</span>
            <div className="w-8 shrink-0">
              <GameCover title={g.title} path={g.coverPath} banner={g.bannerPath} rounded="rounded" showTitle={false} className="text-[6px]" />
            </div>
            <div className="min-w-0 flex-1">
              <div className="flex items-baseline justify-between gap-2 text-xs">
                <span className="truncate font-medium">{g.title}</span>
                <span className="shrink-0 text-fg-2 tabular-nums">{formatPlaytime(g.seconds, lang)}</span>
              </div>
              <div className="mt-1 h-1.5 overflow-hidden rounded-full bg-elevated">
                <div className="h-full rounded-full bg-accent" style={{ width: `${(g.seconds / max) * 100}%` }} />
              </div>
            </div>
          </button>
        </li>
      ))}
    </ol>
  );
}

function LibraryTotals({ dash }: { dash: Dashboard }) {
  const t = useT();
  const lang = useLanguage();
  const l = dash.library;
  const rows: Array<[string, string]> = [
    [t("statsPage.allTime"), formatHours(l.effectiveSeconds, lang)],
    [t("statsPage.tracked"), formatHours(l.trackedSeconds, lang)],
    [t("statsPage.steamPlaytime"), l.externalSeconds > 0 ? formatHours(l.externalSeconds, lang) : "—"],
    [t("statsPage.totalGames"), String(l.totalGames)],
    [t("statsPage.installedGames"), String(l.installedGames)],
    [t("statsPage.totalSessions"), l.totalSessions.toLocaleString(locale(lang))],
  ];
  return (
    <section className="rounded-xl border border-line bg-card p-5">
      <h2 className="text-[15px] font-semibold">{t("statsPage.libraryTitle")}</h2>
      <dl className="mt-3 grid grid-cols-2 gap-x-8 gap-y-3 md:grid-cols-3 xl:grid-cols-6">
        {rows.map(([k, v]) => (
          <div key={k}>
            <dt className="text-xs text-muted">{k}</dt>
            <dd className="mt-0.5 text-lg font-semibold tabular-nums">{v}</dd>
          </div>
        ))}
      </dl>
      <p className="mt-3 text-[11.5px] text-muted">{t("statsPage.steamNote")}</p>
    </section>
  );
}

const PAGE = 50;

function SessionHistory({ range }: { range: StatsRange }) {
  const t = useT();
  const lang = useLanguage();
  const version = useLibrary((s) => s.version);
  const navigate = useNav((s) => s.navigate);
  const [rows, setRows] = useState<SessionRow[]>([]);
  const [total, setTotal] = useState(0);
  const [loading, setLoading] = useState(false);

  useEffect(() => {
    let alive = true;
    api
      .statsSessions(range, null, PAGE, 0)
      .then((p) => {
        if (!alive) return;
        setRows(p.rows);
        setTotal(p.total);
      })
      .catch(toast.error);
    return () => {
      alive = false;
    };
  }, [range, version]);

  const more = async () => {
    setLoading(true);
    try {
      const p = await api.statsSessions(range, null, PAGE, rows.length);
      setRows((r) => [...r, ...p.rows]);
      setTotal(p.total);
    } catch (e) {
      toast.error(e);
    } finally {
      setLoading(false);
    }
  };

  const fmt = (iso: string) =>
    new Date(iso).toLocaleString(locale(lang), { weekday: "short", day: "2-digit", month: "short", year: "numeric", hour: "2-digit", minute: "2-digit" });

  return (
    <section className="rounded-xl border border-line bg-card p-5">
      <div className="mb-3 flex items-baseline justify-between">
        <h2 className="text-[15px] font-semibold">{t("statsPage.history")}</h2>
        <span className="text-xs text-muted">{t("statsPage.sessionsN", { n: total })}</span>
      </div>
      {rows.length === 0 ? (
        <p className="py-6 text-center text-xs text-muted">{t("statsPage.noData")}</p>
      ) : (
        <div className="overflow-hidden rounded-lg border border-line">
          <table className="w-full text-left text-[13px]">
            <thead className="bg-elevated text-xs text-muted">
              <tr>
                <th className="px-3 py-2 font-medium">{t("statsPage.start")}</th>
                <th className="px-3 py-2 font-medium">{t("statsPage.game")}</th>
                <th className="px-3 py-2 font-medium">{t("statsPage.duration")}</th>
                <th className="px-3 py-2 font-medium">{t("statsPage.status")}</th>
              </tr>
            </thead>
            <tbody>
              {rows.map((r) => (
                <tr key={r.id} className="border-t border-line/70 hover:bg-elevated/40">
                  <td className="px-3 py-2 whitespace-nowrap text-fg-2">{fmt(r.startedAt)}</td>
                  <td className="px-3 py-2">
                    <button type="button" onClick={() => navigate("game", r.gameId)} className="inline-flex items-center gap-2 hover:underline">
                      <PlatformBadge platform={r.platformId} /> {r.title}
                    </button>
                  </td>
                  <td className="px-3 py-2 tabular-nums">{r.durationSeconds != null ? formatPlaytime(r.durationSeconds, lang) : "—"}</td>
                  <td className="px-3 py-2 text-xs text-muted">{t(`stats.status.${r.status}` as TKey)}</td>
                </tr>
              ))}
            </tbody>
          </table>
        </div>
      )}
      {rows.length < total && (
        <div className="mt-3 flex justify-center">
          <Button size="sm" variant="ghost" loading={loading} onClick={() => void more()}>
            {t("statsPage.loadMore")}
          </Button>
        </div>
      )}
    </section>
  );
}
