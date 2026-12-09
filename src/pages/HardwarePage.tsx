// Hardware Center (Phase 10): live CPU/GPU/RAM values, temperatures, per-core
// load, optional history and hardware per play session.
// Rule: a value the PC does not report is shown as "not available" – never guessed.

import { useCallback, useEffect, useMemo, useState, type ReactNode } from "react";
import { Area, AreaChart, CartesianGrid, Line, LineChart, ResponsiveContainer, Tooltip, XAxis, YAxis } from "recharts";
import { Activity, Cpu, Gauge, History, LayoutGrid, MemoryStick, Monitor, Thermometer, Trash2 } from "lucide-react";
import { useLanguage, useT, type TKey } from "../i18n";
import { api } from "../lib/api";
import { cn, formatBytes, formatDate, formatPlaytime } from "../lib/format";
import { useSettings } from "../stores/settings";
import { toast } from "../stores/toast";
import { HW_WIDGETS, type HwHistoryPoint, type HwSnapshot, type HwWidget, type SessionWithHardware, type SystemInfo } from "../types/api";
import { Button } from "../components/ui/Button";
import { Segmented, Select, Toggle } from "../components/ui/Form";
import { ConfirmDialog } from "../components/ui/Modal";

/** Samples kept for the live charts. */
const LIVE_POINTS = 90;

type Live = { ts: number; cpu: number; ram: number; gpu: number | null };

function pct(v: number | null | undefined, digits = 0): string {
  return v == null ? "–" : `${v.toFixed(digits)} %`;
}

