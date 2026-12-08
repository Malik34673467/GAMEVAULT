import { useEffect, useMemo, useState } from "react";
import { Clock, Cloud, Hourglass, ListOrdered, Pencil, Plus, Timer, Trash2, X } from "lucide-react";
import { PlaytimeBars } from "../insights/Charts";
import { keysBetween, labelFor, toDay } from "../../lib/dates";
import { useLanguage, useT } from "../../i18n";
import { actions } from "../../lib/actions";
import { api } from "../../lib/api";
import { isDemo } from "../../lib/data";
import { formatPlaytime, formatRelative } from "../../lib/format";
import { useLibrary } from "../../stores/library";
import { toast } from "../../stores/toast";
import type { GameDetails, Session } from "../../types/api";
import { IconButton } from "../ui/Button";
import { Toggle } from "../ui/Form";
import { ConfirmDialog, PromptDialog } from "../ui/Modal";

function formatDateTime(iso: string, lang: string) {
  return new Date(iso).toLocaleString(lang === "de" ? "de-DE" : "en-GB", {
    day: "2-digit",
    month: "short",
    year: "numeric",
    hour: "2-digit",
    minute: "2-digit",
  });
}

export function StatsTab({ game, onChange }: { game: GameDetails; onChange: (g: GameDetails) => void }) {
  const t = useT();
  const lang = useLanguage();
  const version = useLibrary((s) => s.version);
  const [sessions, setSessions] = useState<Session[]>([]);
  const [correcting, setCorrecting] = useState<Session | null>(null);
  const [deleting, setDeleting] = useState<Session | null>(null);
  const [error, setError] = useState<string | null>(null);
  const [procInput, setProcInput] = useState("");

  useEffect(() => {
    if (isDemo()) return setSessions([]);
    api.sessions(game.id).then(setSessions).catch(toast.error);
  }, [game.id, version]);
  const [all, setAll] = useState<Session[]>([]);
  useEffect(() => {
    if (isDemo()) return setAll([]);
    api
      .statsSessions({ from: null, to: null }, game.id, 500, 0)
      .then((p) => setAll(p.rows.map((r) => ({ id: r.id, gameId: r.gameId, startedAt: r.startedAt, endedAt: r.endedAt, durationSeconds: r.durationSeconds, status: r.status }))))
      .catch(() => setAll([]));
  }, [game.id, version]);

  const done = useMemo(() => (all.length >= sessions.length ? all : sessions).filter((s) => s.durationSeconds != null), [all, sessions]);
  const durations = done.map((s) => s.durationSeconds!);
  const total = durations.reduce((a, b) => a + b, 0);
  // Monthly history of recorded playtime (last 12 months).
  const history = useMemo(() => {
    const now = new Date();
    const start = new Date(now.getFullYear(), now.getMonth() - 11, 1);
    const byMonth = new Map<string, { seconds: number; sessions: number }>();
    for (const s of done) {
      const d = new Date(s.startedAt);
      const k = `${d.getFullYear()}-${String(d.getMonth() + 1).padStart(2, "0")}`;
      const cur = byMonth.get(k) ?? { seconds: 0, sessions: 0 };
      byMonth.set(k, { seconds: cur.seconds + (s.durationSeconds ?? 0), sessions: cur.sessions + 1 });
    }
    return keysBetween(toDay(start), toDay(now), "month").map((k) => ({
      key: k,
      label: labelFor(k, "month", lang),
      seconds: byMonth.get(k)?.seconds ?? 0,
      sessions: byMonth.get(k)?.sessions ?? 0,
    }));
  }, [done, lang]);

  const tiles = [
    { icon: <Clock />, label: t("stats.total"), value: game.playtimeSeconds > 0 ? formatPlaytime(game.playtimeSeconds, lang) : "—" },
    ...(game.externalPlaytimeSeconds != null
      ? [{ icon: <Cloud />, label: t("stats.steamPlaytime"), value: formatPlaytime(game.externalPlaytimeSeconds, lang) }]
      : []),
    { icon: <ListOrdered />, label: t("stats.sessions"), value: String(done.length) },
    { icon: <Timer />, label: t("stats.average"), value: done.length ? formatPlaytime(Math.round(total / done.length), lang) : "—" },
    { icon: <Hourglass />, label: t("stats.longest"), value: done.length ? formatPlaytime(Math.max(...durations), lang) : "—" },
  ];

  const savePersonal = async (update: Parameters<typeof actions.updatePersonal>[1]) => {
    try {
      onChange(await actions.updatePersonal(game.id, update));
    } catch (e) {
      toast.error(e);
    }
  };
  const addProcess = () => {
    const name = procInput.trim();
    setProcInput("");
    if (!name || game.processNames.some((p) => p.toLowerCase() === name.toLowerCase())) return;
    void savePersonal({ processNames: [...game.processNames, name] });
  };

  return (
    <div className="grid grid-cols-1 gap-8 pb-10 xl:grid-cols-[1fr_380px]">
      <div className="min-w-0 space-y-8">
        <div className="grid grid-cols-2 gap-4 lg:grid-cols-3 2xl:grid-cols-5">
          {tiles.map((tile) => (
            <div key={tile.label} className="rounded-xl border border-line bg-card px-4 py-3.5">
              <div className="flex items-center gap-2 text-xs text-muted [&>svg]:size-3.5">
                {tile.icon}
                {tile.label}
              </div>
              <p className="mt-1.5 truncate text-lg font-semibold">{tile.value}</p>
            </div>
          ))}
        </div>

        {done.length > 0 && (
          <section className="rounded-xl border border-line bg-card p-5">
            <h2 className="mb-3 text-[15px] font-semibold">{t("stats.historyChart")}</h2>
            <PlaytimeBars data={history} height={200} />
          </section>
        )}
        {game.externalPlaytimeSeconds != null && <p className="text-xs text-muted">{t("stats.steamHint")}</p>}

        <section>
          <h2 className="mb-3 text-[15px] font-semibold">{t("stats.history")}</h2>
          {sessions.length === 0 ? (
            <p className="rounded-xl border border-dashed border-line px-5 py-6 text-sm text-muted">{t("stats.noSessions")}</p>
          ) : (
            <ul className="overflow-hidden rounded-xl border border-line">
              {sessions.map((s) => (
                <li key={s.id} className="group flex items-center gap-4 border-b border-line/70 px-4 py-2.5 text-[13px] last:border-0 hover:bg-elevated/50">
                  <span className="w-48 shrink-0 text-fg-2">{formatDateTime(s.startedAt, lang)}</span>
                  <span className="w-36 shrink-0 font-medium">
                    {s.durationSeconds != null ? formatPlaytime(s.durationSeconds, lang) : t("stats.status.running")}
                  </span>
                  <span className="flex-1 text-xs text-muted">
                    {s.status === "recovered" || s.status === "corrected" ? t(`stats.status.${s.status}`) : ""}
                  </span>
                  {s.status !== "running" && (
                    <div className="flex opacity-0 transition-opacity group-hover:opacity-100 focus-within:opacity-100">
                      <IconButton size="sm" label={t("stats.correct")} onClick={() => { setError(null); setCorrecting(s); }}>
                        <Pencil className="size-3.5" />
                      </IconButton>
                      <IconButton size="sm" label={t("stats.deleteSession")} onClick={() => setDeleting(s)}>
                        <Trash2 className="size-3.5" />
                      </IconButton>
                    </div>
                  )}
                </li>
              ))}
            </ul>
          )}
        </section>
      </div>

      <section className="h-fit rounded-xl border border-line bg-card p-5">
        <h2 className="text-[15px] font-semibold">{t("stats.trackingTitle")}</h2>
        <div className="mt-4 flex items-center justify-between gap-4">
          <span className="text-sm">{t("stats.trackingToggle")}</span>
          <Toggle label={t("stats.trackingToggle")} checked={game.trackingEnabled} onChange={(v) => void savePersonal({ trackingEnabled: v })} />
        </div>
        {!game.trackingEnabled && <p className="mt-2 text-xs text-muted">{t("stats.trackingOffHint")}</p>}
        <p className="mt-5 text-[13px] font-medium text-fg-2">{t("stats.processNames")}</p>
        <p className="mt-1 text-xs leading-relaxed text-muted">{t("stats.processNamesHint")}</p>
        <div className="mt-3 flex flex-wrap items-center gap-1.5">
          {game.processNames.map((p) => (
            <span key={p} className="inline-flex items-center gap-1 rounded-lg border border-line bg-elevated py-0.5 pr-1 pl-2.5 font-mono text-xs">
              {p}
              <button
                type="button"
                aria-label={`${t("common.remove")}: ${p}`}
                onClick={() => void savePersonal({ processNames: game.processNames.filter((x) => x !== p) })}
                className="rounded p-0.5 text-muted hover:text-fg"
              >
                <X className="size-3" />
              </button>
            </span>
          ))}
          <div className="relative">
            <Plus className="pointer-events-none absolute top-1/2 left-2 size-3 -translate-y-1/2 text-muted" />
            <input
              value={procInput}
              onChange={(e) => setProcInput(e.target.value)}
              onKeyDown={(e) => e.key === "Enter" && addProcess()}
              onBlur={addProcess}
              placeholder={t("stats.addProcess")}
              maxLength={100}
              spellCheck={false}
              className="h-7 w-40 rounded-lg border border-dashed border-line bg-transparent pr-2 pl-6 font-mono text-xs placeholder:font-sans placeholder:text-muted focus:border-accent focus:outline-none"
            />
          </div>
        </div>
        {game.lastPlayedAt && (
          <p className="mt-6 text-xs text-muted">
            {t("stats.lastPlayed")}: {formatRelative(game.lastPlayedAt, lang)}
          </p>
        )}
      </section>

      {correcting && (
        <PromptDialog
          open
          title={t("stats.correctTitle")}
          label={t("stats.correctLabel")}
          initial={String(Math.max(1, Math.round((correcting.durationSeconds ?? 60) / 60)))}
          confirmLabel={t("common.save")}
          error={error}
          onClose={() => setCorrecting(null)}
          onConfirm={async (value) => {
            const minutes = Number.parseInt(value, 10);
            if (!Number.isFinite(minutes) || minutes < 1 || minutes > 1440) {
              setError(t("errors.reasons.out_of_range"));
              return;
            }
            try {
              await api.correctSession(correcting.id, minutes);
              setCorrecting(null);
              useLibrary.getState().bump();
            } catch (e) {
              toast.error(e);
            }
          }}
        />
      )}
      {deleting && (
        <ConfirmDialog
          open
          danger
          title={t("stats.deleteSession")}
          text={t("stats.deleteSessionText")}
          confirmLabel={t("common.delete")}
          onClose={() => setDeleting(null)}
          onConfirm={async () => {
            try {
              await api.deleteSession(deleting.id);
              setDeleting(null);
              useLibrary.getState().bump();
            } catch (e) {
              toast.error(e);
            }
          }}
        />
      )}
    </div>
  );
}
