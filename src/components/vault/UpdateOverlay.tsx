import { useMemo } from "react";
import { Sparkles } from "lucide-react";
import { useT } from "../../i18n";
import { formatBytes } from "../../lib/format";
import { useLanguage } from "../../i18n";
import { changelogPoints, shortPoint } from "../../lib/vault";
import { useUpdate } from "../../stores/update";
import { LoadingTip } from "./LoadingTip";
import { VaultDoor } from "./VaultDoor";

/** Full-screen update: the vault wheel turns while the new version comes in. */
export function UpdateOverlay() {
  const t = useT();
  const lang = useLanguage();
  const installing = useUpdate((s) => s.installing);
  const progress = useUpdate((s) => s.progress);
  const version = useUpdate((s) => s.available?.version ?? s.installingVersion);
  const notes = useUpdate((s) => s.available?.notes ?? null);
  const points = useMemo(() => changelogPoints(notes, 6).map(shortPoint), [notes]);
  if (!installing) return null;

  const total = progress?.total ?? null;
  const part = total ? Math.min(1, (progress?.downloaded ?? 0) / total) : null;
  const finished = part != null && part >= 1;
  return (
    <div className="vault gv-fade-in" data-kind="update" data-busy={finished ? "installing" : "loading"} data-tauri-drag-region role="alertdialog" aria-label={t("update.screen.title", { version: version ?? "" })}>
      <div className="vault-wall" data-solid="true" data-tauri-drag-region />
      <div className="absolute inset-0 flex items-center justify-center gap-[7vw] px-[6vw]" data-tauri-drag-region>
        <div className="relative shrink-0" style={{ width: "min(46vmin, 430px)", height: "min(46vmin, 430px)", ["--vault-size" as string]: "min(46vmin, 430px)" }}>
          <div className="vault-frame" />
          <div className="vault-door">
            <VaultDoor progress={part ?? 0} />
          </div>
        </div>
        <div className="w-[min(38vw,460px)]">
          <p className="text-[13px] font-semibold tracking-[0.14em] text-white/55 uppercase">{t("update.screen.kicker")}</p>
          <h1 className="mt-1.5 text-[34px] leading-tight font-bold tracking-tight">{t("update.screen.title", { version: version ?? "" })}</h1>
          <p className="mt-5 flex items-baseline gap-3">
            <span className="text-[52px] leading-none font-bold tabular-nums">{Math.round((part ?? 0) * 100)}</span>
            <span className="text-xl font-semibold text-white/55">%</span>
          </p>
          <p className="mt-2 min-h-5 text-sm text-white/70" aria-live="polite">
            {finished ? t("update.screen.installing") : total ? t("update.screen.loading", { done: formatBytes(progress?.downloaded ?? 0, lang), total: formatBytes(total, lang) }) : t("update.screen.starting")}
          </p>
          {points.length > 0 && (
            <div className="mt-7 border-t border-white/12 pt-5">
              <p className="mb-2.5 text-[13px] font-semibold text-white/85">{t("update.screen.news")}</p>
              <ul className="space-y-2">
                {points.map((p) => (
                  <li key={p} className="flex gap-2.5 text-[13.5px] leading-snug text-white/75">
                    <Sparkles className="mt-0.5 size-3.5 shrink-0 text-accent-2" />
                    {p}
                  </li>
                ))}
              </ul>
            </div>
          )}
        </div>
      </div>
      <LoadingTip className="absolute inset-x-0 bottom-9 text-center text-white/60" />
    </div>
  );
}