export function HardwarePage() {
  const t = useT();
  const values = useSettings((s) => s.values);
  const setSetting = useSettings((s) => s.set);
  const [info, setInfo] = useState<SystemInfo | null>(null);
  const [snap, setSnap] = useState<HwSnapshot | null>(null);
  const [live, setLive] = useState<Live[]>([]);
  const [error, setError] = useState(false);
  const [customize, setCustomize] = useState(false);
  const widgets = values.hwWidgets;
  const show = (w: HwWidget) => widgets.includes(w);

  useEffect(() => {
    api.hwInfo().then(setInfo).catch(() => setError(true));
  }, []);

  // Live values only while this page is open (and the window is visible).
  useEffect(() => {
    let stop = false;
    const tick = async () => {
      if (document.hidden) return;
      try {
        const s = await api.hwSample();
        if (stop) return;
        setSnap(s);
        const ram = s.ramTotal > 0 ? (s.ramUsed / s.ramTotal) * 100 : 0;
        setLive((l) => [...l.slice(-(LIVE_POINTS - 1)), { ts: s.ts, cpu: s.cpuPct, ram, gpu: s.gpus[0]?.usagePct ?? null }]);
      } catch {
        if (!stop) setError(true);
      }
    };
    void tick();
    const id = window.setInterval(tick, Math.max(1, values.hwIntervalSec) * 1000);
    return () => {
      stop = true;
      window.clearInterval(id);
    };
  }, [values.hwIntervalSec]);

  const toggleWidget = (w: HwWidget) => {
    const next = show(w) ? widgets.filter((x) => x !== w) : HW_WIDGETS.filter((x) => x === w || widgets.includes(x));
    setSetting("hwWidgets", next).catch(toast.error);
  };

  const gpu = snap?.gpus[0] ?? null;
  const ramPct = snap && snap.ramTotal > 0 ? (snap.ramUsed / snap.ramTotal) * 100 : null;

  return (
    <div className="mx-auto max-w-6xl space-y-8 pb-12">
      <header className="flex flex-wrap items-end justify-between gap-4">
        <div>
          <h1 className="text-[26px] font-bold tracking-tight">{t("hw.title")}</h1>
          <p className="mt-1 text-sm text-fg-2">{t("hw.subtitle")}</p>
        </div>
        <Button size="sm" icon={<LayoutGrid className="size-4" />} onClick={() => setCustomize((c) => !c)} aria-expanded={customize}>
          {t("hw.customize")}
        </Button>
      </header>

      {customize && (
        <div className="rounded-xl border border-line bg-card p-4">
          <p className="mb-3 text-xs text-muted">{t("hw.customizeHint")}</p>
          <div className="flex flex-wrap gap-2">
            {HW_WIDGETS.map((w) => (
              <button
                key={w}
                type="button"
                aria-pressed={show(w)}
                onClick={() => toggleWidget(w)}
                className={cn(
                  "rounded-lg border px-3 py-1.5 text-[13px] font-medium transition-colors",
                  show(w) ? "border-accent/60 bg-accent/12 text-fg" : "border-line text-muted hover:text-fg",
                )}
              >
                {t(`hw.widgets.${w}` as TKey)}
              </button>
            ))}
          </div>
          <div className="mt-4 flex flex-wrap items-center gap-3 text-sm">
            <span className="text-fg-2">{t("hw.interval")}</span>
            <Select value={values.hwIntervalSec} onChange={(e) => setSetting("hwIntervalSec", Number(e.target.value)).catch(toast.error)} aria-label={t("hw.interval")}>
              {[1, 2, 5, 10].map((s) => (
                <option key={s} value={s}>
                  {t("hw.everySec", { n: s })}
                </option>
              ))}
            </Select>
          </div>
        </div>
      )}

      {error && !snap && <p className="rounded-xl border border-warning/30 bg-warning/10 px-4 py-3 text-sm text-warning">{t("hw.unavailable")}</p>}

      <div className="grid grid-cols-1 gap-4 md:grid-cols-2 xl:grid-cols-3">
        {show("cpu") && (
          <Card icon={<Cpu />} title={t("hw.cpu")} subtitle={info?.cpu.brand || null}>
            <BigValue value={snap ? pct(snap.cpuPct) : "…"} />
            <Facts
              items={[
                [t("hw.clock"), snap?.cpuMhz != null ? `${(snap.cpuMhz / 1000).toFixed(2)} GHz` : t("hw.na")],
                [t("hw.cores"), info ? `${info.cpu.physicalCores ?? "–"} / ${info.cpu.threads}` : "…"],
              ]}
            />
            <Spark data={live} dataKey="cpu" label={t("hw.cpu")} />
          </Card>
        )}

        {show("gpu") && (
          <Card icon={<Monitor />} title={t("hw.gpu")} subtitle={gpu?.name ?? info?.gpus[0]?.name ?? null}>
            {gpu?.usagePct != null ? (
              <>
                <BigValue value={pct(gpu.usagePct)} />
                <Facts
                  items={[
                    [t("hw.vram"), gpu.vramUsed != null && gpu.vramTotal != null ? <Lang key="v" fn={(l) => `${formatBytes(gpu.vramUsed, l)} / ${formatBytes(gpu.vramTotal, l)}`} /> : t("hw.na")],
                    [t("hw.clock"), gpu.clockMhz != null ? `${gpu.clockMhz} MHz` : t("hw.na")],
                    [t("hw.fan"), gpu.fanPct != null ? `${gpu.fanPct} %` : t("hw.na")],
                    [t("hw.power"), gpu.powerW != null ? `${gpu.powerW.toFixed(0)} W` : t("hw.na")],
                  ]}
                />
                <Spark data={live} dataKey="gpu" label={t("hw.gpu")} />
              </>
            ) : (
              <>
                <BigValue value={t("hw.na")} muted />
                {gpu?.vramTotal != null && <Facts items={[[t("hw.vram"), <Lang key="v" fn={(l) => formatBytes(gpu.vramTotal, l)} />]]} />}
                <p className="mt-3 text-xs leading-relaxed text-muted">{snap ? (gpu ? t("hw.gpuNoLive") : t("hw.gpuNone")) : "…"}</p>
              </>
            )}
          </Card>
        )}

        {show("ram") && (
          <Card icon={<MemoryStick />} title={t("hw.ram")} subtitle={snap ? <Lang fn={(l) => formatBytes(snap.ramTotal, l)} /> : null}>
            <BigValue value={pct(ramPct)} />
            <Facts
              items={[
                [t("hw.used"), snap ? <Lang key="u" fn={(l) => formatBytes(snap.ramUsed, l)} /> : "…"],
                [t("hw.available"), snap ? <Lang key="a" fn={(l) => formatBytes(snap.ramAvailable, l)} /> : "…"],
              ]}
            />
            <Spark data={live} dataKey="ram" label={t("hw.ram")} />
          </Card>
        )}

        {show("temps") && (
          <Card icon={<Thermometer />} title={t("hw.temps")}>
            <div className="grid grid-cols-2 gap-3">
              <TempValue label={t("hw.cpu")} value={snap?.cpuTempC ?? null} loading={!snap} />
              <TempValue label={t("hw.gpu")} value={gpu?.tempC ?? null} loading={!snap} />
            </div>
            {snap && snap.cpuTempC == null && <p className="mt-3 text-xs leading-relaxed text-muted">{t("hw.cpuTempNa")}</p>}
          </Card>
        )}

        {show("fps") && (
          <Card icon={<Gauge />} title={t("hw.fps")}>
            <BigValue value={t("hw.fpsSoon")} muted />
            <p className="mt-3 text-xs leading-relaxed text-muted">{t("hw.fpsText")}</p>
          </Card>
        )}

        {show("system") && (
          <Card icon={<Activity />} title={t("hw.system")}>
            <Facts
              items={[
                [t("hw.os"), info?.os ?? t("hw.na")],
                [t("hw.host"), info?.hostName ?? t("hw.na")],
                [t("hw.uptime"), info?.uptimeSecs != null ? <Lang key="up" fn={(l) => formatPlaytime(info.uptimeSecs ?? 0, l)} /> : t("hw.na")],
                [t("hw.cpu"), info?.cpu.brand || t("hw.na")],
                ...(info?.gpus.length ? info.gpus : [null]).map((g, i): [string, ReactNode] => [i === 0 ? t("hw.gpu") : "", g?.name ?? t("hw.na")]),
                [t("hw.ram"), info ? <Lang key="r" fn={(l) => formatBytes(info.ramTotal, l)} /> : "…"],
              ]}
            />
          </Card>
        )}
      </div>

      {show("cores") && snap && snap.perCore.length > 0 && (
        <section className="rounded-xl border border-line bg-card p-5">
          <h2 className="mb-1 text-[15px] font-semibold">{t("hw.perCore")}</h2>
          <p className="mb-4 text-xs text-muted">{t("hw.perCoreHint", { n: snap.perCore.length })}</p>
          <CoreBars values={snap.perCore} />
        </section>
      )}

      <HistorySection />
    </div>
  );
}

