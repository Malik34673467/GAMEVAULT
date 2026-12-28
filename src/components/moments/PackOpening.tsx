import { useEffect, useRef, useState, type CSSProperties } from "react";
import { Play } from "lucide-react";
import { useT } from "../../i18n";
import { cn, hueFor } from "../../lib/format";
import { launchGame } from "../../lib/gameActions";
import { useLogo } from "../../lib/logo";
import { motionReduced } from "../../lib/vault";
import { useLibrary } from "../../stores/library";
import { useNav } from "../../stores/nav";
import { PACK_CARDS, packDone, packOpened, type Pack } from "../../stores/unpack";
import { GameCover } from "../games/GameCover";
import { Button } from "../ui/Button";

type Step = "closed" | "torn" | "cards";

/** A foil pack with the new games. Pull along the edge (or click), then turn the cards. */
export function PackOpening({ pack }: { pack: Pack }) {
  const t = useT();
  const logo = useLogo();
  const navigate = useNav((s) => s.navigate);
  // Stays the same while it is open, even if another game arrives.
  const [games] = useState(pack.games);
  const cards = games.slice(0, PACK_CARDS);
  const more = games.length - cards.length;
  const [step, setStep] = useState<Step>("closed");
  const [tear, setTear] = useState(0);
  const [turned, setTurned] = useState<number[]>([]);
  const [leaving, setLeaving] = useState(false);
  const panel = useRef<HTMLDivElement>(null);
  const drag = useRef<{ x: number; width: number } | null>(null);
  const timers = useRef<Array<ReturnType<typeof setTimeout>>>([]);
  const after = (ms: number, f: () => void) => timers.current.push(setTimeout(f, motionReduced() ? 0 : ms));

  useEffect(() => {
    panel.current?.focus({ preventScroll: true });
    const list = timers.current;
    return () => list.forEach(clearTimeout);
  }, []);

  const open = () => {
    if (step !== "closed") return;
    packOpened();
    setTear(1);
    setStep("torn");
    after(620, () => setStep("cards"));
  };
  const all = turned.length === cards.length;
  const turn = (id: number) => setTurned((l) => (l.includes(id) ? l : [...l, id]));
  const turnAll = () => cards.filter((g) => !turned.includes(g.id)).forEach((g, i) => after(i * 170, () => turn(g.id)));
  const close = (then?: () => void) => {
    if (leaving) return;
    setLeaving(true);
    after(220, () => {
      packDone();
      then?.();
    });
  };
  const next = () => (step === "closed" ? open() : step === "cards" && !all ? turnAll() : undefined);

  useEffect(() => {
    const onKey = (e: KeyboardEvent) => {
      if (e.key === "Escape") close();
      else if (e.key === "Enter" && !(e.target as HTMLElement).closest("button")) next();
    };
    window.addEventListener("keydown", onKey);
    return () => window.removeEventListener("keydown", onKey);
  });

  const label = games.length === 1 ? t("unpack.one") : t("unpack.many", { n: games.length });
  const single = cards.length === 1 ? cards[0]! : null;

  return (
    <div ref={panel} tabIndex={-1} className="moment pack outline-none" data-leaving={leaving} data-step={step} role="dialog" aria-modal="true" aria-label={label}>
      <div className="pack-glow" aria-hidden />
      {step !== "cards" && (
        <div className="relative flex h-full flex-col items-center justify-center">
          <button
            type="button"
            className="pack-foil"
            aria-label={t("unpack.open")}
            style={{ ["--tear" as string]: tear } as CSSProperties}
            onPointerDown={(e) => {
              drag.current = { x: e.clientX, width: e.currentTarget.getBoundingClientRect().width };
              e.currentTarget.setPointerCapture(e.pointerId);
            }}
            onPointerMove={(e) => {
              const d = drag.current;
              if (!d || step !== "closed") return;
              const way = Math.min(1, Math.abs(e.clientX - d.x) / (d.width * 0.8));
              setTear(way);
              if (way >= 1) open();
            }}
            onPointerUp={() => {
              drag.current = null;
              if (step === "closed" && tear > 0.05) setTear(0);
            }}
            // After pulling only a little the pack stays closed; a plain click opens it.
            onClick={() => tear < 0.05 && open()}
          >
            <span className="pack-half pack-bottom">
              <PackFace logo={logo} label={label} />
            </span>
            <span className="pack-half pack-top">
              <PackFace logo={logo} label={label} />
            </span>
            <span className="pack-cut" />
          </button>
          <p className={cn("mt-9 text-[15px] text-white/70 transition-opacity duration-200", step !== "closed" && "opacity-0")}>{t("unpack.hint")}</p>
        </div>
      )}
      {step === "cards" && (
        <div className="relative flex h-full flex-col items-center justify-center px-8">
          <h1 className="pack-title text-center text-[min(6.5vmin,46px)] leading-tight font-extrabold tracking-tight">{label}</h1>
          <div className="pack-cards" style={{ ["--n" as string]: cards.length } as CSSProperties}>
            {cards.map((g, i) => {
              const up = turned.includes(g.id);
              return (
                <div key={g.id} className="pack-slot" style={{ ["--i" as string]: i - (cards.length - 1) / 2, ["--delay" as string]: `${i * 70}ms` } as CSSProperties}>
                  <button
                    type="button"
                    className="pack-card"
                    data-up={up}
                    aria-label={up ? g.title : t("unpack.turn", { n: i + 1 })}
                    onClick={() => (up ? close(() => navigate("game", g.id)) : turn(g.id))}
                    style={{ ["--hue" as string]: hueFor(g.title) } as CSSProperties}
                  >
                    <span className="pack-card-back">
                      <img src={logo} alt="" draggable={false} className="w-[44%] rounded-[22%]" />
                    </span>
                    <span className="pack-card-front">
                      <GameCover title={g.title} path={g.coverPath} banner={g.bannerPath} rounded="rounded-[14px]" className="text-[17px]" />
                      <span className="pack-shine" />
                    </span>
                  </button>
                  <p className="mt-4 line-clamp-2 min-h-10 text-center text-[14px] leading-5 font-semibold transition-opacity duration-300" style={{ opacity: up ? 1 : 0 }}>
                    {g.title}
                  </p>
                </div>
              );
            })}
          </div>
          {more > 0 && <p className="mt-1 text-[14px] text-white/65">{more === 1 ? t("unpack.moreOne") : t("unpack.more", { n: more })}</p>}
          <div className="mt-6 flex h-11 items-center gap-3">
            {!all ? (
              <Button size="lg" variant="primary" onClick={turnAll}>
                {cards.length === 1 ? t("unpack.turnOne") : t("unpack.turnAll")}
              </Button>
            ) : (
              <>
                {single?.isInstalled ? (
                  <Button size="lg" variant="primary" icon={<Play className="size-4 fill-current" />} onClick={() => close(() => void launchGame(single))}>
                    {t("game.play")}
                  </Button>
                ) : (
                  <Button
                    size="lg"
                    variant="primary"
                    onClick={() =>
                      close(() => {
                        if (single) return navigate("game", single.id);
                        useLibrary.getState().setView({ kind: "recentlyAdded" });
                        navigate("library");
                      })
                    }
                  >
                    {single ? t("moments.creditsGame") : t("unpack.toLibrary")}
                  </Button>
                )}
                <Button size="lg" onClick={() => close()}>
                  {t("moments.creditsDone")}
                </Button>
              </>
            )}
          </div>
        </div>
      )}
      {!all && <button type="button" onClick={() => close()} className="absolute top-6 right-7 rounded-lg px-3 py-1.5 text-[13px] text-white/60 transition-colors hover:bg-white/10 hover:text-white">
        {t("unpack.skip")}
      </button>}
    </div>
  );
}

function PackFace({ logo, label }: { logo: string; label: string }) {
  return (
    <span className="pack-face">
      <span className="pack-crimp pack-crimp-top" />
      <span className="pack-ring" />
      <img src={logo} alt="" draggable={false} className="pack-logo" />
      <span className="pack-name">GAMEVAULT</span>
      <span className="pack-label">{label}</span>
      <span className="pack-crimp pack-crimp-bottom" />
      <span className="pack-sheen" />
    </span>
  );
}
