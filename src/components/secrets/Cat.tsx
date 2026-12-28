import { useEffect, useRef, useState } from "react";
import { Heart } from "lucide-react";
import { useT } from "../../i18n";
import { cn } from "../../lib/format";
import { motionReduced } from "../../lib/vault";
import { uiZoom } from "../../lib/zoom";
import { countSecret } from "../../stores/secrets";
import "../../styles/cat.css";

const W = 104;
const H = 78;
const SPEED = 88;
const SIT_MS = 11_000;
const PURR_MS = 2600;

type Pose = "walk" | "jump" | "sit" | "purr";

/** A card on this page the cat can sit on: wide enough and at a height it can jump to. */
function pickSeat(): HTMLElement | null {
  const list = [...document.querySelectorAll<HTMLElement>("main .bg-card, main .gv-card-hover")].filter((el) => {
    const r = el.getBoundingClientRect();
    return r.width >= 130 && r.top > innerHeight * 0.28 && r.top < innerHeight - 110 && r.left > innerWidth * 0.2 && r.right < innerWidth - 20;
  });
  return list[Math.floor(Math.random() * list.length)] ?? null;
}

/** Comes in on the left, sits down on a card for a while and leaves on the right. */
export function Cat({ onClose }: { onClose: () => void }) {
  const t = useT();
  const el = useRef<HTMLButtonElement>(null);
  const [pose, setPose] = useState<Pose>("walk");
  const purring = useRef<number | null>(null);
  const calm = motionReduced();

  useEffect(() => {
    if (calm) {
      setPose("sit");
      const id = setTimeout(onClose, 20_000);
      return () => clearTimeout(id);
    }
    const z = uiZoom();
    const floor = () => innerHeight / z - H - 2;
    let seat: HTMLElement | null = null;
    /** Where the seat is right now – the page may scroll under the cat. */
    const spot = () => {
      const r = seat?.isConnected ? seat.getBoundingClientRect() : null;
      if (!r || r.width === 0) return null;
      return { x: (r.left + r.width * 0.5) / z - W / 2, y: r.top / z - H + 3 };
    };
    let first: ReturnType<typeof spot> = null;
    let goal = innerWidth / z / 2;
    let looked = false;
    let step: "come" | "up" | "stay" | "down" | "go" = "come";
    let x = -W - 10;
    let y = floor();
    let from = { x: 0, y: 0 };
    let since = 0;
    let before = performance.now();
    let raf = 0;
    const next = (s: typeof step, p: Pose, now: number) => {
      step = s;
      since = now;
      from = { x, y };
      setPose(p);
    };
    /** Along an arc; true when it has landed. */
    const jump = (to: { x: number; y: number }, now: number, ms: number) => {
      const k = Math.min(1, (now - since) / ms);
      x = from.x + (to.x - from.x) * k;
      y = from.y + (to.y - from.y) * k - Math.sin(Math.PI * k) * 46;
      return k >= 1;
    };
    const frame = (now: number) => {
      const dt = Math.min(0.05, (now - before) / 1000);
      before = now;
      const purrEnd = purring.current != null && now - purring.current > PURR_MS;
      if (step === "come") {
        x += SPEED * dt;
        y = floor();
        // Looks for a place once it is inside: the page may have changed until then.
        if (!looked && x > 0) {
          looked = true;
          seat = pickSeat();
          first = spot();
          if (first) goal = first.x;
        }
        if (x >= goal - (first ? 90 : 0)) {
          if (first && spot()) next("up", "jump", now);
          else next("stay", "sit", now);
        }
      } else if (step === "up") {
        const to = spot();
        if (!to) next("down", "jump", now);
        else if (jump(to, now, 620)) next("stay", "sit", now);
      } else if (step === "stay") {
        const s = first ? spot() : { x, y: floor() };
        // Scrolled away or another page: down again.
        const gone = !s || s.y < 40 || s.y > floor() + 20;
        if (s && !gone) ({ x, y } = s);
        if (gone || purrEnd || (purring.current == null && now - since > SIT_MS)) {
          if (y < floor() - 4) next("down", "jump", now);
          else next("go", "walk", now);
        }
      } else if (step === "down") {
        if (jump({ x: from.x + 96, y: floor() }, now, 560)) next("go", "walk", now);
      } else {
        x += SPEED * 1.15 * dt;
        y = floor();
        if (x > innerWidth / z + 20) return onClose();
      }
      if (el.current) el.current.style.transform = `translate(${x}px, ${y}px)`;
      raf = requestAnimationFrame(frame);
    };
    raf = requestAnimationFrame(frame);
    return () => cancelAnimationFrame(raf);
  }, [calm, onClose]);

  const stroke = () => {
    if (purring.current != null) return;
    purring.current = performance.now();
    setPose("purr");
    countSecret("cat");
    if (calm) setTimeout(onClose, PURR_MS);
  };

  return (
    <div className="pointer-events-none fixed inset-0 z-[96] overflow-hidden">
      <button
        ref={el}
        type="button"
        tabIndex={-1}
        aria-label={t("secrets.names.cat")}
        onClick={stroke}
        data-pose={pose}
        className={cn("cat pointer-events-auto absolute cursor-pointer", calm ? "right-10 bottom-0" : "top-0 left-0")}
        style={{ width: W, height: H, transform: calm ? undefined : "translate(-300px, 0)" }}
      >
        {pose === "purr" && (
          <span className="cat-purr absolute -top-6 left-1/2 flex items-center gap-1 rounded-full bg-elevated px-2.5 py-1 text-xs font-medium whitespace-nowrap text-fg shadow-lg">
            <Heart className="size-3 fill-current text-danger" />
            {t("secrets.cat.purr")}
          </span>
        )}
        {pose === "sit" || pose === "purr" ? <Sitting asleep={pose === "purr"} /> : <Walking />}
      </button>
    </div>
  );
}