/** Renders text that needs the current language (keeps hooks out of item arrays). */
function Lang({ fn }: { fn: (lang: ReturnType<typeof useLanguage>) => string }) {
  const lang = useLanguage();
  return <>{fn(lang)}</>;
}

function Card({ icon, title, subtitle, children }: { icon: ReactNode; title: string; subtitle?: ReactNode; children: ReactNode }) {
  return (
    <section className="flex min-w-0 flex-col rounded-xl border border-line bg-card p-5">
      <div className="mb-3 flex items-center gap-2.5">
        <span className="grid size-8 place-items-center rounded-lg bg-accent/12 text-accent [&>svg]:size-4">{icon}</span>
        <div className="min-w-0">
          <h2 className="text-[14px] leading-tight font-semibold">{title}</h2>
          {subtitle && <p className="truncate text-[11px] text-muted">{subtitle}</p>}
        </div>
      </div>
      {children}
    </section>
  );
}

function BigValue({ value, muted }: { value: string; muted?: boolean }) {
  return <p className={cn("leading-none tabular-nums", muted ? "py-1.5 text-[16px] font-semibold text-muted" : "text-[28px] font-bold")}>{value}</p>;
}

function Facts({ items }: { items: Array<[string, ReactNode]> }) {
  return (
    <dl className="mt-3 grid grid-cols-[auto_1fr] gap-x-4 gap-y-1 text-xs">
      {items.map(([k, v], i) => (
        <div key={i} className="contents">
          <dt className="text-muted">{k}</dt>
          <dd className="truncate text-right text-fg-2 tabular-nums">{v}</dd>
        </div>
      ))}
    </dl>
  );
}

function TempValue({ label, value, loading }: { label: string; value: number | null; loading: boolean }) {
  const t = useT();
  return (
    <div className="rounded-lg bg-bg-2 px-3 py-2.5">
      <p className="text-[11px] text-muted">{label}</p>
      <p className={cn("mt-0.5 font-semibold tabular-nums", value == null && !loading ? "text-[14px] text-muted" : "text-[20px]")}>
        {loading ? "…" : value == null ? t("hw.na") : `${value.toFixed(0)} °C`}
      </p>
    </div>
  );
}

function SparkTip({ active, payload, label }: { active?: boolean; payload?: Array<{ value: number | null }>; label?: string }) {
  const v = payload?.[0]?.value;
  if (!active || v == null) return null;
  return (
    <div className="rounded-md border border-line bg-elevated px-2 py-1 text-[11px] shadow-gv">
      {label}: <span className="font-medium tabular-nums">{v.toFixed(0)} %</span>
    </div>
  );
}

