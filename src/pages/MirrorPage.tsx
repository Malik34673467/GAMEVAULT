// Screen mirror (Phase 12): shows the phone's screen live. The phone starts it only
// after the user agreed to Android's screen-recording prompt; the PC can stop it anytime.

import { useCallback, useEffect, useRef, useState } from "react";
import { Camera, Cast, CircleDot, FolderOpen, Maximize2, Minimize2, PictureInPicture2, RefreshCw, Smartphone, Square, Volume2, VolumeX } from "lucide-react";
import { currentLanguage, translate, useLanguage, useT } from "../i18n";
import { api, mirrorAttach, onEvent, sendBytes } from "../lib/api";
import { cn, formatBytes } from "../lib/format";
import { audioDecodingAvailable, MirrorAudio, MirrorDecoder, webCodecsAvailable, type MirrorStats } from "../lib/mirrorDecoder";
import { MirrorRecorder, recordFormat } from "../lib/mirrorRecorder";
import { useNav } from "../stores/nav";
import { toast } from "../stores/toast";
import type { MirrorSession } from "../types/api";
import { Button, IconButton } from "../components/ui/Button";
import { ControlBar, usePhoneControl } from "../components/mirror/PhoneControl";

const VOLUME_KEY = "gv.mirror.volume";
const MUTE_KEY = "gv.mirror.muted";

function loadNumber(key: string, d: number): number {
  try {
    const v = localStorage.getItem(key);
    return v == null ? d : Number(v);
  } catch {
    return d;
  }
}

