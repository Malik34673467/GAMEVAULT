import { lazy, Suspense, useEffect, useMemo } from "react";
import { Gamepad2, Heart, Puzzle, Swords, Trophy } from "lucide-react";
import { useT } from "../../i18n";
import { hasBackend } from "../../lib/api";
import { confetti, partyColors } from "../../lib/confetti";
import { motionReduced } from "../../lib/vault";
import { closeSecret, CODE_LENGTH, codeStep, isFriday13, openSecret, ShakeMeter, useSecrets } from "../../stores/secrets";
import { useSettings } from "../../stores/settings";
import { toast } from "../../stores/toast";
import { useTracking } from "../../stores/tracking";
import { useMayMove } from "../../stores/windowState";

const SafeCracker = lazy(() => import("./SafeCracker").then((m) => ({ default: m.SafeCracker })));
const Globe = lazy(() => import("./Globe").then((m) => ({ default: m.Globe })));
const Gravity = lazy(() => import("./Gravity").then((m) => ({ default: m.Gravity })));
const Cat = lazy(() => import("./Cat").then((m) => ({ default: m.Cat })));
const Timewarp = lazy(() => import("./Timewarp").then((m) => ({ default: m.Timewarp })));
const FilmCredits = lazy(() => import("./FilmCredits").then((m) => ({ default: m.FilmCredits })));

export function SecretsHost() {
  const active = useSecrets((s) => s.active);

  useEffect(() => {
    let at = 0;
    const onKey = (e: KeyboardEvent) => {
      if ((e.target as HTMLElement | null)?.closest?.("input, textarea, select")) return;
      at = codeStep(at, e.key);
      if (at < CODE_LENGTH) return;
      at = 0;
      openSecret("cracker");
    };
    window.addEventListener("keydown", onKey);
    return () => window.removeEventListener("keydown", onKey);
  }, []);
  useOwl();
  useShake();
  useCatDay();
  // A game starts: tidy up at once.
  const playing = useTracking((s) => Object.keys(s.running).length > 0);
  useEffect(() => {
    if (playing) closeSecret();
  }, [playing]);

  return (
    <Suspense fallback={null}>
      {active === "cracker" && <SafeCracker onClose={closeSecret} />}
      {active === "credits" && <FilmCredits onClose={closeSecret} />}
      {active === "rain" && <Rain />}
      {active === "disco" && <Disco />}
      {active === "globe" && <Globe onClose={closeSecret} />}
      {active === "gravity" && <Gravity onClose={closeSecret} />}
      {active === "cat" && <Cat onClose={closeSecret} />}
      {active === "crt" && <Timewarp onClose={closeSecret} />}
    </Suspense>
  );
}

/** The window is shaken with the mouse. */
function useShake() {
  useEffect(() => {
    if (!hasBackend) return;
    const meter = new ShakeMeter();
    let gone = false;
    let stop: (() => void) | undefined;
    void import("@tauri-apps/api/window")
      .then((m) =>
        m.getCurrentWindow().onMoved((e) => {
          if (meter.push(e.payload.x, performance.now()) && useSecrets.getState().active == null) openSecret("globe");
        }),
      )
      .then((u) => (gone ? u() : (stop = u)))
      .catch(() => undefined);
    return () => {
      gone = true;
      stop?.();
    };
  }, []);
}

const CAT_KEY = "gv.cat";

/** One day only, once a day, while somebody is looking. */
function useCatDay() {
  const seen = useMayMove();
  useEffect(() => {
    const today = new Date();
    if (!seen || !(isFriday13(today) || new URLSearchParams(location.search).has("cat"))) return;
    const day = today.toDateString();
    try {
      if (localStorage.getItem(CAT_KEY) === day) return;
    } catch {
      /* then it comes again */
    }
    const timer = setTimeout(() => {
      if (useSecrets.getState().active != null) return;
      try {
        localStorage.setItem(CAT_KEY, day);
      } catch {
        /* not available */
      }
      // Counts when somebody strokes it.
      useSecrets.setState({ active: "cat" });
    }, 25_000);
    return () => clearTimeout(timer);
  }, [seen]);
}

/** Between three and four in the morning. */
function useOwl() {
  const t = useT();
  const playing = useTracking((s) => Object.keys(s.running).length > 0);
  useEffect(() => {
    if (playing || new Date().getHours() !== 3) return;
    const timer = setTimeout(() => {
      const known = useSettings.getState().values.secretsFound.includes("owl");
      openSecret("owl");
      closeSecret();
      if (!known) toast.info(t("secrets.owlText"));
    }, 12_000);
    return () => clearTimeout(timer);
  }, [playing, t]);
}

const DROPS = [Gamepad2, Trophy, Swords, Puzzle, Heart];
const RAIN_MS = 9000;

function Rain() {
  const drops = useMemo(
    () =>
      Array.from({ length: motionReduced() ? 0 : 46 }, (_, i) => ({
        Icon: DROPS[i % DROPS.length]!,
        left: Math.random() * 100,
        size: 20 + Math.random() * 34,
        delay: Math.random() * 5200,
        time: 2400 + Math.random() * 1900,
        turn: (Math.random() - 0.5) * 720,
        color: ["text-accent", "text-warning", "text-danger", "text-success", "text-info"][i % 5]!,
      })),
    [],
  );
  useEffect(() => {
    const timer = setTimeout(closeSecret, RAIN_MS + 600);
    return () => clearTimeout(timer);
  }, []);
  return (
    <div aria-hidden className="pointer-events-none fixed inset-0 z-[96] overflow-hidden">
      {drops.map((d, i) => (
        <d.Icon
          key={i}
          className={`secret-drop absolute ${d.color}`}
          style={{ left: `${d.left}%`, width: d.size, height: d.size, animationDelay: `${d.delay}ms`, animationDuration: `${d.time}ms`, ["--turn" as string]: `${d.turn}deg` }}
        />
      ))}
    </div>
  );
}

const DISCO_MS = 9000;

/** All colours once around, slowly – nothing flashes. */
function Disco() {
  useEffect(() => {
    const root = document.getElementById("root");
    if (!root || motionReduced()) return closeSecret();
    root.classList.add("secret-disco");
    const canvas = document.createElement("canvas");
    canvas.style.cssText = "position:fixed;inset:0;width:100%;height:100%;pointer-events:none;z-index:96";
    document.body.append(canvas);
    const accent = getComputedStyle(document.documentElement).getPropertyValue("--gv-accent").trim() || "#8b6cff";
    const stop = confetti(canvas, partyColors(accent));
    const timer = setTimeout(closeSecret, DISCO_MS);
    return () => {
      clearTimeout(timer);
      stop();
      canvas.remove();
      root.classList.remove("secret-disco");
    };
  }, []);
  return null;
}
