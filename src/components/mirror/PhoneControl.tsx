// Control the sharing phone with mouse and keyboard. The phone's owner must allow it on
// the phone (every time); the phone shows a frame and a stop button meanwhile.

import { useCallback, useEffect, useRef, useState, type RefObject } from "react";
import { ArrowLeft, Bell, Circle, LayoutGrid, MousePointer2, MousePointerClick } from "lucide-react";
import { useT } from "../../i18n";
import { api, onEvent } from "../../lib/api";
import { toast } from "../../stores/toast";
import { Button, IconButton } from "../ui/Button";

export type ControlState = "off" | "asking" | "allowed" | "denied" | "stopped" | "needs_service" | "no_mirror";

type Input = Record<string, unknown> & { type: string };

const send = (e: Input) => void api.remoteControlInput(e).catch(() => undefined);

/** Pointer → normalised 0..1 position on the shared picture. */
function norm(el: HTMLElement, ev: { clientX: number; clientY: number }) {
  const r = el.getBoundingClientRect();
  return {
    x: Math.min(1, Math.max(0, (ev.clientX - r.left) / r.width)),
    y: Math.min(1, Math.max(0, (ev.clientY - r.top) / r.height)),
  };
}

/** Classifies a finished pointer movement as tap, long press or swipe. */
export function classify(points: [number, number, number][], pxPerUnit: { w: number; h: number }): Input | null {
  if (points.length === 0) return null;
  const [x0, y0, t0] = points[0]!;
  const [x1, y1, t1] = points[points.length - 1]!;
  const maxDist = Math.max(...points.map(([x, y]) => Math.hypot((x - x0) * pxPerUnit.w, (y - y0) * pxPerUnit.h)));
  const ms = t1 - t0;
  if (maxDist < 6) return ms >= 500 ? { type: "long", x: x0, y: y0, ms } : { type: "tap", x: x0, y: y0 };
  void x1;
  void y1;
  return { type: "swipe", points: points.map(([x, y, t]) => [x, y, t - t0]) };
}