function Walking() {
  return (
    <svg viewBox="0 0 120 90" className="size-full overflow-visible" aria-hidden>
      <path className="cat-tail" d="M33 44C20 42 11 33 12 21c1-7 5-11 10-11" fill="none" strokeWidth="6.5" strokeLinecap="round" />
      <g className="cat-far">
        <path className="cat-leg cat-leg-b" style={{ transformOrigin: "50px 52px" }} d="M46 50h8l-1 34q0 4-4 4h-2q-3 0-3-3z" />
        <path className="cat-leg cat-leg-a" style={{ transformOrigin: "78px 52px" }} d="M74 50h8l-1 34q0 4-4 4h-2q-3 0-3-3z" />
      </g>
      <path className="cat-body" d="M30 44c1-11 13-16 27-15 13 1 24-2 33 2 7 4 9 13 5 20-4 6-13 7-24 7-13 1-24 2-32-1-7-2-10-7-9-13z" />
      <path className="cat-leg cat-leg-a cat-body" style={{ transformOrigin: "41px 52px" }} d="M35 46h12l-3 38q0 4-4 4h-2q-3 0-3-3z" />
      <path className="cat-leg cat-leg-b cat-body" style={{ transformOrigin: "88px 52px" }} d="M83 48h10l-2 36q0 4-4 4h-2q-3 0-3-3z" />
      <g>
        <path className="cat-body" d="M88 25 87 8q0-2 2-1l9 8q5-1 9 0l7-8q2-1 2 1l1 17q2 6-2 11-5 7-13 7-9 0-13-7-3-5-1-10z" />
        <ellipse className="cat-eye" cx="98" cy="27" rx="2.7" ry="3.2" />
        <ellipse className="cat-eye" cx="110" cy="27" rx="2.4" ry="3.2" />
        <path d="M98 24.6v4.8M110 24.6v4.8" stroke="#1a1204" strokeWidth="1.3" strokeLinecap="round" />
        <path d="m103.4 32.6 1.6 1.7 1.6-1.7z" fill="#d98a94" />
      </g>
    </svg>
  );
}

function Sitting({ asleep }: { asleep: boolean }) {
  return (
    <svg viewBox="0 0 120 90" className="size-full overflow-visible" aria-hidden>
      <path className="cat-tail-down" d="M74 84c13 1 20 6 20 15 0 7-4 11-9 11" fill="none" strokeWidth="6.5" strokeLinecap="round" />
      <path className="cat-body" d="M40 88c-4-17 2-33 11-41h18c9 8 15 24 11 41q0 1-2 1H42q-2 0-2-1z" />
      <path d="M54 72v13M66 72v13" stroke="rgb(255 255 255 / 0.13)" strokeWidth="1.5" strokeLinecap="round" />
      <path className="cat-body" d="M43 30 42 9q0-3 3-1l10 8q5-1 10 0l10-8q3-2 3 1l-1 21q2 7-3 13-5 6-14 6t-14-6q-5-6-3-13z" />
      {asleep ? (
        <path d="M48.500 32q4 3.600 8 0M63.500 32q4 3.600 8 0" fill="none" stroke="#f5b942" strokeWidth="1.8" strokeLinecap="round" />
      ) : (
        <g className="cat-look">
          <ellipse className="cat-eye" cx="52.5" cy="31" rx="4" ry="4.2" />
          <ellipse className="cat-eye" cx="67.5" cy="31" rx="4" ry="4.2" />
          <path d="M52.500 27.800v6.400M67.500 27.800v6.400" stroke="#1a1204" strokeWidth="1.8" strokeLinecap="round" />
        </g>
      )}
      <path d="m57.700 37.600 2.300 2.300 2.300-2.300z" fill="#d98a94" />
      <path d="M41 36l-10-2M41 39l-10 2M79 36l10-2M79 39l10 2" stroke="rgb(255 255 255 / 0.4)" strokeWidth="0.9" strokeLinecap="round" />
    </svg>
  );
}
