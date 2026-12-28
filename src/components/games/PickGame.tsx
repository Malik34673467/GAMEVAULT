import { useCallback, useEffect, useMemo, useRef, useState } from "react";
import { Dices, Info, Play } from "lucide-react";
import { useLanguage, useT } from "../../i18n";
import { data } from "../../lib/data";
import { cn, formatPlaytime } from "../../lib/format";
import { launchGame } from "../../lib/gameActions";
import { pickIndex } from "../../lib/pick";
import { STATUS_COLOR, STATUSES } from "../../lib/status";
import { motionReduced } from "../../lib/vault";
import { useNav } from "../../stores/nav";
import { toast } from "../../stores/toast";
import type { CompletionStatus, GameSummary } from "../../types/api";
import { Button } from "../ui/Button";
import { Toggle } from "../ui/Form";
import { Modal } from "../ui/Modal";
import { GameCover } from "./GameCover";
import { StatusPill } from "./StatusPill";

const CARD = 132;
const GAP = 12;
/** Position of the winner in the strip; the ones after it stay visible at the end. */
const STOP_AT = 34;
const SPIN_MS = 4200;

/** Remembered while GAMEVAULT runs: the last choices do not come again right away. */
const recent: number[] = [];
let lastStatuses: CompletionStatus[] = ["backlog", "playing", "unfinished"];
let lastInstalled = true;

