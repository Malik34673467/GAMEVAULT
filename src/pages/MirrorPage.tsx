// Screen mirror (Phase 12): shows the phone's screen live. The phone starts it only
// after the user agreed to Android's screen-recording prompt; the PC can stop it anytime.

import { useEffect, useRef, useState } from "react";
import { Cast, Maximize2, Minimize2, RefreshCw, Smartphone, Square } from "lucide-react";
import { useLanguage, useT } from "../i18n";
import { api, mirrorAttach, onEvent } from "../lib/api";
import { formatBytes } from "../lib/format";
import { MirrorDecoder, webCodecsAvailable, type MirrorStats } from "../lib/mirrorDecoder";
import { useNav } from "../stores/nav";
import { toast } from "../stores/toast";
import type { MirrorSession } from "../types/api";
import { Button, IconButton } from "../components/ui/Button";

function duration(s: number): string {
  const h = Math.floor(s / 3600);
  const m = Math.floor((s % 3600) / 60);
  const sec = s % 60;
  const mm = String(m).padStart(2, "0");
  const ss = String(sec).padStart(2, "0");
  return h > 0 ? `${h}:${mm}:${ss}` : `${mm}:${ss}`;
}

export function MirrorPage() {
  const t = useT();
  const lang = useLanguage();
  const navigate = useNav((s) => s.navigate);
  const canvas = useRef<HTMLCanvasElement>(null);
  const stage = useRef<HTMLDivElement>(null);
  const [session, setSession] = useState<MirrorSession | null>(null);
  const [stats, setStats] = useState<MirrorStats | null>(null);
  const [seconds, setSeconds] = useState(0);
  const [ended, setEnded] = useState<string | null>(null);
  const [full, setFull] = useState(false);
  const [gen, setGen] = useState(0);
  const supported = webCodecsAvailable();

  // Attach to the stream; re-attach when a new session starts.
  useEffect(() => {
    if (!supported || !canvas.current) return;
    let alive = true;
    const decoder = new MirrorDecoder(canvas.current, setStats, () => void api.mirrorKeyframe().catch(() => undefined));
    void mirrorAttach((buf) => alive && decoder.push(buf))
      .then((s) => {
        if (!alive) return;
        setSession(s);
        setSeconds(s?.seconds ?? 0);
        if (s) setEnded(null);
      })
      .catch(toast.error);
    return () => {
      alive = false;
      decoder.close();
      void api.mirrorDetach().catch(() => undefined);
    };
  }, [supported, gen]);

  useEffect(() => {
    const stop = onEvent<{ state: "live" | "ended"; session?: MirrorSession; reason?: string }>("gv://mirror", (e) => {
      if (e.state === "live") {
        setEnded(null);
        setGen((g) => g + 1);
      } else {
        setSession(null);
        setStats(null);
        setEnded(e.reason ?? "ended");
        if (document.fullscreenElement) void document.exitFullscreen().catch(() => undefined);
      }
    });
    return () => void stop.then((f) => f());
  }, []);

  useEffect(() => {
    if (!session) return;
    const id = setInterval(() => setSeconds((s) => s + 1), 1000);
    return () => clearInterval(id);
  }, [session]);

  useEffect(() => {
    const onFs = () => setFull(document.fullscreenElement === stage.current);
    document.addEventListener("fullscreenchange", onFs);
    return () => document.removeEventListener("fullscreenchange", onFs);
  }, []);

  const toggleFull = () => {
    if (document.fullscreenElement) void document.exitFullscreen();
    else void stage.current?.requestFullscreen().catch(() => undefined);
  };

  const stopMirror = () => api.mirrorStop().catch(toast.error);

  return (
    <div className="mx-auto flex h-full max-w-6xl flex-col gap-5 pb-8">
      <header className="flex flex-wrap items-end justify-between gap-4">
        <div>
          <h1 className="text-[26px] font-bold tracking-tight">{t("mirror.title")}</h1>
          <p className="mt-1 max-w-2xl text-sm text-fg-2">{session ? t("mirror.from", { name: session.deviceName }) : t("mirror.subtitle")}</p>
        </div>
        {session && (
          <div className="flex gap-2">
            <Button icon={<Maximize2 className="size-4" />} onClick={toggleFull}>
              {t("mirror.fullscreen")}
            </Button>
            <Button variant="danger" icon={<Square className="size-4" />} onClick={() => void stopMirror()}>
              {t("mirror.stop")}
            </Button>
          </div>
        )}
      </header>

      {session && (
        <div className="grid grid-cols-2 gap-2 sm:grid-cols-5">
          <Info label={t("mirror.status")} value={t("mirror.live")} accent />
          <Info label={t("mirror.resolution")} value={stats?.width ? `${stats.width}×${stats.height}` : `${session.width}×${session.height}`} />
          <Info label={t("mirror.fps")} value={stats ? `${stats.fps} / ${session.fps}` : `– / ${session.fps}`} />
          <Info label={t("mirror.quality")} value={stats ? `${(stats.kbps / 1000).toFixed(1)} Mbit/s` : `${(session.bitrateKbps / 1000).toFixed(1)} Mbit/s`} />
          <Info label={t("mirror.duration")} value={duration(seconds)} />
        </div>
      )}

      <div ref={stage} className="relative flex min-h-[420px] flex-1 items-center justify-center overflow-hidden rounded-2xl border border-line bg-black">
        <canvas ref={canvas} className={session ? "max-h-full max-w-full object-contain" : "hidden"} style={{ width: "auto", height: "100%" }} />
        {full && session && (
          <div className="absolute top-3 right-3 flex gap-2 opacity-0 transition-opacity hover:opacity-100">
            <IconButton label={t("mirror.exitFullscreen")} className="bg-black/60 text-white" onClick={toggleFull}>
              <Minimize2 className="size-4" />
            </IconButton>
            <IconButton label={t("mirror.stop")} className="bg-black/60 text-white" onClick={() => void stopMirror()}>
              <Square className="size-4" />
            </IconButton>
          </div>
        )}
        {!session && (
          <div className="max-w-md px-6 text-center">
            {supported ? (
              <>
                <Cast className="mx-auto mb-3 size-10 text-accent" />
                <p className="font-medium text-fg">{ended ? t(ended === "phone" ? "mirror.endedPhone" : "mirror.ended") : t("mirror.waitTitle")}</p>
                <p className="mt-2 text-sm text-fg-2">{t("mirror.waitText")}</p>
                <Button className="mt-5" variant="ghost" icon={<Smartphone className="size-4" />} onClick={() => navigate("remote")}>
                  {t("mirror.toRemote")}
                </Button>
              </>
            ) : (
              <p className="text-sm text-warning">{t("mirror.unsupported")}</p>
            )}
          </div>
        )}
        {session && stats == null && (
          <div className="absolute inset-0 flex items-center justify-center text-sm text-white/70">
            <RefreshCw className="mr-2 size-4 animate-spin" />
            {t("mirror.connecting")}
          </div>
        )}
      </div>
      {session && (
        <p className="text-xs text-muted">
          {t("mirror.privacy")} · {formatBytes(session.bytes, lang)}
          {stats?.dropped ? ` · ${t("mirror.dropped", { n: stats.dropped })}` : ""}
        </p>
      )}
    </div>
  );
}

function Info({ label, value, accent }: { label: string; value: string; accent?: boolean }) {
  return (
    <div className="rounded-xl border border-line bg-card px-3 py-2">
      <p className="text-[11px] text-muted">{label}</p>
      <p className={accent ? "flex items-center gap-1.5 text-sm font-semibold text-danger" : "text-sm font-semibold tabular-nums"}>
        {accent && <span className="size-2 animate-pulse rounded-full bg-danger" />}
        {value}
      </p>
    </div>
  );
}
