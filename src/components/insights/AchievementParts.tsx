import { useEffect, useState } from "react";
import { CheckCircle2, Circle, Flag, Lock, MoreHorizontal, Pencil, Plus, RefreshCw, Trash2, Trophy } from "lucide-react";
import { useLanguage, useT } from "../../i18n";
import { api, onEvent } from "../../lib/api";
import { guardDemo, isDemo } from "../../lib/data";
import { locale } from "../../lib/dates";
import { cn, formatDate, formatPlaytime } from "../../lib/format";
import { openDialog } from "../../stores/dialogs";
import { useLibrary } from "../../stores/library";
import { useNav } from "../../stores/nav";
import { toast } from "../../stores/toast";
import type { Achievement, Challenge, GameDetails, JobProgress, SyncReport } from "../../types/api";
import { Button, IconButton } from "../ui/Button";
import { openMenuAt } from "../ui/Menu";
import { ConfirmDialog } from "../ui/Modal";

export function AchievementIcon({ a, size = 40 }: { a: Pick<Achievement, "unlocked" | "iconUrl" | "iconLockedUrl" | "title">; size?: number }) {
  const src = a.unlocked ? a.iconUrl : (a.iconLockedUrl ?? a.iconUrl);
  const [failed, setFailed] = useState(false);
  return (
    <div className="relative shrink-0 overflow-hidden rounded-md bg-elevated" style={{ width: size, height: size }}>
      {src && !failed ? (
        <img
          src={src}
          alt=""
          loading="lazy"
          referrerPolicy="no-referrer"
          onError={() => setFailed(true)}
          className={cn("size-full object-cover", !a.unlocked && !a.iconLockedUrl && "opacity-40 grayscale")}
        />
      ) : (
        <div className="flex size-full items-center justify-center text-muted">{a.unlocked ? <Trophy className="size-1/2" /> : <Lock className="size-1/2" />}</div>
      )}
    </div>
  );
}

/** Starts a Steam sync and shows progress. */
export function useAchievementSync() {
  const t = useT();
  const [progress, setProgress] = useState<JobProgress | null>(null);
  const [busy, setBusy] = useState(false);

  useEffect(() => {
    let stop: (() => void) | undefined;
    void onEvent<JobProgress>("gv://job", (p) => {
      if (p.job === "achievements") setProgress(p.running ? p : null);
    }).then((s) => (stop = s));
    return () => stop?.();
  }, []);

  const sync = async (gameId: number | null) => {
    setBusy(true);
    try {
      guardDemo();
      const r: SyncReport = await api.achievementsSync(gameId);
      if (r.stopped) toast.warning(t(`achievementsPage.stopped.${r.stopped}` as never));
      else toast.success(t("achievementsPage.synced", { games: r.games, unlocked: r.newlyUnlocked }));
      useLibrary.getState().bump();
    } catch (e) {
      toast.error(e);
    } finally {
      setBusy(false);
      setProgress(null);
    }
  };
  return { sync, busy: busy || progress != null, progress };
}