/** "Was soll ich spielen?" – a strip of covers rolls and stops at one game. */
export function PickGame({ onClose }: { onClose: () => void }) {
  const t = useT();
  const lang = useLanguage();
  const [statuses, setStatuses] = useState<CompletionStatus[]>(lastStatuses);
  const [installed, setInstalled] = useState(lastInstalled);
  const [pool, setPool] = useState<GameSummary[] | null>(null);
  const [strip, setStrip] = useState<GameSummary[]>([]);
  const [run, setRun] = useState(0);
  const [done, setDone] = useState(false);
  const box = useRef<HTMLDivElement>(null);
  const track = useRef<HTMLDivElement>(null);

  useEffect(() => {
    lastStatuses = statuses;
    lastInstalled = installed;
    let alive = true;
    data
      .queryGames({ statuses, installed: installed ? true : null, groupRoblox: true, sort: "title" })
      .then((l) => alive && setPool(l))
      .catch(toast.error);
    return () => {
      alive = false;
    };
  }, [statuses, installed]);

  const winner = strip[STOP_AT] ?? null;

  const roll = useCallback(() => {
    if (!pool?.length) return;
    const chosen = pool[pickIndex(pool.map((g) => g.id), recent)]!;
    recent.push(chosen.id);
    if (recent.length > 6) recent.shift();
    const any = () => pool[Math.floor(Math.random() * pool.length)]!;
    setStrip(Array.from({ length: STOP_AT + 8 }, (_, i) => (i === STOP_AT ? chosen : any())));
    setDone(false);
    setRun((n) => n + 1);
  }, [pool]);

  // The strip runs once it is on the page.
  useEffect(() => {
    const el = track.current;
    if (!run || !el || !box.current) return;
    // Stops somewhere on the winning cover, not always in its middle.
    const miss = (Math.random() - 0.5) * CARD * 0.5;
    const x = -(STOP_AT * (CARD + GAP) + CARD / 2 - box.current.clientWidth / 2 + miss);
    const end = -(STOP_AT * (CARD + GAP) + CARD / 2 - box.current.clientWidth / 2);
    const quick = motionReduced();
    const a = el.animate([{ transform: "translateX(0)" }, { transform: `translateX(${x}px)` }], { duration: quick ? 1 : SPIN_MS, easing: "cubic-bezier(0.08, 0.72, 0.14, 1)", fill: "forwards" });
    a.onfinish = () => {
      el.animate([{ transform: `translateX(${x}px)` }, { transform: `translateX(${end}px)` }], { duration: quick ? 1 : 260, easing: "ease-out", fill: "forwards" });
      setDone(true);
    };
    return () => a.cancel();
  }, [run]);

  const toggle = (s: CompletionStatus) => setStatuses((l) => (l.includes(s) ? l.filter((x) => x !== s) : [...l, s]));
  const hint = useMemo(() => (pool == null ? "" : pool.length === 0 ? t("pick.none") : t("pick.pool", { n: pool.length })), [pool, t]);

  return (
    <Modal open onClose={onClose} title={t("pick.title")} width="lg">
      <div className="flex flex-wrap items-center gap-1.5">
        {STATUSES.map((s) => (
          <button
            key={s}
            type="button"
            aria-pressed={statuses.includes(s)}
            onClick={() => toggle(s)}
            className={cn(
              "inline-flex items-center gap-1.5 rounded-lg border px-2.5 py-1 text-xs transition-colors",
              statuses.includes(s) ? "border-accent bg-accent/15 text-fg" : "border-line text-fg-2 hover:border-line-strong hover:text-fg",
            )}
          >
            <span className="size-1.5 rounded-full" style={{ background: STATUS_COLOR[s] }} />
            {t(`completion.${s}`)}
          </button>
        ))}
        <label className="ml-auto flex cursor-pointer items-center gap-2 text-xs text-fg-2">
          {t("pick.installedOnly")}
          <Toggle label={t("pick.installedOnly")} checked={installed} onChange={setInstalled} />
        </label>
      </div>
      <p className="mt-2 text-xs text-muted">{statuses.length === 0 ? t("pick.allStatuses") : ""} {hint}</p>

      <div ref={box} className="gv-reel relative mt-4 h-[222px] overflow-hidden rounded-xl border border-line bg-bg-2">
        {strip.length > 0 ? (
          <div ref={track} key={run} className="absolute top-3 left-0 flex will-change-transform" style={{ gap: GAP }}>
            {strip.map((g, i) => (
              <div key={i} style={{ width: CARD }} className={cn("shrink-0 rounded-xl transition duration-300", done && (i === STOP_AT ? "ring-3 ring-accent ring-offset-3 ring-offset-bg-2" : "opacity-35"))}>
                <GameCover title={g.title} path={g.coverPath} banner={g.bannerPath} />
              </div>
            ))}
          </div>
        ) : (
          <div className="flex h-full items-center justify-center">
            <Dices className="size-14 text-line-strong" />
          </div>
        )}
        <span aria-hidden className="absolute inset-y-0 left-1/2 w-0.5 -translate-x-1/2 bg-accent shadow-[0_0_14px_var(--gv-accent)]" />
      </div>

      <div className="mt-5 flex min-h-16 flex-wrap items-center gap-4" aria-live="polite">
        {done && winner ? (
          <>
            <div className="gv-pop-in min-w-0 flex-1">
              <p className="truncate text-xl font-bold tracking-tight">{winner.title}</p>
              <p className="mt-1 flex flex-wrap items-center gap-2 text-[13px] text-fg-2">
                {winner.completionStatus !== "none" && <StatusPill status={winner.completionStatus} />}
                <span className="whitespace-nowrap">
                  {t(`platforms.${winner.platformId}`)} · {formatPlaytime(winner.playtimeSeconds, lang)}
                </span>
              </p>
            </div>
            <Button icon={<Info className="size-4" />} onClick={() => { onClose(); useNav.getState().navigate("game", winner.id); }}>
              {t("game.details")}
            </Button>
            <Button icon={<Dices className="size-4" />} onClick={roll}>
              {t("pick.again")}
            </Button>
            <Button variant="primary" icon={<Play className="size-4 fill-current" />} disabled={!winner.isInstalled} onClick={() => { onClose(); void launchGame(winner); }}>
              {t("game.play")}
            </Button>
          </>
        ) : (
          <Button variant="primary" size="lg" className="mx-auto min-w-52" icon={<Dices className="size-5" />} disabled={!pool?.length || (run > 0 && !done)} onClick={roll}>
            {run > 0 ? t("pick.rolling") : t("pick.roll")}
          </Button>
        )}
      </div>
    </Modal>
  );
}