/** Small live chart for one measure (0–100 %). */
function Spark({ data, dataKey, label }: { data: Live[]; dataKey: "cpu" | "ram" | "gpu"; label: string }) {
  const id = `spark-${dataKey}`;
  return (
    <div className="mt-4 h-16 w-full" aria-hidden>
      <ResponsiveContainer width="100%" height="100%">
        <AreaChart data={data} margin={{ top: 2, right: 0, bottom: 0, left: 0 }}>
          <defs>
            <linearGradient id={id} x1="0" y1="0" x2="0" y2="1">
              <stop offset="0%" stopColor="var(--gv-accent)" stopOpacity={0.28} />
              <stop offset="100%" stopColor="var(--gv-accent)" stopOpacity={0} />
            </linearGradient>
          </defs>
          <YAxis domain={[0, 100]} hide />
          <Tooltip content={<SparkTip label={label} />} cursor={{ stroke: "var(--gv-line-strong)" }} isAnimationActive={false} />
          <Area type="monotone" dataKey={dataKey} stroke="var(--gv-accent)" strokeWidth={2} fill={`url(#${id})`} isAnimationActive={false} connectNulls={false} />
        </AreaChart>
      </ResponsiveContainer>
    </div>
  );
}

function CoreBars({ values }: { values: number[] }) {
  const t = useT();
  return (
    <div className="grid gap-1.5" style={{ gridTemplateColumns: `repeat(${Math.min(values.length, 16)}, minmax(0, 1fr))` }}>
      {values.map((v, i) => (
        <div key={i} className="flex flex-col items-center gap-1" title={t("hw.coreN", { n: i + 1, v: v.toFixed(0) })}>
          <div className="relative h-20 w-full overflow-hidden rounded-md bg-bg-2">
            <div className="absolute inset-x-0 bottom-0 rounded-t-[4px] bg-accent transition-[height] duration-300" style={{ height: `${Math.min(100, Math.max(0, v))}%` }} />
          </div>
          <span className="text-[10px] text-muted tabular-nums">{v.toFixed(0)}</span>
        </div>
      ))}
    </div>
  );
}

// ----- History -----------------------------------------------------------------

type Range = "30m" | "1h" | "24h" | "7d" | "sessions";
type Measure = "cpuPct" | "gpuPct" | "ramPct" | "vramPct" | "cpuTemp" | "gpuTemp";

const MEASURES: Array<{ key: Measure; label: TKey; unit: "%" | "°C" }> = [
  { key: "cpuPct", label: "hw.cpu", unit: "%" },
  { key: "gpuPct", label: "hw.gpu", unit: "%" },
  { key: "ramPct", label: "hw.ram", unit: "%" },
  { key: "vramPct", label: "hw.vram", unit: "%" },
  { key: "cpuTemp", label: "hw.cpuTemp", unit: "°C" },
  { key: "gpuTemp", label: "hw.gpuTemp", unit: "°C" },
];