function save(key: string, v: string) {
  try {
    localStorage.setItem(key, v);
  } catch {
    /* not available */
  }
}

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
  const [volume, setVolume] = useState(() => loadNumber(VOLUME_KEY, 0.8));
  const [muted, setMuted] = useState(() => loadNumber(MUTE_KEY, 0) === 1);
  const [audioState, setAudioState] = useState<"none" | "on" | "unsupported" | "broken">("none");
  const decoderRef = useRef<MirrorDecoder | null>(null);
  const [mini, setMini] = useState(false);
  const recorder = useRef<MirrorRecorder | null>(null);
  /** Seconds of the running recording; null = not recording. */
  const [recorded, setRecorded] = useState<number | null>(null);
  const [saving, setSaving] = useState(false);
  const supported = webCodecsAvailable();
  const control = usePhoneControl(canvas, session != null);

  useEffect(() => {
    api.mirrorMiniOpen().then((open) => {
      setMini(open);
      // The other window has the picture – this page only needs to know about the session.
      if (open) void api.mirrorStatus().then(setSession);
    }).catch(() => undefined);
    const stop = onEvent<boolean>("gv://mirror-mini", setMini);
    return () => void stop.then((f) => f());
  }, []);

  /** Ends a recording and says where it is. */
  const stopRecording = useCallback(async () => {
    const r = recorder.current;
    if (!r) return;
    recorder.current = null;
    if (decoderRef.current) decoderRef.current.onPaint = null;
    setRecorded(null);
    try {
      const name = await r.stop();
      if (name) toast.success(translate(currentLanguage(), "mirror.capture.saved", { name }));
    } catch (e) {
      toast.error(e);
    }
  }, []);

  // Attach to the stream; re-attach when a new session starts.
  useEffect(() => {
    if (!supported || !canvas.current || mini) return;
    let alive = true;
    const decoder = new MirrorDecoder(canvas.current, setStats, () => void api.mirrorKeyframe().catch(() => undefined));
    decoderRef.current = decoder;
    void mirrorAttach((buf) => alive && decoder.push(buf))
      .then((s) => {
        if (!alive) return;
        setSession(s);
        setSeconds(s?.seconds ?? 0);
        if (s) setEnded(null);
        if (s?.audioCodec) {
          if (audioDecodingAvailable()) {
            const vol = loadNumber(MUTE_KEY, 0) === 1 ? 0 : loadNumber(VOLUME_KEY, 0.8);
            decoder.audio = new MirrorAudio(s.audioCodec, s.sampleRate || 48000, s.channels || 2, vol);
            setAudioState("on");
          } else {
            setAudioState("unsupported");
          }
        } else {
          setAudioState("none");
        }
      })
      .catch(toast.error);
    return () => {
      alive = false;
      // Leaving the page or handing over to the small window: keep what was recorded.
      void stopRecording();
      decoder.close();
      decoderRef.current = null;
      void api.mirrorDetach().catch(() => undefined);
    };
  }, [supported, gen, mini, stopRecording]);

  useEffect(() => {
    const stop = onEvent<{ state: "live" | "ended"; session?: MirrorSession; reason?: string }>("gv://mirror", (e) => {
      if (e.state === "live") {
        setEnded(null);
        setGen((g) => g + 1);
      } else {
        void stopRecording();
        setSession(null);
        setStats(null);
        setEnded(e.reason ?? "ended");
        if (document.fullscreenElement) void document.exitFullscreen().catch(() => undefined);
      }
    });
    return () => void stop.then((f) => f());
  }, [stopRecording]);

  useEffect(() => {
    if (!session) return;
    const id = setInterval(() => {
      setSeconds((s) => s + 1);
      if (decoderRef.current?.audio?.broken) setAudioState("broken");
      if (recorder.current) setRecorded(Math.round((Date.now() - recorder.current.startedAt) / 1000));
    }, 1000);
    return () => clearInterval(id);
  }, [session]);

  useEffect(() => {
    const a = decoderRef.current?.audio;
    a?.setVolume(muted ? 0 : volume);
    save(VOLUME_KEY, String(volume));
    save(MUTE_KEY, muted ? "1" : "0");
  }, [volume, muted]);

  // Browsers allow sound only after a click; any click on the page starts it.
  const wakeAudio = () => decoderRef.current?.audio?.resume();

  useEffect(() => {
    const onFs = () => setFull(document.fullscreenElement === stage.current);
    document.addEventListener("fullscreenchange", onFs);
    return () => document.removeEventListener("fullscreenchange", onFs);
  }, []);

  const toggleFull = () => {
    if (document.fullscreenElement) void document.exitFullscreen();
    else void stage.current?.requestFullscreen().catch(() => undefined);
  };

  const shot = async () => {
    const c = canvas.current;
    if (!c || !stats) return;
    setSaving(true);
    try {
      const png = await new Promise<Blob | null>((done) => c.toBlob(done, "image/png"));
      if (!png) throw new Error("no picture");
      const name = await sendBytes<string>("mirror_shot", new Uint8Array(await png.arrayBuffer()));
      toast.success(t("mirror.capture.saved", { name }));
    } catch (e) {
      toast.error(e);
    } finally {
      setSaving(false);
    }
  };

  const toggleRecording = async () => {
    if (recorder.current) return stopRecording();
    const c = canvas.current;
    const d = decoderRef.current;
    if (!c || !d || !stats) return;
    setSaving(true);
    try {
      const r = await MirrorRecorder.start(
        c,
        audioState === "on" ? d.audio : null,
        { start: api.mirrorRecordStart, chunk: (b) => sendBytes("mirror_record_chunk", b), stop: api.mirrorRecordStop },
        (e) => {
          toast.error(e);
          void stopRecording();
        },
      );
      recorder.current = r;
      d.onPaint = () => r.paint();
      setRecorded(0);
    } catch (e) {
      toast.error(e);
    } finally {
      setSaving(false);
    }
  };

  const openMini = async () => {
    // First finish the recording: the small window takes over the picture.
    await stopRecording();
    if (document.fullscreenElement) await document.exitFullscreen().catch(() => undefined);
    await api.mirrorMini(true).then(setMini).catch(toast.error);
  };

  const stopMirror = () => api.mirrorStop().catch(toast.error);

  return (
    <div className="mx-auto flex h-full max-w-6xl flex-col gap-5 pb-8" onPointerDown={wakeAudio}>
      <header className="flex flex-wrap items-end justify-between gap-4">
        <div>
          <h1 className="text-[26px] font-bold tracking-tight">{t("mirror.title")}</h1>
          <p className="mt-1 max-w-2xl text-sm text-fg-2">{session ? t("mirror.from", { name: session.deviceName }) : t("mirror.subtitle")}</p>
        </div>
        {session && (
          <div className="flex flex-wrap items-center gap-2">
            {audioState === "on" && (
              <div className="flex items-center gap-2 rounded-lg border border-line bg-card px-2 py-1">
                <IconButton size="sm" label={muted ? t("mirror.unmute") : t("mirror.mute")} onClick={() => setMuted((m) => !m)}>
                  {muted || volume === 0 ? <VolumeX className="size-4" /> : <Volume2 className="size-4" />}
                </IconButton>
                <input
                  type="range"
                  min={0}
                  max={1}
                  step={0.05}
                  value={muted ? 0 : volume}
                  aria-label={t("mirror.volume")}
                  onChange={(e) => {
                    setVolume(Number(e.target.value));
                    setMuted(false);
                  }}
                  className="w-28 accent-[var(--gv-accent)]"
                />
              </div>
            )}
            {!mini && (
              <>
                <IconButton label={t("mirror.capture.shot")} disabled={!stats || saving} onClick={() => void shot()} className="border border-line bg-card">
                  <Camera className="size-4" />
                </IconButton>
                {recordFormat() && (
                  <Button
                    variant={recorded != null ? "danger" : "secondary"}
                    icon={<CircleDot className={cn("size-4", recorded != null && "animate-pulse")} />}
                    disabled={!stats || saving}
                    onClick={() => void toggleRecording()}
                  >
                    {recorded != null ? <span className="tabular-nums">{t("mirror.capture.stop", { time: duration(recorded) })}</span> : t("mirror.capture.record")}
                  </Button>
                )}
                <IconButton label={t("mirror.capture.folder")} onClick={() => api.remoteOpenFolder("captures").catch(toast.error)} className="border border-line bg-card">
                  <FolderOpen className="size-4" />
                </IconButton>
                <Button icon={<PictureInPicture2 className="size-4" />} title={t("mirror.mini.hint")} onClick={() => void openMini()}>
                  {t("mirror.mini.open")}
                </Button>
                <ControlBar c={control} />
              </>
            )}
            {!mini && (
              <Button icon={<Maximize2 className="size-4" />} onClick={toggleFull}>
                {t("mirror.fullscreen")}
              </Button>
            )}
            <Button variant="danger" icon={<Square className="size-4" />} onClick={() => void stopMirror()}>
              {t("mirror.stop")}
            </Button>
          </div>
        )}
      </header>

      {session && !mini && (
        <div className="grid grid-cols-2 gap-2 sm:grid-cols-5">
          <Info label={t("mirror.status")} value={t("mirror.live")} accent />
          <Info label={t("mirror.resolution")} value={stats?.width ? `${stats.width}×${stats.height}` : `${session.width}×${session.height}`} />
          <Info label={t("mirror.fps")} value={stats ? `${stats.fps} / ${session.fps}` : `– / ${session.fps}`} />
          <Info label={t("mirror.quality")} value={stats ? `${(stats.kbps / 1000).toFixed(1)} Mbit/s` : `${(session.bitrateKbps / 1000).toFixed(1)} Mbit/s`} />
          <Info label={t("mirror.duration")} value={duration(seconds)} />
        </div>
      )}

      <div ref={stage} className="relative flex min-h-[420px] flex-1 items-center justify-center overflow-hidden rounded-2xl border border-line bg-black">
        <canvas ref={canvas} className={session && !mini ? "max-h-full max-w-full object-contain" : "hidden"} style={{ width: "auto", height: "100%" }} />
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
        {session && mini && (
          <div className="max-w-md px-6 text-center">
            <PictureInPicture2 className="mx-auto mb-3 size-10 text-accent" />
            <p className="font-medium text-white">{t("mirror.mini.title")}</p>
            <p className="mt-2 text-sm text-white/70">{t("mirror.mini.text")}</p>
            <Button className="mt-5" variant="primary" icon={<Maximize2 className="size-4" />} onClick={() => api.mirrorMini(false).catch(toast.error)}>
              {t("mirror.mini.back")}
            </Button>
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
        {session && !mini && stats == null && (
          <div className="absolute inset-0 flex items-center justify-center text-sm text-white/70">
            <RefreshCw className="mr-2 size-4 animate-spin" />
            {t("mirror.connecting")}
          </div>
        )}
      </div>
      {session && control.on && <p className="-mt-2 text-xs text-accent-2">{t("mirror.control.hint")}</p>}
      {session && (
        <p className="text-xs text-muted">
          {t("mirror.privacy")} · {formatBytes(session.bytes, lang)}
          {audioState === "none" && ` · ${t("mirror.noAudio")}`}
          {audioState === "unsupported" && ` · ${t("mirror.audioUnsupported")}`}
          {audioState === "broken" && ` · ${t("mirror.audioBroken")}`}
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
