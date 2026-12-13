import { useEffect, useState } from "react";
import { BadgeCheck, Info } from "lucide-react";
import { useLanguage, useT } from "../../i18n";
import { api } from "../../lib/api";
import { cn, formatDate } from "../../lib/format";
import type { GameBadges } from "../../types/api";

/**
 * Steam badges of one game. Steam keeps badges only on its servers (no local files),
 * so this shows what the last Steam Web API sync returned – nothing is guessed.
 */
export function GameBadgesCard({ gameId, apiKeySet }: { gameId: number; apiKeySet: boolean }) {
  const t = useT();
  const lang = useLanguage();
  const [b, setB] = useState<GameBadges | null>(null);

  useEffect(() => {
    api.gameBadges(gameId).then(setB).catch(() => setB(null));
  }, [gameId]);

  if (!b || !b.isSteam) return null;
  const normal = b.badges.find((x) => !x.foil);
  const foil = b.badges.find((x) => x.foil);

  return (
    <section>
      <h2 className="mb-3 text-[15px] font-semibold">{t("gameBadges.title")}</h2>
      {!apiKeySet || !b.synced ? (
        <p className="flex items-start gap-2 rounded-lg border border-line bg-card px-4 py-3 text-[12.5px] text-fg-2">
          <Info className="mt-0.5 size-4 shrink-0 text-muted" />
          {apiKeySet ? t("gameBadges.notSynced") : t("gameBadges.needKey")}
        </p>
      ) : b.badges.length === 0 ? (
        <p className="rounded-lg border border-line bg-card px-4 py-3 text-[12.5px] text-fg-2">{t("gameBadges.none")}</p>
      ) : (
        <div className="grid grid-cols-1 gap-3 sm:grid-cols-2">
          {normal && (
            <BadgeTile
              title={t("gameBadges.normal")}
              level={normal.level}
              max={5}
              xp={normal.xp}
              date={normal.completedAt ? formatDate(normal.completedAt, lang) : null}
              foil={false}
            />
          )}
          {foil && (
            <BadgeTile
              title={t("gameBadges.foil")}
              level={foil.level}
              max={1}
              xp={foil.xp}
              date={foil.completedAt ? formatDate(foil.completedAt, lang) : null}
              foil
            />
          )}
          {!foil && <p className="self-center text-[12px] text-muted">{t("gameBadges.noFoil")}</p>}
        </div>
      )}
      {b.synced && b.syncedAt && (
        <p className="mt-2 text-[11px] text-muted">{t("gameBadges.source", { date: formatDate(b.syncedAt, lang) })}</p>
      )}
    </section>
  );
}

function BadgeTile({ title, level, max, xp, date, foil }: { title: string; level: number; max: number; xp: number; date: string | null; foil: boolean }) {
  const t = useT();
  return (
    <div className={cn("flex items-center gap-4 rounded-xl border bg-card px-4 py-3", foil ? "border-warning/50" : "border-line")}>
      <div className={cn("relative grid size-12 shrink-0 place-items-center rounded-full border-2", foil ? "border-warning" : "border-accent")}>
        <BadgeCheck className={cn("size-6", foil ? "text-warning" : "text-accent")} />
        <span className="absolute -right-1 -bottom-1 grid size-5 place-items-center rounded-full bg-elevated text-[10px] font-bold tabular-nums">{level}</span>
      </div>
      <div className="min-w-0 flex-1">
        <p className="text-[13px] font-semibold">{title}</p>
        <p className="text-[11.5px] text-fg-2">{t("gameBadges.level", { level, max, xp })}</p>
        {max > 1 && (
          <div className="mt-1.5 flex gap-1">
            {Array.from({ length: max }, (_, i) => (
              <span key={i} className={cn("h-1.5 flex-1 rounded-full", i < level ? "bg-accent" : "bg-elevated")} />
            ))}
          </div>
        )}
        {date && <p className="mt-1 text-[11px] text-muted">{t("gameBadges.earned", { date })}</p>}
      </div>
    </div>
  );
}
