// Chart building blocks for statistics. One measure per chart, one hue
// (the accent color), recessive grid, hover tooltips. Identity is carried
// by text labels – never by color alone.

import { useMemo, useState, type ReactNode } from "react";
import { Bar, BarChart, CartesianGrid, ResponsiveContainer, Tooltip, XAxis, YAxis } from "recharts";
import { useLanguage, useT } from "../../i18n";
import { addDays, locale, parseDay, toDay, weekStart } from "../../lib/dates";
import { cn, formatHours, formatPlaytime } from "../../lib/format";
import { uiZoom } from "../../lib/zoom";

export interface Point {
  key: string;
  label: string;
  seconds: number;
  sessions: number;
}

function ChartTooltip({ active, payload }: { active?: boolean; payload?: Array<{ payload: Point }> }) {
  const t = useT();
  const lang = useLanguage();
  const p = payload?.[0]?.payload;
  if (!active || !p) return null;
  return (
    <div className="rounded-lg border border-line bg-elevated px-3 py-2 text-xs shadow-gv">
      <p className="font-medium text-fg">{p.label}</p>
      <p className="mt-0.5 text-fg-2">{formatPlaytime(p.seconds, lang)}</p>
      <p className="text-muted">{t("statsPage.sessionsN", { n: p.sessions })}</p>
    </div>
  );
}

/** Vertical bars of playtime per period. */
export function PlaytimeBars({ data, height = 240 }: { data: Point[]; height?: number }) {
  const lang = useLanguage();
  const max = Math.max(...data.map((d) => d.seconds), 0);
  // Round steps: whole hours for longer playtimes, 15/30 minutes below.
  const steps = [900, 1800, 3600, 7200, 3 * 3600, 5 * 3600, 10 * 3600, 25 * 3600, 50 * 3600, 100 * 3600, 250 * 3600];
  const step = steps.find((s) => max / s <= 5) ?? steps[steps.length - 1]!;
  const top = Math.max(step, Math.ceil(max / step) * step);
  const ticks = Array.from({ length: Math.round(top / step) + 1 }, (_, i) => i * step);
  const tick = (v: number) => (v === 0 ? "0" : v >= 3600 ? formatHours(v, lang) : formatPlaytime(v, lang));
  return (
    <div style={{ height }} className="w-full text-[11px]">
      <ResponsiveContainer width="100%" height="100%">
        <BarChart data={data} margin={{ top: 8, right: 4, bottom: 0, left: 4 }} barCategoryGap="22%">
          <CartesianGrid vertical={false} stroke="var(--gv-line)" strokeDasharray="0" />
          <XAxis
            dataKey="label"
            tickLine={false}
            axisLine={{ stroke: "var(--gv-line-strong)" }}
            tick={{ fill: "var(--gv-muted)" }}
            interval="preserveStartEnd"
            minTickGap={18}
          />
          <YAxis
            ticks={ticks}
            domain={[0, top]}
            tickFormatter={tick}
            tickLine={false}
            axisLine={false}
            tick={{ fill: "var(--gv-muted)" }}
            width={64}
            allowDecimals={false}
          />
          <Tooltip content={<ChartTooltip />} cursor={{ fill: "var(--gv-elevated)", opacity: 0.6 }} isAnimationActive={false} />
          <Bar dataKey="seconds" fill="var(--gv-accent)" radius={[4, 4, 0, 0]} maxBarSize={36} isAnimationActive={false} />
        </BarChart>
      </ResponsiveContainer>
    </div>
  );
}

/** The same data as a table – for screen readers and exact values. */
export function PointsTable({ data, labelHeader }: { data: Point[]; labelHeader: string }) {
  const t = useT();
  const lang = useLanguage();
  const rows = data.filter((d) => d.seconds > 0);
  return (
    <div className="max-h-64 overflow-y-auto rounded-lg border border-line">
      <table className="w-full text-left text-xs">
        <thead className="sticky top-0 bg-elevated text-muted">
          <tr>
            <th className="px-3 py-2 font-medium">{labelHeader}</th>
            <th className="px-3 py-2 font-medium">{t("statsPage.playtime")}</th>
            <th className="px-3 py-2 font-medium">{t("statsPage.sessions")}</th>
          </tr>
        </thead>
        <tbody>
          {rows.map((r) => (
            <tr key={r.key} className="border-t border-line/70">
              <td className="px-3 py-1.5">{r.label}</td>
              <td className="px-3 py-1.5">{formatPlaytime(r.seconds, lang)}</td>
              <td className="px-3 py-1.5">{r.sessions}</td>
            </tr>
          ))}
          {rows.length === 0 && (
            <tr>
              <td colSpan={3} className="px-3 py-4 text-center text-muted">
                {t("statsPage.noData")}
              </td>
            </tr>
          )}
        </tbody>
      </table>
    </div>
  );
}

/** Horizontal magnitude bars with direct labels (platforms, genres …). */
export function RankedBars({
  items,
  empty,
}: {
  items: Array<{ key: string; label: ReactNode; seconds: number; detail?: string }>;
  empty: string;
}) {
  const lang = useLanguage();
  const max = Math.max(...items.map((i) => i.seconds), 1);
  if (items.length === 0) return <p className="py-6 text-center text-xs text-muted">{empty}</p>;
  return (
    <ul className="space-y-2.5">
      {items.map((i) => (
        <li key={i.key} title={`${typeof i.label === "string" ? i.label : i.key}: ${formatPlaytime(i.seconds, lang)}${i.detail ? ` · ${i.detail}` : ""}`}>
          <div className="mb-1 flex items-baseline justify-between gap-3 text-xs">
            <span className="min-w-0 truncate text-fg">{i.label}</span>
            <span className="shrink-0 text-fg-2 tabular-nums">{formatPlaytime(i.seconds, lang)}</span>
          </div>
          <div className="h-2 overflow-hidden rounded-full bg-elevated">
            <div className="h-full rounded-full bg-accent" style={{ width: `${Math.max((i.seconds / max) * 100, 1.5)}%` }} />
          </div>
          {i.detail && <p className="mt-0.5 text-[10.5px] text-muted">{i.detail}</p>}
        </li>
      ))}
    </ul>
  );
}

