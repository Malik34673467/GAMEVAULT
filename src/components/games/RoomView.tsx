import { useEffect, useLayoutEffect, useMemo, useRef, useState } from "react";
import { createPortal } from "react-dom";
import { Info, Maximize2, Minimize2, Play, X } from "lucide-react";
import { useLanguage, useT } from "../../i18n";
import { fileUrl } from "../../lib/api";
import { cn, formatPlaytime, formatRelative, hueFor } from "../../lib/format";
import { launchGame } from "../../lib/gameActions";
import { STATUS_COLOR } from "../../lib/status";
import { motionReduced } from "../../lib/vault";
import { VaultRoom, type RoomGame } from "../../lib/vaultRoom";
import { useDialogs } from "../../stores/dialogs";
import { useNav } from "../../stores/nav";
import { useSettings } from "../../stores/settings";
import { useMayMove } from "../../stores/windowState";
import type { GameSummary } from "../../types/api";
import { Button, IconButton } from "../ui/Button";
import { EmptyState } from "../ui/Feedback";

/** Coming back from a game page ends where one left. */
let lastPlace: { key: string; z: number; yaw: number } | null = null;

/** The library as a 3D vault. Loaded only when somebody opens it. */
export function RoomView({ games, placeKey }: { games: GameSummary[]; placeKey: string }) {
  const t = useT();
  const lang = useLanguage();
  const navigate = useNav((s) => s.navigate);
  const accent = useSettings((s) => s.values.accentColor);
  const reduced = useSettings((s) => s.values.reducedMotion);
  const byTitle = useSettings((s) => s.values.librarySort.field === "title");
  const move = useMayMove();
  const dialog = useDialogs((s) => s.dialog != null);
  // Lives in its own element that moves to the page and back: full screen keeps the 3D picture.
  const [frame] = useState(() => Object.assign(document.createElement("div"), { className: "h-full" }));
  const seat = useRef<HTMLDivElement>(null);
  const host = useRef<HTMLDivElement>(null);
  const label = useRef<HTMLDivElement>(null);
  const slider = useRef<HTMLInputElement>(null);
  const room = useRef<VaultRoom | null>(null);
  const [selected, setSelected] = useState<number | null>(null);
  const [failed, setFailed] = useState(false);
  const [full, setFull] = useState(false);
  const [hint, setHint] = useState(true);

  // Playtime changes every minute while playing: only rebuild for things one can see.
  const shape = games.map((g) => `${g.id}|${g.title}|${g.coverPath}|${g.bannerPath}|${g.isInstalled}|${g.completionStatus}`).join("\n");
  const items = useMemo<RoomGame[]>(
    () =>
      games.map((g) => ({
        id: g.id,
        title: g.title,
        pictures: [fileUrl(g.coverPath), fileUrl(g.bannerPath)].filter((x): x is string => !!x),
        hue: hueFor(g.title),
        installed: g.isInstalled,
        gold: g.completionStatus === "completed",
        light: STATUS_COLOR[g.completionStatus],
      })),
    // eslint-disable-next-line react-hooks/exhaustive-deps
    [shape],
  );

  useEffect(() => {
    const el = host.current;
    if (!el) return;
    let started = -1;
    try {
      const r = new VaultRoom(
        el,
        items,
        {
          accent,
          letters: byTitle,
          still: reduced || motionReduced(),
          onHover: (g, x, y) => {
            const l = label.current;
            if (!l) return;
            l.style.opacity = g ? "1" : "0";
            if (g) {
              l.textContent = g.title;
              const half = l.offsetWidth / 2 + 8;
              const left = Math.max(half, Math.min(el.clientWidth - half, x));
              l.style.transform = `translate(-50%, -100%) translate(${Math.round(left)}px, ${Math.round(Math.max(38, y))}px)`;
            }
          },
          onSelect: (g) => setSelected(g?.id ?? null),
          onWalk: (p) => {
            if (slider.current && document.activeElement !== slider.current) slider.current.value = String(Math.round(p * 1000));
            if (started < 0) started = p;
            else if (Math.abs(p - started) > 0.02) setHint(false);
          },
        },
        lastPlace?.key === placeKey ? lastPlace : undefined,
      );
      room.current = r;
      el.focus({ preventScroll: true });
      return () => {
        lastPlace = { key: placeKey, ...r.place() };
        room.current = null;
        setSelected(null);
        r.dispose();
      };
    } catch {
      setFailed(true);
    }
  }, [items, accent, byTitle, reduced, placeKey]);

  useLayoutEffect(() => {
    (full ? document.body : seat.current)?.appendChild(frame);
    host.current?.focus({ preventScroll: true });
    return () => frame.remove();
  }, [full, frame, failed]);

  useEffect(() => room.current?.pause(!move), [move, items]);

  useEffect(() => {
    const onKey = (e: KeyboardEvent) => {
      if (e.key !== "Escape" || dialog) return;
      if (selected != null) room.current?.close();
      else setFull(false);
    };
    window.addEventListener("keydown", onKey);
    return () => window.removeEventListener("keydown", onKey);
  }, [selected, dialog]);

  if (failed) return <EmptyState icon={<Info />} title={t("room.failedTitle")} text={t("room.failedText")} />;
  const game = games.find((g) => g.id === selected);

  const view = (
    <div className={cn("overflow-hidden bg-[#07080c] text-[#f3f3f5]", full ? "fixed inset-0 z-[38]" : "relative h-full min-h-80 rounded-2xl border border-line")}>
      <div ref={host} tabIndex={0} role="application" aria-label={t("room.aria")} className="absolute inset-0 cursor-grab outline-none" />
      <div ref={label} aria-hidden className="pointer-events-none absolute top-0 left-0 max-w-64 truncate rounded-lg bg-black/75 px-2.5 py-1 text-[13px] font-medium whitespace-nowrap opacity-0 transition-opacity duration-100" />

      <div className="absolute top-3 right-3 flex gap-2">
        <IconButton label={full ? t("room.small") : t("room.full")} onClick={() => setFull((f) => !f)} className="bg-black/55 text-white hover:bg-black/80">
          {full ? <Minimize2 className="size-4" /> : <Maximize2 className="size-4" />}
        </IconButton>
      </div>

      <div className={cn("pointer-events-none absolute inset-x-0 bottom-14 flex justify-center transition-opacity duration-500", (!hint || game) && "opacity-0")}>
        <p className="rounded-xl bg-black/70 px-4 py-2 text-center text-[13px] text-white/85">{t("room.hint")}</p>
      </div>

      <div className={cn("absolute inset-x-0 bottom-3 flex justify-center transition-opacity duration-200", game && "pointer-events-none opacity-0")}>
        <input
          ref={slider}
          type="range"
          min={0}
          max={1000}
          defaultValue={0}
          aria-label={t("room.slider")}
          onChange={(e) => room.current?.walkTo(Number(e.target.value) / 1000)}
          onPointerUp={(e) => {
            e.currentTarget.blur();
            host.current?.focus({ preventScroll: true });
          }}
          className="w-[min(420px,60%)] accent-accent"
        />
      </div>

      {game && (
        <aside className="gv-pop-in absolute top-1/2 left-[57%] w-[min(300px,40%)] -translate-y-1/2 rounded-2xl border border-white/12 bg-[#0d0f15]/88 p-5 shadow-gv">
          <button type="button" aria-label={t("common.close")} onClick={() => room.current?.close()} className="absolute top-3 right-3 rounded-md p-1 text-white/60 hover:bg-white/10 hover:text-white">
            <X className="size-4" />
          </button>
          <h2 className="pr-6 text-[19px] leading-6 font-bold">{game.title}</h2>
          <p className="mt-2 flex items-center gap-2 text-[13px] text-white/75">
            <span className="size-2 rounded-full" style={{ background: STATUS_COLOR[game.completionStatus] }} />
            {t(`completion.${game.completionStatus}`)}
          </p>
          <dl className="mt-4 space-y-1.5 text-[13px]">
            <Line name={t("library.columns.playtime")} value={formatPlaytime(game.playtimeSeconds, lang)} />
            <Line name={t("library.columns.lastPlayed")} value={formatRelative(game.lastPlayedAt, lang)} />
            <Line name={t("library.columns.platform")} value={t(`platforms.${game.platformId}`)} />
          </dl>
          <div className="mt-5 flex flex-wrap gap-2.5">
            {game.isInstalled && (
              <Button variant="primary" icon={<Play className="size-4 fill-current" />} onClick={() => void launchGame(game)}>
                {t("game.play")}
              </Button>
            )}
            <Button onClick={() => navigate("game", game.id)}>{t("room.details")}</Button>
          </div>
        </aside>
      )}
    </div>
  );
  return (
    <div ref={seat} className="h-full">
      {createPortal(view, frame)}
    </div>
  );
}

const Line = ({ name, value }: { name: string; value: string }) => (
  <div className="flex justify-between gap-4">
    <dt className="text-white/55">{name}</dt>
    <dd className="truncate text-right">{value}</dd>
  </div>
);
