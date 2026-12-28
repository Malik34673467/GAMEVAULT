import { useCallback, useEffect, useRef, useState } from "react";
import { X } from "lucide-react";
import { useLanguage, useT } from "../../i18n";
import { locale } from "../../lib/dates";
import { cn } from "../../lib/format";
import { dialDistance, newCombination, NUMBERS, tremble } from "../../lib/safe";
import { Button, IconButton } from "../ui/Button";

const KEY = "gv.safe-best";
const STEP = 360 / NUMBERS;
/** Rest on the right number for this long and the bolt gives way. */
const HOLD_MS = 650;

function best(): number | null {
  try {
    return Number(localStorage.getItem(KEY)) || null;
  } catch {
    return null;
  }
}

/** Turn the dial and watch the trembling line: three numbers open the vault. */
export function SafeCracker({ onClose }: { onClose: () => void }) {
  const t = useT();
  const lang = useLanguage();
  const [combo, setCombo] = useState(newCombination);
  const [open, setOpen] = useState(0);
  const [value, setValue] = useState(0);
  const [started, setStarted] = useState<number | null>(null);
  const [time, setTime] = useState<number | null>(null);
  const [record, setRecord] = useState(best);
  const dial = useRef<HTMLDivElement>(null);
  const line = useRef<SVGPathElement>(null);
  const angle = useRef(0);
  const done = open >= 3;
  const near = done ? 0 : tremble(value, combo[open]!);

  const turn = useCallback(
    (steps: number) => {
      if (done || steps === 0) return;
      setStarted((s) => s ?? performance.now());
      angle.current += steps * STEP;
      if (dial.current) dial.current.style.transform = `rotate(${-angle.current}deg)`;
      setValue(((Math.round(angle.current / STEP) % NUMBERS) + NUMBERS) % NUMBERS);
    },
    [done],
  );

  // Resting on the right number opens a bolt.
  useEffect(() => {
    if (done || started == null || dialDistance(value, combo[open]!) !== 0) return;
    const timer = setTimeout(() => {
      setOpen(open + 1);
      if (open + 1 < 3) return;
      const secs = (performance.now() - started) / 1000;
      setTime(secs);
      if (record == null || secs < record) {
        setRecord(secs);
        try {
          localStorage.setItem(KEY, secs.toFixed(2));
        } catch {
          /* only a high score */
        }
      }
    }, HOLD_MS);
    return () => clearTimeout(timer);
  }, [value, open, combo, done, started, record]);

  // Keys and mouse wheel.
  useEffect(() => {
    const onKey = (e: KeyboardEvent) => {
      if (e.key === "Escape") onClose();
      else if (e.key === "ArrowRight" || e.key === "ArrowUp") turn(1);
      else if (e.key === "ArrowLeft" || e.key === "ArrowDown") turn(-1);
      else return;
      e.preventDefault();
    };
    let rest = 0;
    const onWheel = (e: WheelEvent) => {
      rest += e.deltaY / 40;
      const steps = Math.trunc(rest);
      rest -= steps;
      turn(steps);
    };
    window.addEventListener("keydown", onKey);
    window.addEventListener("wheel", onWheel, { passive: true });
    return () => {
      window.removeEventListener("keydown", onKey);
      window.removeEventListener("wheel", onWheel);
    };
  }, [onClose, turn]);

  // Dragging the dial.
  const drag = (e: React.PointerEvent<HTMLDivElement>) => {
    const el = e.currentTarget;
    const r = el.getBoundingClientRect();
    const at = (x: number, y: number) => (Math.atan2(y - r.top - r.height / 2, x - r.left - r.width / 2) * 180) / Math.PI;
    let last = at(e.clientX, e.clientY);
    let rest = 0;
    el.setPointerCapture(e.pointerId);
    const move = (ev: PointerEvent) => {
      const now = at(ev.clientX, ev.clientY);
      let d = now - last;
      if (d > 180) d -= 360;
      if (d < -180) d += 360;
      last = now;
      rest -= d / STEP;
      const steps = Math.trunc(rest);
      rest -= steps;
      turn(steps);
    };
    const up = () => {
      el.removeEventListener("pointermove", move);
      el.removeEventListener("pointerup", up);
      el.removeEventListener("pointercancel", up);
    };
    el.addEventListener("pointermove", move);
    el.addEventListener("pointerup", up);
    el.addEventListener("pointercancel", up);
  };

  // The line of the stethoscope.
  const strength = useRef(near);
  strength.current = near;
  useEffect(() => {
    let raf = 0;
    let phase = 0;
    let amp = 0;
    const frame = () => {
      raf = requestAnimationFrame(frame);
      amp += (strength.current - amp) * 0.16;
      phase += 0.16 + amp * 0.34;
      let d = "";
      for (let x = 0; x <= 360; x += 4) {
        const env = Math.sin((x / 360) * Math.PI);
        const y = 30 + env * (Math.sin(x * 0.11 + phase) * (1.2 + amp * 15) + Math.sin(x * 0.37 - phase * 1.7) * amp * 8);
        d += `${x ? "L" : "M"}${x} ${y.toFixed(1)}`;
      }
      line.current?.setAttribute("d", d);
    };
    raf = requestAnimationFrame(frame);
    return () => cancelAnimationFrame(raf);
  }, []);

  const again = () => {
    setCombo(newCombination());
    setOpen(0);
    setStarted(null);
    setTime(null);
  };
  const secs = (s: number) => s.toLocaleString(locale(lang), { maximumFractionDigits: 1, minimumFractionDigits: 1 });

  return (
    <div className="on-dark gv-fade-in fixed inset-0 z-[180] flex flex-col items-center justify-center gap-7 bg-[#0b0c10] px-8 text-white" role="dialog" aria-modal="true" aria-label={t("secrets.names.cracker")}>
      <div className="absolute inset-0 bg-[radial-gradient(circle_at_50%_45%,color-mix(in_oklab,var(--gv-accent)_20%,transparent),transparent_60%)]" />
      <IconButton label={t("common.close")} onClick={onClose} className="absolute top-5 right-5 text-white/70 hover:bg-white/10 hover:text-white">
        <X className="size-5" />
      </IconButton>
      <div className="relative text-center">
        <h2 className="text-2xl font-bold tracking-tight">{done ? t("secrets.cracker.won") : t("secrets.names.cracker")}</h2>
        <p className="mt-1.5 text-sm text-white/65">{done ? t("secrets.cracker.time", { s: secs(time ?? 0) }) : t("secrets.cracker.how")}</p>
      </div>

      <div className="relative" style={{ width: "min(52vmin, 420px)", height: "min(52vmin, 420px)" }}>
        <span className="absolute -top-3.5 left-1/2 z-10 -translate-x-1/2 border-x-[9px] border-t-[14px] border-x-transparent border-t-accent" aria-hidden />
        <div
          onPointerDown={drag}
          role="slider"
          aria-label={t("secrets.names.cracker")}
          aria-valuemin={0}
          aria-valuemax={NUMBERS - 1}
          aria-valuenow={value}
          tabIndex={0}
          className="size-full cursor-grab touch-none rounded-full outline-none active:cursor-grabbing"
        >
          <div ref={dial} className="size-full transition-transform duration-75 ease-out">
            <svg viewBox="0 0 400 400" aria-hidden>
              <defs>
                <radialGradient id="safe-metal" cx="0.38" cy="0.3" r="0.85">
                  <stop offset="0" stopColor="#4a4e5b" />
                  <stop offset="0.6" stopColor="#23262e" />
                  <stop offset="1" stopColor="#14161b" />
                </radialGradient>
              </defs>
              <circle cx="200" cy="200" r="197" fill="#0f1014" stroke="#3c404b" strokeWidth="5" />
              {Array.from({ length: NUMBERS }, (_, n) => (
                <g key={n} transform={`rotate(${n * STEP} 200 200)`}>
                  <line x1="200" y1="10" x2="200" y2={n % 5 === 0 ? 32 : 22} stroke={n % 5 === 0 ? "#f3f3f5" : "#7a7f8c"} strokeWidth={n % 5 === 0 ? 3 : 1.5} />
                  {n % 5 === 0 && (
                    <text x="200" y="52" textAnchor="middle" fontSize="16" fontWeight="600" fill="#d5d8e1">
                      {n}
                    </text>
                  )}
                </g>
              ))}
              <circle cx="200" cy="200" r="132" fill="url(#safe-metal)" stroke="#0b0c10" strokeWidth="6" />
              <g stroke="#d3d6df" strokeWidth="16" strokeLinecap="round">
                {[0, 120, 240].map((a) => (
                  <line key={a} x1="200" y1="200" x2="200" y2="104" transform={`rotate(${a} 200 200)`} />
                ))}
              </g>
              <circle cx="200" cy="200" r="32" fill="var(--gv-accent)" stroke="#f3f3f5" strokeWidth="6" />
            </svg>
          </div>
        </div>
      </div>

      <div className="relative flex w-full max-w-md flex-col items-center gap-4">
        <div className="flex gap-3" aria-label={t("secrets.cracker.bolts", { n: open })}>
          {[0, 1, 2].map((i) => (
            <span key={i} className={cn("flex h-9 w-16 items-center justify-center rounded-lg border text-sm font-bold tabular-nums transition-colors duration-300", i < open ? "border-success bg-success/20 text-success" : i === open ? "border-white/40 text-white/80" : "border-white/12 text-white/30")}>
              {i < open ? combo[i] : i === open ? value : "–"}
            </span>
          ))}
        </div>
        {done ? (
          <div className="flex flex-col items-center gap-4">
            {record != null && <p className="text-sm text-white/65">{t("secrets.cracker.best", { s: secs(record) })}</p>}
            <div className="flex gap-2">
              <Button variant="primary" onClick={again}>
                {t("secrets.cracker.again")}
              </Button>
              <Button variant="ghost" className="text-white/75 hover:bg-white/10 hover:text-white" onClick={onClose}>
                {t("common.close")}
              </Button>
            </div>
          </div>
        ) : (
          <svg viewBox="0 0 360 60" className="h-16 w-full" aria-hidden>
            <path ref={line} fill="none" stroke={near > 0.5 ? "var(--gv-success)" : "var(--gv-accent-2)"} strokeWidth="2.5" strokeLinecap="round" />
          </svg>
        )}
      </div>
    </div>
  );
}
