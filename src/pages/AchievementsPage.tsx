import { useEffect, useState } from "react";
import { Award, KeyRound, Percent, RefreshCw, Sparkles, Trophy, X } from "lucide-react";
import { useLanguage, useT } from "../i18n";
import { api } from "../lib/api";
import { isDemo } from "../lib/data";
import { cn, formatDate, formatRelative } from "../lib/format";
import { useLibrary } from "../stores/library";
import { useNav } from "../stores/nav";
import { useSettings } from "../stores/settings";
import type { AchievementOverview, IntegrationsInfo } from "../types/api";
import { AchievementIcon, ChallengeList, useAchievementSync } from "../components/insights/AchievementParts";
import { StatTile } from "../components/insights/Charts";
import { GameCover } from "../components/games/GameCover";
import { Button } from "../components/ui/Button";
import { EmptyState } from "../components/ui/Feedback";

export function AchievementsPage() {
  const t = useT();
  const lang = useLanguage();
  const version = useLibrary((s) => s.version);
  const demo = useSettings((s) => s.values.demoMode);
  const navigate = useNav((s) => s.navigate);
  const [o, setO] = useState<AchievementOverview | null>(null);
  const [info, setInfo] = useState<IntegrationsInfo | null>(null);
  const { sync, busy, progress } = useAchievementSync();

  useEffect(() => {
    if (demo || isDemo()) return;
    api.achievementsOverview().then(setO).catch(() => setO(null));
    api.integrationsInfo().then(setInfo).catch(() => setInfo(null));
  }, [version, demo]);

  if (demo) return <EmptyState icon={<Trophy />} title={t("achievementsPage.title")} text={t("statsPage.demo")} />;

  const keySet = info?.steamApiKeySet ?? false;
  const pct = o && o.total > 0 ? Math.round((o.unlocked / o.total) * 100) : 0;

  return (
    <div className="space-y-6 pb-10">
      <header className="flex flex-wrap items-end justify-between gap-4">
        <div>
          <h1 className="text-[26px] font-bold tracking-tight">{t("achievementsPage.title")}</h1>
          <p className="mt-1 text-sm text-fg-2">{t("achievementsPage.subtitle")}</p>
        </div>
        {keySet && (
          <div className="flex items-center gap-3">
            {o?.lastSyncAt && <span className="text-xs text-muted">{t("achievementsPage.lastSync", { when: formatRelative(o.lastSyncAt, lang) })}</span>}
            {progress && (
              <span className="text-xs text-fg-2 tabular-nums">
                {progress.done}/{progress.total}
              </span>
            )}
            {busy ? (
              <Button icon={<X className="size-4" />} onClick={() => void api.achievementsSyncCancel()}>
                {t("common.cancel")}
              </Button>
            ) : (
              <Button variant="primary" icon={<RefreshCw className="size-4" />} onClick={() => void sync(null)}>
                {t("achievementsPage.syncAll")}
              </Button>
            )}
          </div>
        )}
      </header>

      {!keySet && (
        <div className="flex flex-wrap items-center gap-4 rounded-xl border border-accent/30 bg-accent/8 px-5 py-4">
          <KeyRound className="size-5 shrink-0 text-accent" />
          <div className="min-w-60 flex-1 text-sm">
            <p className="font-medium">{t("achievementsPage.keyTitle")}</p>
            <p className="mt-0.5 text-fg-2">{t("achievementsPage.keyText")}</p>
          </div>
          <Button onClick={() => navigate("settings")}>{t("achievementsPage.openSettings")}</Button>
        </div>
      )}

      <div className="grid grid-cols-2 gap-4 lg:grid-cols-4">
        <StatTile icon={<Trophy />} label={t("achievementsPage.unlocked")} value={o ? `${o.unlocked} / ${o.total}` : "—"} />
        <StatTile icon={<Percent />} label={t("achievementsPage.completion")} value={o && o.total ? `${pct} %` : "—"} />
        <StatTile icon={<Award />} label={t("achievementsPage.perfect")} value={o ? String(o.perfectGames) : "—"} />
        <StatTile icon={<Sparkles />} label={t("achievementsPage.gamesWith")} value={o ? String(o.gamesWithAchievements) : "—"} />
      </div>
      <p className="text-xs text-muted">{t("achievementsPage.limits")}</p>

      <div className="grid grid-cols-1 gap-6 xl:grid-cols-[1fr_420px]">
        <section className="rounded-xl border border-line bg-card p-5">
          <h2 className="mb-4 text-[15px] font-semibold">{t("achievementsPage.byGame")}</h2>
          {!o || o.games.length === 0 ? (
            <p className="py-6 text-center text-sm text-muted">{keySet ? t("achievementsPage.noneYet") : t("achievementsPage.noneWithoutKey")}</p>
          ) : (
            <ul className="space-y-1.5">
              {o.games.map((g) => {
                const p = g.total ? g.unlocked / g.total : 0;
                return (
                  <li key={g.gameId}>
                    <button type="button" onClick={() => navigate("game", g.gameId)} className="flex w-full items-center gap-3 rounded-lg p-1.5 text-left hover:bg-elevated/60">
                      <div className="w-9 shrink-0">
                        <GameCover title={g.title} path={g.coverPath} banner={g.bannerPath} rounded="rounded" showTitle={false} className="text-[6px]" />
                      </div>
                      <div className="min-w-0 flex-1">
                        <div className="flex items-baseline justify-between gap-2 text-[13px]">
                          <span className="truncate font-medium">{g.title}</span>
                          <span className={cn("shrink-0 text-xs tabular-nums", p === 1 ? "text-success" : "text-fg-2")}>
                            {g.unlocked}/{g.total}
                          </span>
                        </div>
                        <div className="mt-1.5 h-1.5 overflow-hidden rounded-full bg-elevated">
                          <div className={cn("h-full rounded-full", p === 1 ? "bg-success" : "bg-accent")} style={{ width: `${Math.max(p * 100, 1)}%` }} />
                        </div>
                      </div>
                    </button>
                  </li>
                );
              })}
            </ul>
          )}
        </section>

        <section className="h-fit rounded-xl border border-line bg-card p-5">
          <h2 className="mb-4 text-[15px] font-semibold">{t("achievementsPage.recent")}</h2>
          {!o || o.recent.length === 0 ? (
            <p className="py-6 text-center text-sm text-muted">{t("achievementsPage.noRecent")}</p>
          ) : (
            <ul className="space-y-3">
              {o.recent.map((a) => (
                <li key={a.id} className="flex items-center gap-3">
                  <AchievementIcon a={a} size={36} />
                  <div className="min-w-0 flex-1">
                    <p className="truncate text-[13px] font-medium">{a.title}</p>
                    <p className="truncate text-[11.5px] text-muted">
                      {a.gameTitle} · {formatDate(a.unlockedAt, lang)}
                    </p>
                  </div>
                </li>
              ))}
            </ul>
          )}
        </section>
      </div>

      <section className="rounded-xl border border-line bg-card p-5">
        <ChallengeList gameId={null} />
        <p className="mt-3 text-xs text-muted">{t("challenges.separateHint")}</p>
      </section>
    </div>
  );
}