function HistorySection() {
  const t = useT();
  const lang = useLanguage();
  const values = useSettings((s) => s.values);
  const setSetting = useSettings((s) => s.set);
  const [range, setRange] = useState<Range>("1h");
  const [measure, setMeasure] = useState<Measure>("cpuPct");
  const [points, setPoints] = useState<HwHistoryPoint[]>([]);
  const [sessions, setSessions] = useState<SessionWithHardware[]>([]);
  const [asTable, setAsTable] = useState(false);
  const [confirmClear, setConfirmClear] = useState(false);

  const load = useCallback(() => {
    if (range === "sessions") api.hwSessions().then(setSessions).catch(() => setSessions([]));
    else api.hwHistory(range).then(setPoints).catch(() => setPoints([]));
  }, [range]);
  useEffect(() => {
    load();
    const id = window.setInterval(load, 30_000);
    return () => window.clearInterval(id);
  }, [load]);

  const m = MEASURES.find((x) => x.key === measure)!;
  const data = useMemo(
    () =>
      points.map((p) => ({
        ts: p.ts,
        label: new Date(p.ts * 1000).toLocaleString(lang, range === "7d" ? { weekday: "short", hour: "2-digit", minute: "2-digit" } : { hour: "2-digit", minute: "2-digit" }),
        v: p[measure],
      })),
    [points, measure, lang, range],
  );
  const hasValues = data.some((d) => d.v != null);

  const clear = async () => {
    try {
      await api.hwHistoryClear();
      setPoints([]);
      setSessions([]);
      toast.success(t("hw.historyCleared"));
    } catch (e) {
      toast.error(e);
    } finally {
      setConfirmClear(false);
    }
  };

  return (
    <section className="rounded-xl border border-line bg-card p-5">
      <div className="mb-4 flex flex-wrap items-start justify-between gap-4">
        <div className="flex items-start gap-2.5">
          <span className="grid size-8 place-items-center rounded-lg bg-accent/12 text-accent">
            <History className="size-4" />
          </span>
          <div>
            <h2 className="text-[15px] font-semibold">{t("hw.history")}</h2>
            <p className="max-w-xl text-xs text-muted">{t("hw.historyHint")}</p>
          </div>
        </div>
        <Toggle checked={values.hwHistory} onChange={(v) => setSetting("hwHistory", v).catch(toast.error)} label={t("hw.historyRecord")} />
      </div>

      <div className="mb-4 flex flex-wrap items-center gap-3 text-sm">
        <span className="text-fg-2">{t("hw.historyEvery")}</span>
        <Select value={values.hwHistoryIntervalSec} onChange={(e) => setSetting("hwHistoryIntervalSec", Number(e.target.value)).catch(toast.error)} aria-label={t("hw.historyEvery")}>
          {[10, 30, 60, 120].map((s) => (
            <option key={s} value={s}>
              {t("hw.everySec", { n: s })}
            </option>
          ))}
        </Select>
        <span className="ml-2 text-fg-2">{t("hw.retention")}</span>
        <Select value={values.hwRetentionDays} onChange={(e) => setSetting("hwRetentionDays", Number(e.target.value)).catch(toast.error)} aria-label={t("hw.retention")}>
          {[3, 7, 14, 30, 90].map((d) => (
            <option key={d} value={d}>
              {t("hw.days", { n: d })}
            </option>
          ))}
        </Select>
        <Button size="sm" variant="ghost" icon={<Trash2 className="size-4" />} onClick={() => setConfirmClear(true)} className="ml-auto">
          {t("hw.historyClear")}
        </Button>
      </div>

      <div className="mb-4 flex flex-wrap items-center gap-3">
        <Segmented<Range>
          label={t("hw.range")}
          value={range}
          onChange={setRange}
          options={[
            { value: "30m", label: t("hw.ranges.30m") },
            { value: "1h", label: t("hw.ranges.1h") },
            { value: "24h", label: t("hw.ranges.24h") },
            { value: "7d", label: t("hw.ranges.7d") },
            { value: "sessions", label: t("hw.ranges.sessions") },
          ]}
        />
        {range !== "sessions" && (
          <>
            <Select value={measure} onChange={(e) => setMeasure(e.target.value as Measure)} aria-label={t("hw.measure")}>
              {MEASURES.map((x) => (
                <option key={x.key} value={x.key}>
                  {t(x.label)}
                </option>
              ))}
            </Select>
            <button type="button" className="text-xs text-muted underline-offset-2 hover:text-fg hover:underline" onClick={() => setAsTable((v) => !v)}>
              {asTable ? t("hw.showChart") : t("hw.showTable")}
            </button>
          </>
        )}
      </div>

      {range === "sessions" ? (
        <SessionTable sessions={sessions} />
      ) : !hasValues ? (
        <p className="py-10 text-center text-sm text-muted">{values.hwHistory ? t("hw.historyEmpty") : t("hw.historyOff")}</p>
      ) : asTable ? (
        <div className="max-h-72 overflow-y-auto rounded-lg border border-line">
          <table className="w-full text-left text-xs">
            <thead className="sticky top-0 bg-elevated text-muted">
              <tr>
                <th className="px-3 py-2 font-medium">{t("hw.time")}</th>
                <th className="px-3 py-2 font-medium">{t(m.label)}</th>
              </tr>
            </thead>
            <tbody>
              {data.map((d) => (
                <tr key={d.ts} className="border-t border-line/70">
                  <td className="px-3 py-1.5">{d.label}</td>
                  <td className="px-3 py-1.5 tabular-nums">{d.v == null ? t("hw.na") : `${d.v.toFixed(0)} ${m.unit}`}</td>
                </tr>
              ))}
            </tbody>
          </table>
        </div>
      ) : (
        <div className="h-60 w-full text-[11px]">
          <ResponsiveContainer width="100%" height="100%">
            <LineChart data={data} margin={{ top: 8, right: 8, bottom: 0, left: 0 }}>
              <CartesianGrid vertical={false} stroke="var(--gv-line)" />
              <XAxis dataKey="label" tickLine={false} axisLine={{ stroke: "var(--gv-line-strong)" }} tick={{ fill: "var(--gv-muted)" }} minTickGap={40} />
              <YAxis
                domain={m.unit === "%" ? [0, 100] : ["auto", "auto"]}
                tickFormatter={(v: number) => `${v} ${m.unit}`}
                tickLine={false}
                axisLine={false}
                tick={{ fill: "var(--gv-muted)" }}
                width={52}
              />
              <Tooltip
                isAnimationActive={false}
                cursor={{ stroke: "var(--gv-line-strong)" }}
                content={({ active, payload }) => {
                  const p = payload?.[0]?.payload as { label: string; v: number | null } | undefined;
                  if (!active || !p) return null;
                  return (
                    <div className="rounded-lg border border-line bg-elevated px-3 py-2 text-xs shadow-gv">
                      <p className="text-muted">{p.label}</p>
                      <p className="font-medium text-fg tabular-nums">
                        {t(m.label)}: {p.v == null ? t("hw.na") : `${p.v.toFixed(0)} ${m.unit}`}
                      </p>
                    </div>
                  );
                }}
              />
              <Line type="monotone" dataKey="v" stroke="var(--gv-accent)" strokeWidth={2} dot={false} activeDot={{ r: 4, stroke: "var(--gv-card)", strokeWidth: 2 }} connectNulls={false} isAnimationActive={false} />
            </LineChart>
          </ResponsiveContainer>
        </div>
      )}

      <ConfirmDialog
        open={confirmClear}
        title={t("hw.historyClear")}
        text={t("hw.historyClearText")}
        confirmLabel={t("hw.historyClear")}
        danger
        onConfirm={() => void clear()}
        onClose={() => setConfirmClear(false)}
      />
    </section>
  );
}

