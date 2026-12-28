import { useEffect, useRef, useState } from "react";
import { useLanguage, useT } from "../../i18n";
import { data } from "../../lib/data";
import { formatPlaytime } from "../../lib/format";
import { useLogo } from "../../lib/logo";
import { motionReduced } from "../../lib/vault";
import { DEFAULT_SETTINGS, useSettings } from "../../stores/settings";
import type { GameSummary, LibraryOverview } from "../../types/api";

/** The film credits of GAMEVAULT, with the own games in the leading roles. */
export function FilmCredits({ onClose }: { onClose: () => void }) {
  const t = useT();
  const lang = useLanguage();
  const logo = useLogo();
  const name = useSettings((s) => s.values.profileName);
  const [stars, setStars] = useState<GameSummary[] | null>(null);
  const [all, setAll] = useState<LibraryOverview | null>(null);
  const roll = useRef<HTMLDivElement>(null);
  const still = motionReduced();

  useEffect(() => {
    void Promise.all([data.queryGames({ sort: "playtime", sortDir: "desc", limit: 5, groupRoblox: true }), data.overview()])
      .then(([games, o]) => {
        setStars(games.filter((g) => g.playtimeSeconds >= 3600));
        setAll(o);
      })
      .catch(onClose);
  }, [onClose]);
  useEffect(() => {
    const close = (e: Event) => {
      e.preventDefault();
      onClose();
    };
    // The clicks that brought us here are still coming in.
    const arm = setTimeout(() => {
      window.addEventListener("keydown", close);
      window.addEventListener("pointerdown", close);
    }, 900);
    return () => {
      clearTimeout(arm);
      window.removeEventListener("keydown", close);
      window.removeEventListener("pointerdown", close);
    };
  }, [onClose]);

  if (!stars || !all) return null;
  const me = name === DEFAULT_SETTINGS.profileName ? t("secrets.credits.you") : name;
  const more = Math.max(0, all.totalGames - stars.length);
  const parts: Array<[string, string[]]> = [
    [t("secrets.credits.direction"), [me]],
    [t("secrets.credits.code"), [`${me} & Claude`]],
    ...(stars.length ? [[t("secrets.credits.cast"), stars.map((g) => `${g.title}, ${formatPlaytime(g.playtimeSeconds, lang)}`)] as [string, string[]]] : []),
    ...(more ? [[t("secrets.credits.extras"), [t("secrets.credits.extrasText", { n: more })]] as [string, string[]]] : []),
    [t("secrets.credits.time"), [formatPlaytime(all.totalPlaytimeSeconds, lang)]],
    [t("secrets.credits.catering"), [t("secrets.credits.cateringText")]],
    [t("secrets.credits.stunts"), [t("secrets.credits.stuntsText")]],
  ];
  return (
    <div className="fixed inset-0 z-[180] overflow-hidden bg-black text-white" role="dialog" aria-modal="true" aria-label={t("secrets.names.credits")}>
      <div ref={roll} className={still ? "h-full overflow-y-auto py-16 text-center" : "secret-roll text-center"} onAnimationEnd={onClose}>
        <img src={logo} alt="" className="mx-auto size-24 rounded-3xl" />
        <p className="mt-6 text-3xl font-bold tracking-[0.2em]">GAMEVAULT</p>
        <p className="mt-2 text-sm text-white/55">{t("secrets.credits.sub")}</p>
        {parts.map(([title, lines]) => (
          <div key={title} className="mt-16">
            <p className="text-sm text-white/55">{title}</p>
            {lines.map((l) => (
              <p key={l} className="mt-1.5 text-xl font-semibold">
                {l}
              </p>
            ))}
          </div>
        ))}
        <p className="mx-auto mt-24 max-w-md text-sm leading-relaxed text-white/60">{t("secrets.credits.note")}</p>
        <p className="mt-24 text-2xl font-semibold">{t("secrets.credits.end")}</p>
      </div>
      <div className="pointer-events-none absolute inset-x-0 top-0 h-32 bg-gradient-to-b from-black to-transparent" />
      <div className="pointer-events-none absolute inset-x-0 bottom-0 h-32 bg-gradient-to-t from-black to-transparent" />
    </div>
  );
}