/** Official achievements of one game (Steam). */
export function GameAchievements({ game, apiKeySet }: { game: GameDetails; apiKeySet: boolean }) {
  const t = useT();
  const lang = useLanguage();
  const version = useLibrary((s) => s.version);
  const [list, setList] = useState<Achievement[] | null>(null);
  const [showLocked, setShowLocked] = useState(true);
  const { sync, busy } = useAchievementSync();

  useEffect(() => {
    if (isDemo()) return setList([]);
    api.achievementsForGame(game.id).then(setList).catch(() => setList([]));
  }, [game.id, version]);

  if (game.platformId !== "steam") {
    return <p className="rounded-xl border border-dashed border-line px-5 py-6 text-sm text-muted">{t("achievementsPage.unsupportedPlatform", { platform: t(`platforms.${game.platformId}`) })}</p>;
  }
  if (!apiKeySet) {
    return (
      <div className="rounded-xl border border-dashed border-line px-5 py-6 text-sm text-muted">
        <p>{t("achievementsPage.needsKey")}</p>
        <Button size="sm" className="mt-3" onClick={() => useNav.getState().navigate("settings")}>
          {t("achievementsPage.openSettings")}
        </Button>
      </div>
    );
  }
  if (!list) return null;
  const unlocked = list.filter((a) => a.unlocked).length;
  const visible = showLocked ? list : list.filter((a) => a.unlocked);

  return (
    <div>
      <div className="mb-4 flex flex-wrap items-center gap-4">
        {list.length > 0 && (
          <div className="min-w-56 flex-1">
            <div className="flex items-baseline justify-between text-sm">
              <span className="font-medium">{t("achievementsPage.progress", { unlocked, total: list.length })}</span>
              <span className="text-fg-2 tabular-nums">{Math.round((unlocked / list.length) * 100)} %</span>
            </div>
            <div className="mt-1.5 h-2 overflow-hidden rounded-full bg-elevated">
              <div className="h-full rounded-full bg-accent" style={{ width: `${(unlocked / list.length) * 100}%` }} />
            </div>
          </div>
        )}
        {list.length > 0 && (
          <label className="flex items-center gap-2 text-xs text-fg-2">
            <input type="checkbox" checked={showLocked} onChange={(e) => setShowLocked(e.target.checked)} className="accent-[var(--gv-accent)]" />
            {t("achievementsPage.showLocked")}
          </label>
        )}
        <Button size="sm" icon={<RefreshCw className={cn("size-4", busy && "animate-spin")} />} disabled={busy} onClick={() => void sync(game.id)}>
          {t("achievementsPage.syncGame")}
        </Button>
      </div>
      {list.length === 0 ? (
        <p className="rounded-xl border border-dashed border-line px-5 py-6 text-sm text-muted">{t("achievementsPage.noneForGame")}</p>
      ) : (
        <ul className="grid grid-cols-1 gap-2 lg:grid-cols-2">
          {visible.map((a) => (
            <li key={a.id} className={cn("flex items-center gap-3 rounded-xl border px-3 py-2.5", a.unlocked ? "border-line bg-card" : "border-line/70 bg-bg-2/40")}>
              <AchievementIcon a={a} />
              <div className="min-w-0 flex-1">
                <p className={cn("truncate text-[13px] font-medium", !a.unlocked && "text-fg-2")}>{a.hidden && !a.unlocked ? t("achievementsPage.hidden") : a.title}</p>
                <p className="line-clamp-2 text-[11.5px] text-muted">
                  {a.hidden && !a.unlocked ? t("achievementsPage.hiddenHint") : (a.description ?? "")}
                </p>
              </div>
              <div className="shrink-0 text-right text-[11px] text-muted">
                {a.unlocked && a.unlockedAt && <p className="text-success">{formatDate(a.unlockedAt, lang)}</p>}
                {a.rarityPercent != null && (
                  <p title={t("achievementsPage.rarityHint")}>
                    {t("achievementsPage.rarity", { pct: a.rarityPercent.toLocaleString(locale(lang), { maximumFractionDigits: 1 }) })}
                  </p>
                )}
              </div>
            </li>
          ))}
        </ul>
      )}
    </div>
  );
}