export function usePhoneControl(target: RefObject<HTMLCanvasElement | null>, live: boolean) {
  const t = useT();
  const [state, setState] = useState<ControlState>("off");
  const on = state === "allowed";

  useEffect(() => {
    const stop = onEvent<{ state: ControlState }>("gv://remote-control", (e) => {
      setState(e.state);
      if (e.state === "needs_service") toast.info(t("mirror.control.needsService"));
      if (e.state === "denied") toast.info(t("mirror.control.denied"));
      if (e.state === "no_mirror") toast.info(t("mirror.control.noMirror"));
      if (e.state === "allowed") toast.success(t("mirror.control.allowed"));
    });
    return () => void stop.then((f) => f());
  }, [t]);

  // Sharing ended → control is over as well; leaving the page ends it too.
  useEffect(() => {
    if (!live) setState("off");
  }, [live]);
  useEffect(() => () => void api.remoteControl("stop").catch(() => undefined), []);

  const request = () => {
    setState("asking");
    api
      .remoteControl("request")
      .then((s) => s === "allowed" && setState("allowed"))
      .catch((e) => {
        setState("off");
        toast.error(e);
      });
  };
  const stop = () => {
    setState("off");
    void api.remoteControl("stop").catch(() => undefined);
  };

  // ----- mouse -----
  const pts = useRef<[number, number, number][] | null>(null);
  const textBuf = useRef("");
  const textTimer = useRef<number | null>(null);
  const lastWheel = useRef(0);

  useEffect(() => {
    const el = target.current;
    if (!el || !on) return;
    el.style.cursor = "crosshair";
    el.tabIndex = 0;
    el.focus();
    const size = () => {
      const r = el.getBoundingClientRect();
      return { w: r.width, h: r.height };
    };
    const down = (ev: PointerEvent) => {
      if (ev.button !== 0) return;
      ev.preventDefault();
      el.focus();
      el.setPointerCapture(ev.pointerId);
      const p = norm(el, ev);
      pts.current = [[p.x, p.y, performance.now()]];
    };
    const move = (ev: PointerEvent) => {
      if (!pts.current) return;
      const p = norm(el, ev);
      pts.current.push([p.x, p.y, performance.now()]);
    };
    const up = (ev: PointerEvent) => {
      if (!pts.current || ev.button !== 0) return;
      const p = norm(el, ev);
      pts.current.push([p.x, p.y, performance.now()]);
      const g = classify(pts.current, size());
      pts.current = null;
      if (g) send(g);
    };
    const context = (ev: MouseEvent) => {
      ev.preventDefault();
      send({ type: "key", key: "back" });
    };
    const aux = (ev: MouseEvent) => {
      if (ev.button === 1) {
        ev.preventDefault();
        send({ type: "key", key: "home" });
      }
    };
    const wheel = (ev: WheelEvent) => {
      ev.preventDefault();
      const now = performance.now();
      if (now - lastWheel.current < 160) return;
      lastWheel.current = now;
      const p = norm(el, ev);
      if (ev.ctrlKey) send({ type: "pinch", ...p, scale: ev.deltaY < 0 ? 1.6 : 0.6 });
      else send({ type: "scroll", ...p, dy: Math.max(-3, Math.min(3, ev.deltaY / 100)) || Math.sign(ev.deltaY) });
    };
    // ----- keyboard -----
    const flush = () => {
      if (textBuf.current) send({ type: "text", text: textBuf.current });
      textBuf.current = "";
      textTimer.current = null;
    };
    const key = (ev: KeyboardEvent) => {
      if (ev.key === "Escape") {
        ev.preventDefault();
        send({ type: "key", key: "back" });
      } else if (ev.key === "Enter") {
        ev.preventDefault();
        flush();
        send({ type: "key", key: "enter" });
      } else if (ev.key === "Backspace") {
        ev.preventDefault();
        flush();
        send({ type: "key", key: "backspace" });
      } else if ((ev.ctrlKey || ev.metaKey) && ev.key.toLowerCase() === "v") {
        ev.preventDefault();
        void navigator.clipboard
          .readText()
          .then((txt) => txt && send({ type: "text", text: txt.slice(0, 500) }))
          .catch(() => undefined);
      } else if (ev.key.length === 1 && !ev.ctrlKey && !ev.metaKey && !ev.altKey) {
        ev.preventDefault();
        textBuf.current += ev.key;
        if (textTimer.current == null) textTimer.current = window.setTimeout(flush, 120);
      }
    };
    el.addEventListener("pointerdown", down);
    el.addEventListener("pointermove", move);
    el.addEventListener("pointerup", up);
    el.addEventListener("contextmenu", context);
    el.addEventListener("auxclick", aux);
    el.addEventListener("wheel", wheel, { passive: false });
    el.addEventListener("keydown", key);
    return () => {
      el.style.cursor = "";
      el.removeEventListener("pointerdown", down);
      el.removeEventListener("pointermove", move);
      el.removeEventListener("pointerup", up);
      el.removeEventListener("contextmenu", context);
      el.removeEventListener("auxclick", aux);
      el.removeEventListener("wheel", wheel);
      el.removeEventListener("keydown", key);
      if (textTimer.current != null) window.clearTimeout(textTimer.current);
    };
  }, [on, target]);

  const key = useCallback((k: string) => send({ type: "key", key: k }), []);
  return { state, on, request, stop, key };
}

/** Buttons above the picture: ask for control / stop, Android keys. */
export function ControlBar({ c }: { c: ReturnType<typeof usePhoneControl> }) {
  const t = useT();
  if (!c.on)
    return (
      <Button icon={<MousePointer2 className="size-4" />} loading={c.state === "asking"} onClick={c.request}>
        {c.state === "asking" ? t("mirror.control.asking") : t("mirror.control.start")}
      </Button>
    );
  return (
    <div className="flex items-center gap-1 rounded-lg border border-accent/40 bg-accent/8 px-1.5 py-1">
      <MousePointerClick className="mx-1 size-4 text-accent" />
      <IconButton size="sm" label={t("mirror.control.back")} onClick={() => c.key("back")}>
        <ArrowLeft className="size-4" />
      </IconButton>
      <IconButton size="sm" label={t("mirror.control.home")} onClick={() => c.key("home")}>
        <Circle className="size-4" />
      </IconButton>
      <IconButton size="sm" label={t("mirror.control.recents")} onClick={() => c.key("recents")}>
        <LayoutGrid className="size-4" />
      </IconButton>
      <IconButton size="sm" label={t("mirror.control.notifications")} onClick={() => c.key("notifications")}>
        <Bell className="size-4" />
      </IconButton>
      <Button size="sm" variant="ghost" onClick={c.stop}>
        {t("mirror.control.stop")}
      </Button>
    </div>
  );
}
