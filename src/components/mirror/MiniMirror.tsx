// The whole content of the small window: the phone's screen, nothing else. The window can be
// moved by dragging the picture; the buttons appear when the mouse is over it.

import { useEffect, useRef, useState } from "react";
import { Maximize2, X } from "lucide-react";
import { useT } from "../../i18n";
import { api, hasBackend, mirrorAttach, onEvent } from "../../lib/api";
import { MirrorDecoder } from "../../lib/mirrorDecoder";
import { useSettings } from "../../stores/settings";
import type { MirrorSession } from "../../types/api";

export function MiniMirror() {
  const t = useT();
  const canvas = useRef<HTMLCanvasElement>(null);
  const [session, setSession] = useState<MirrorSession | null>(null);
  const [live, setLive] = useState(false);
  const [gen, setGen] = useState(0);

  useEffect(() => {
    // Only for the language.
    void useSettings.getState().load().catch(() => undefined);
    const stop = onEvent<{ state: string }>("gv://mirror", (e) => {
      if (e.state === "live") setGen((g) => g + 1);
    });
    return () => void stop.then((f) => f());
  }, []);

  useEffect(() => {
    if (!canvas.current) return;
    let alive = true;
    const decoder = new MirrorDecoder(canvas.current, () => undefined, () => void api.mirrorKeyframe().catch(() => undefined));
    decoder.onPaint = () => setLive(true);
    void mirrorAttach((buf) => alive && decoder.push(buf))
      .then((s) => alive && setSession(s))
      .catch(() => undefined);
    return () => {
      alive = false;
      decoder.close();
      void api.mirrorDetach().catch(() => undefined);
    };
  }, [gen]);

  const move = (e: React.MouseEvent) => {
    if (e.button !== 0 || !hasBackend) return;
    void import("@tauri-apps/api/window").then(({ getCurrentWindow }) => getCurrentWindow().startDragging().catch(() => undefined));
  };
  const close = (back: boolean) => void api.mirrorMini(false, back).catch(() => undefined);

  return (
    <div className="group relative flex h-screen w-screen cursor-move items-center justify-center overflow-hidden bg-black select-none" onMouseDown={move}>
      <canvas ref={canvas} className="size-full object-contain" />
      {!live && <p className="absolute px-4 text-center text-xs text-white/70">{t("mirror.connecting")}</p>}
      <div className="absolute inset-x-0 top-0 flex items-center gap-1 bg-gradient-to-b from-black/80 to-transparent p-1.5 opacity-0 transition-opacity duration-150 group-focus-within:opacity-100 group-hover:opacity-100">
        <span className="min-w-0 flex-1 truncate pl-1.5 text-xs font-medium text-white">{session?.deviceName}</span>
        {[
          { label: t("mirror.mini.back"), icon: <Maximize2 className="size-4" />, back: true },
          { label: t("mirror.mini.close"), icon: <X className="size-4" />, back: false },
        ].map((b) => (
          <button
            key={b.label}
            type="button"
            title={b.label}
            aria-label={b.label}
            onMouseDown={(e) => e.stopPropagation()}
            onClick={() => close(b.back)}
            className="flex size-7 cursor-pointer items-center justify-center rounded-md text-white/85 transition-colors hover:bg-white/20 hover:text-white"
          >
            {b.icon}
          </button>
        ))}
      </div>
    </div>
  );
}
