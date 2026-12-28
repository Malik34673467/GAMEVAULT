import { useEffect, useRef, useState, type ReactNode } from "react";
import { hasBackend, onEvent } from "../../lib/api";
import { VaultDoor } from "./VaultDoor";

type Phase = "wait" | "turn" | "unlock" | "open" | "zoom";

/** How long each step takes before the next one starts. */
const STEPS: Array<[Phase, number]> = [
  ["turn", 900],
  ["unlock", 260],
  ["open", 760],
  ["zoom", 900],
];

/** False while GAMEVAULT started minimised – the door then waits for the window. */
function useWindowShown(): boolean {
  const [shown, setShown] = useState(!hasBackend);
  useEffect(() => {
    if (!hasBackend) return;
    let alive = true;
    const off = onEvent("gv://window-shown", () => setShown(true));
    void import("@tauri-apps/api/window")
      .then((m) => m.getCurrentWindow().isVisible())
      .catch(() => true)
      .then((v) => alive && v && setShown(true));
    return () => {
      alive = false;
      void off.then((f) => f());
    };
  }, []);
  return shown;
}

/**
 * Start animation: the wheel turns, the bolts go in, the door swings open and the camera
 * flies through into the app. Any key or click skips it. While the app is still loading the
 * wheel just keeps moving.
 */
export function Intro({ ready, caption, hold = 0, onDone }: { ready: boolean; caption?: ReactNode; hold?: number; onDone: () => void }) {
  const shown = useWindowShown();
  const [phase, setPhase] = useState<Phase>("wait");
  const [leaving, setLeaving] = useState(false);
  const done = useRef(onDone);
  done.current = onDone;
  const go = shown && ready;

  useEffect(() => {
    if (!go) return;
    const timers: ReturnType<typeof setTimeout>[] = [];
    let at = 60;
    for (const [p, ms] of STEPS) {
      timers.push(setTimeout(() => setPhase(p), at));
      at += ms + (p === "unlock" ? hold : 0);
    }
    timers.push(setTimeout(() => done.current(), at));
    return () => timers.forEach(clearTimeout);
  }, [go, hold]);

  useEffect(() => {
    if (!go || leaving) return;
    const skip = () => {
      setLeaving(true);
      setTimeout(() => done.current(), 190);
    };
    window.addEventListener("keydown", skip);
    window.addEventListener("pointerdown", skip);
    return () => {
      window.removeEventListener("keydown", skip);
      window.removeEventListener("pointerdown", skip);
    };
  }, [go, leaving]);

  return (
    <div className="vault" data-kind="intro" data-phase={phase} data-leaving={leaving} aria-hidden>
      <div className="vault-zoom">
        <div className="vault-wall" />
        <div className="vault-hole">
          <div className="vault-light" />
          <div className="vault-frame" />
          <div className="vault-door">
            <VaultDoor />
          </div>
        </div>
      </div>
      {caption && <div className="vault-caption">{caption}</div>}
    </div>
  );
}