/** Personal challenges, optionally for one game. */
export function ChallengeList({ gameId, compact }: { gameId: number | null; compact?: boolean }) {
  const t = useT();
  const lang = useLanguage();
  const version = useLibrary((s) => s.version);
  const navigate = useNav((s) => s.navigate);
  const [list, setList] = useState<Challenge[]>([]);
  const [deleting, setDeleting] = useState<Challenge | null>(null);

  useEffect(() => {
    if (isDemo()) return setList([]);
    api.challenges(gameId).then(setList).catch(toast.error);
  }, [gameId, version]);

  const toggle = async (c: Challenge) => {
    try {
      guardDemo();
      const updated = await api.setChallengeDone(c.id, !c.completedAt);
      setList((l) => l.map((x) => (x.id === c.id ? updated : x)));
    } catch (e) {
      toast.error(e);
    }
  };

  return (
    <div>
      <div className="mb-3 flex items-center justify-between">
        <h2 className="flex items-center gap-2 text-[15px] font-semibold">
          <Flag className="size-4 text-accent" /> {t("challenges.title")}
        </h2>
        <Button size="sm" icon={<Plus className="size-4" />} onClick={() => openDialog({ kind: "challenge", gameId })}>
          {t("challenges.add")}
        </Button>
      </div>
      {list.length === 0 ? (
        <p className="rounded-xl border border-dashed border-line px-5 py-5 text-sm text-muted">{t("challenges.empty")}</p>
      ) : (
        <ul className={cn("grid gap-2", !compact && "lg:grid-cols-2")}>
          {list.map((c) => {
            const done = !!c.completedAt;
            return (
              <li key={c.id} className={cn("flex items-center gap-3 rounded-xl border px-3 py-2.5", done ? "border-success/30 bg-success/5" : "border-line bg-card")}>
                <button
                  type="button"
                  disabled={c.kind !== "custom"}
                  onClick={() => void toggle(c)}
                  title={c.kind === "custom" ? (done ? t("challenges.reopen") : t("challenges.markDone")) : t("challenges.auto")}
                  aria-label={done ? t("challenges.reopen") : t("challenges.markDone")}
                  className={cn("shrink-0", done ? "text-success" : "text-muted", c.kind === "custom" && "hover:text-fg")}
                >
                  {done ? <CheckCircle2 className="size-5" /> : <Circle className="size-5" />}
                </button>
                <div className="min-w-0 flex-1">
                  <p className={cn("truncate text-[13px] font-medium", done && "text-fg-2")}>{c.title}</p>
                  <p className="truncate text-[11.5px] text-muted">
                    {c.gameTitle && !gameId && (
                      <button type="button" onClick={() => c.gameId && navigate("game", c.gameId)} className="hover:underline">
                        {c.gameTitle}
                      </button>
                    )}
                    {c.gameTitle && !gameId && " · "}
                    {done
                      ? t("challenges.doneOn", { date: formatDate(c.completedAt, lang) })
                      : c.kind === "playtime" && c.targetMinutes
                        ? t("challenges.playtimeProgress", {
                            current: formatPlaytime((c.progressMinutes ?? 0) * 60, lang),
                            target: formatPlaytime(c.targetMinutes * 60, lang),
                          })
                        : t(`challenges.kinds.${c.kind}`)}
                  </p>
                  {c.kind === "playtime" && !done && (
                    <div className="mt-1.5 h-1.5 overflow-hidden rounded-full bg-elevated">
                      <div className="h-full rounded-full bg-accent" style={{ width: `${Math.max(c.progress * 100, 1)}%` }} />
                    </div>
                  )}
                </div>
                <IconButton
                  size="sm"
                  label={t("common.more")}
                  onClick={(e) =>
                    openMenuAt(e.currentTarget, [
                      { label: t("common.edit"), icon: <Pencil />, onSelect: () => openDialog({ kind: "challenge", challengeId: c.id, gameId: c.gameId }) },
                      { label: t("common.delete"), icon: <Trash2 />, danger: true, onSelect: () => setDeleting(c) },
                    ])
                  }
                >
                  <MoreHorizontal className="size-4" />
                </IconButton>
              </li>
            );
          })}
        </ul>
      )}
      {deleting && (
        <ConfirmDialog
          open
          danger
          title={t("challenges.deleteTitle")}
          text={t("challenges.deleteText", { title: deleting.title })}
          confirmLabel={t("common.delete")}
          onClose={() => setDeleting(null)}
          onConfirm={async () => {
            try {
              await api.deleteChallenge(deleting.id);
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
