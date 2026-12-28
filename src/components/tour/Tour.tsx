import { useEffect, useLayoutEffect, useRef, useState } from "react";
import { ArrowLeft, ArrowRight } from "lucide-react";
import { useT } from "../../i18n";
import { useLogo } from "../../lib/logo";
import { uiZoom } from "../../lib/zoom";
import { useNav } from "../../stores/nav";
import { useSettings } from "../../stores/settings";
import { endTour, moveTour, startTour, TOUR, useTour } from "../../stores/tour";
import { Button } from "../ui/Button";

interface Box {
  left: number;
  top: number;
  width: number;
  height: number;
}

const PAD = 6;
const GAP = 16;
const EDGE = 16;

/** Follows the highlighted element (pages load, windows get resized). */
function useTarget(name: string | undefined, step: number): Box | null {
  const [box, setBox] = useState<Box | null>(null);
  useLayoutEffect(() => {
    if (!name) return setBox(null);
    let raf = 0;
    let last = "";
    const look = () => {
      raf = requestAnimationFrame(look);
      const el = document.querySelector(`[data-tour="${name}"]`);
      const r = el?.getBoundingClientRect();
      const z = uiZoom();
      const next = r && r.width > 0 ? { left: r.left / z - PAD, top: r.top / z - PAD, width: r.width / z + PAD * 2, height: r.height / z + PAD * 2 } : null;
      const key = JSON.stringify(next);
      if (key !== last) {
        last = key;
        setBox(next);
      }
    };
    look();
    return () => cancelAnimationFrame(raf);
  }, [name, step]);
  return box;
}

/** Where the bubble fits: right of the element, below it, or left of it. */
function place(box: Box | null, w: number, h: number): { left: number; top: number } {
  const z = uiZoom();
  const W = window.innerWidth / z;
  const H = window.innerHeight / z;
  const clampX = (x: number) => Math.max(EDGE, Math.min(x, W - w - EDGE));
  const clampY = (y: number) => Math.max(EDGE, Math.min(y, H - h - EDGE));
  if (!box) return { left: (W - w) / 2, top: (H - h) / 2 };
  const middle = clampY(box.top + box.height / 2 - h / 2);
  if (box.left + box.width + GAP + w + EDGE <= W && box.left < W / 3) return { left: box.left + box.width + GAP, top: middle };
  if (box.top + box.height + GAP + h + EDGE <= H) return { left: clampX(box.left + box.width / 2 - w / 2), top: box.top + box.height + GAP };
  return { left: clampX(box.left - GAP - w), top: middle };
}

/** `ready`: setup is done and nothing else covers the window. */
export function Tour({ ready }: { ready: boolean }) {
  const pending = useSettings((s) => s.values.tourState === "pending");
  const step = useTour((s) => s.step);
  useEffect(() => {
    if (!ready || !pending) return;
    // It comes once. Closing GAMEVAULT in the middle does not bring it back.
    const timer = setTimeout(() => {
      startTour();
      void useSettings.getState().set("tourState", "done").catch(() => undefined);
    }, 700);
    return () => clearTimeout(timer);
  }, [ready, pending]);
  return step == null ? null : <Bubble step={step} />;
}

function Bubble({ step }: { step: number }) {
  const t = useT();
  const logo = useLogo();
  const s = TOUR[step]!;
  const box = useTarget(s.target, step);
  const card = useRef<HTMLDivElement>(null);
  const [size, setSize] = useState({ w: 380, h: 200 });
  const first = step === 0;
  const last = step === TOUR.length - 1;

  useEffect(() => {
    if (s.page && useNav.getState().current.page !== s.page) useNav.getState().navigate(s.page);
  }, [s.page]);
  useLayoutEffect(() => {
    const el = card.current;
    if (el) setSize({ w: el.offsetWidth, h: el.offsetHeight });
    el?.focus({ preventScroll: true });
  }, [step]);
  useEffect(() => {
    const onKey = (e: KeyboardEvent) => {
      if (e.key === "Escape") endTour();
      else if (e.key === "ArrowRight" || e.key === "Enter") moveTour(1);
      else if (e.key === "ArrowLeft") moveTour(-1);
      else return;
      e.preventDefault();
      e.stopPropagation();
    };
    window.addEventListener("keydown", onKey, true);
    return () => window.removeEventListener("keydown", onKey, true);
  }, []);

  const pos = place(box, size.w, size.h);
  return (
    <div className="gv-fade-in fixed inset-0 z-[95]" role="presentation">
      {/* The dark part is the shadow of the bright window – one element, nothing to cut out. */}
      {box ? (
        <div className="pointer-events-none absolute rounded-xl ring-2 ring-accent transition-all duration-300 ease-out" style={{ ...box, boxShadow: "0 0 0 9999px rgb(6 7 9 / 0.68)" }} />
      ) : (
        <div className="absolute inset-0 bg-[rgb(6_7_9/0.68)]" />
      )}
      <div
        ref={card}
        role="dialog"
        aria-modal="true"
        aria-label={t("tour.label")}
        tabIndex={-1}
        className="absolute w-[380px] max-w-[calc(100%-32px)] rounded-2xl border border-line bg-card p-5 shadow-gv outline-none transition-[left,top] duration-300 ease-out"
        style={pos}
      >
        {!s.target && <img src={logo} alt="" className="mb-4 size-14 rounded-2xl" />}
        <h2 className="text-[17px] font-semibold">{t(`tour.${s.id}.title`)}</h2>
        <p className="mt-1.5 text-sm leading-relaxed text-fg-2" aria-live="polite">
          {t(`tour.${s.id}.text`)}
        </p>
        <div className="mt-5 flex items-center gap-2">
          {!last && (
            <button type="button" onClick={endTour} className="-ml-2 rounded-lg px-2 py-1.5 text-[13px] text-muted hover:text-fg">
              {t("tour.skip")}
            </button>
          )}
          <span className="mr-auto text-xs text-muted tabular-nums" aria-label={t("tour.of", { n: step + 1, total: TOUR.length })}>
            {!first && !last && `${step} / ${TOUR.length - 2}`}
          </span>
          {!first && !last && (
            <Button size="sm" variant="ghost" icon={<ArrowLeft className="size-4" />} onClick={() => moveTour(-1)}>
              {t("tour.back")}
            </Button>
          )}
          <Button size="sm" variant="primary" onClick={() => moveTour(1)}>
            {first ? t("tour.start") : last ? t("tour.finish") : t("tour.next")}
            {!last && <ArrowRight className="size-4" />}
          </Button>
        </div>
      </div>
    </div>
  );
}