function SessionTable({ sessions }: { sessions: SessionWithHardware[] }) {
  const t = useT();
  const lang = useLanguage();
  if (sessions.length === 0) return <p className="py-10 text-center text-sm text-muted">{t("hw.sessionsEmpty")}</p>;
  const p = (v: number | null) => (v == null ? "–" : `${v.toFixed(0)} %`);
  return (
    <div className="overflow-x-auto rounded-lg border border-line">
      <table className="w-full text-left text-xs">
        <thead className="bg-elevated text-muted">
          <tr>
            <th className="px-3 py-2 font-medium">{t("hw.game")}</th>
            <th className="px-3 py-2 font-medium">{t("hw.date")}</th>
            <th className="px-3 py-2 font-medium">{t("hw.duration")}</th>
            <th className="px-3 py-2 text-right font-medium">{t("hw.cpuAvgMax")}</th>
            <th className="px-3 py-2 text-right font-medium">{t("hw.gpuAvgMax")}</th>
            <th className="px-3 py-2 text-right font-medium">{t("hw.ramAvg")}</th>
            <th className="px-3 py-2 text-right font-medium">{t("hw.gpuTempMax")}</th>
          </tr>
        </thead>
        <tbody>
          {sessions.map((s) => (
            <tr key={s.sessionId} className="border-t border-line/70">
              <td className="max-w-56 truncate px-3 py-2 font-medium">{s.title}</td>
              <td className="px-3 py-2 text-fg-2">{formatDate(s.startedAt, lang)}</td>
              <td className="px-3 py-2 text-fg-2">{s.durationSecs != null ? formatPlaytime(s.durationSecs, lang) : "–"}</td>
              <td className="px-3 py-2 text-right tabular-nums">
                {p(s.hardware.cpuAvg)} / {p(s.hardware.cpuMax)}
              </td>
              <td className="px-3 py-2 text-right tabular-nums">
                {p(s.hardware.gpuAvg)} / {p(s.hardware.gpuMax)}
              </td>
              <td className="px-3 py-2 text-right tabular-nums">{p(s.hardware.ramAvg)}</td>
              <td className="px-3 py-2 text-right tabular-nums">{s.hardware.gpuTempMax == null ? t("hw.na") : `${s.hardware.gpuTempMax.toFixed(0)} °C`}</td>
            </tr>
          ))}
        </tbody>
      </table>
    </div>
  );
}