const LEVEL_MIX = [0, 28, 50, 75, 100];

function level(seconds: number, max: number): number {
  if (seconds <= 0) return 0;
  const r = seconds / Math.max(max, 1);
  return r > 0.75 ? 4 : r > 0.45 ? 3 : r > 0.2 ? 2 : 1;
}

function cellColor(l: number): string {
  return l === 0 ? "var(--gv-elevated)" : `color-mix(in oklab, var(--gv-accent) ${LEVEL_MIX[l]}%, var(--gv-card))`;
}

/** GitHub-style activity calendar for the last 53 weeks (one hue, light → dark). */
export function ActivityCalendar({ days, end }: { days: Map<string, { seconds: number; sessions: number }>; end: string }) {
  const t = useT();
  const lang = useLanguage();
  const [hover, setHover] = useState<{ day: string; x: number; y: number } | null>(null);
  const weeks = useMemo(() => {
    const lastWeek = weekStart(end);
    const first = addDays(lastWeek, -52 * 7);
    return Array.from({ length: 53 }, (_, w) => Array.from({ length: 7 }, (_, d) => addDays(first, w * 7 + d)));
  }, [end]);
  const max = Math.max(...[...days.values()].map((v) => v.seconds), 0);
  const weekdayNames = [0, 2, 4].map((i) =>
    new Date(2024, 0, 1 + i).toLocaleDateString(locale(lang), { weekday: "short" }),
  );

  return (
    <div className="relative">
      <div className="flex gap-2 overflow-x-auto pb-1">
        <div className="mt-4 grid shrink-0 grid-rows-7 gap-[3px] text-[9.5px] text-muted">
          {[0, 1, 2, 3, 4, 5, 6].map((r) => (
            <span key={r} className="h-[11px] leading-[11px]">
              {r % 2 === 0 ? weekdayNames[r / 2] : ""}
            </span>
          ))}
        </div>
        <div>
          <div className="mb-1 flex h-3 gap-[3px] text-[9.5px] text-muted">
            {weeks.map((w, i) => {
              const d = parseDay(w[0]!);
              const show = d.getDate() <= 7;
              return (
                <span key={i} className="w-[11px] overflow-visible whitespace-nowrap">
                  {show ? d.toLocaleDateString(locale(lang), { month: "short" }) : ""}
                </span>
              );
            })}
          </div>
          <div className="flex gap-[3px]" onMouseLeave={() => setHover(null)}>
            {weeks.map((w, i) => (
              <div key={i} className="grid grid-rows-7 gap-[3px]">
                {w.map((day) => {
                  const v = days.get(day);
                  const future = day > end;
                  return (
                    <div
                      key={day}
                      role="img"
                      aria-label={`${parseDay(day).toLocaleDateString(locale(lang))}: ${v ? formatPlaytime(v.seconds, lang) : t("statsPage.noPlay")}`}
                      onMouseEnter={(e) => {
                        const r = e.currentTarget.getBoundingClientRect();
                        const host = e.currentTarget.closest(".relative")!.getBoundingClientRect();
                        const z = uiZoom();
                        setHover({ day, x: (r.left - host.left + r.width / 2) / z, y: (r.top - host.top) / z });
                      }}
                      className={cn("size-[11px] rounded-[2px]", future && "opacity-0")}
                      style={{ background: cellColor(level(v?.seconds ?? 0, max)) }}
                    />
                  );
                })}
              </div>
            ))}
          </div>
        </div>
      </div>
      <div className="mt-2 flex items-center justify-end gap-1.5 text-[10.5px] text-muted">
        {t("statsPage.less")}
        {[0, 1, 2, 3, 4].map((l) => (
          <span key={l} className="size-[11px] rounded-[2px]" style={{ background: cellColor(l) }} />
        ))}
        {t("statsPage.more")}
      </div>
      {hover && (
        <div
          className="pointer-events-none absolute z-10 -translate-x-1/2 -translate-y-full rounded-lg border border-line bg-elevated px-2.5 py-1.5 text-[11px] whitespace-nowrap shadow-gv"
          style={{ left: hover.x, top: hover.y - 6 }}
        >
          <p className="font-medium">{parseDay(hover.day).toLocaleDateString(locale(lang), { weekday: "short", day: "numeric", month: "long", year: "numeric" })}</p>
          <p className="text-fg-2">
            {days.get(hover.day)
              ? `${formatPlaytime(days.get(hover.day)!.seconds, lang)} · ${t("statsPage.sessionsN", { n: days.get(hover.day)!.sessions })}`
              : t("statsPage.noPlay")}
          </p>
        </div>
      )}
    </div>
  );
}

export function StatTile({ icon, label, value, sub }: { icon: ReactNode; label: string; value: string; sub?: string }) {
  return (
    <div className="rounded-xl border border-line bg-card px-4 py-3.5">
      <div className="flex items-center gap-2 text-xs text-muted [&>svg]:size-3.5">
        {icon}
        {label}
      </div>
      <p className="mt-1.5 truncate text-xl font-semibold tabular-nums">{value}</p>
      {sub && <p className="mt-0.5 truncate text-[11px] text-muted">{sub}</p>}
    </div>
  );
}

export { toDay };
