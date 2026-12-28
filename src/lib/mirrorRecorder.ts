// Records the phone screen as a video while it is shared. The picture is drawn into a frame
// of fixed size: when the phone is turned, the video keeps its format instead of breaking.

import type { MirrorAudio } from "./mirrorDecoder";

const FORMATS = [
  { mime: "video/mp4;codecs=avc1.640033,mp4a.40.2", ext: "mp4" },
  { mime: "video/mp4;codecs=avc1.4d0033,mp4a.40.2", ext: "mp4" },
  { mime: "video/webm;codecs=vp9,opus", ext: "webm" },
  { mime: "video/webm;codecs=vp8,opus", ext: "webm" },
  { mime: "video/webm", ext: "webm" },
] as const;

export function recordFormat(): { mime: string; ext: string } | null {
  if (typeof MediaRecorder === "undefined") return null;
  return FORMATS.find((f) => MediaRecorder.isTypeSupported(f.mime)) ?? null;
}

/** Where a picture of `w`×`h` lands in a frame of `W`×`H` (whole, centred). */
export function fitInto(w: number, h: number, W: number, H: number): { x: number; y: number; w: number; h: number } {
  const k = Math.min(W / Math.max(1, w), H / Math.max(1, h));
  const fw = Math.round(w * k);
  const fh = Math.round(h * k);
  return { x: Math.round((W - fw) / 2), y: Math.round((H - fh) / 2), w: fw, h: fh };
}

const even = (n: number) => Math.max(2, n - (n % 2));

export interface RecorderIo {
  start: (ext: string) => Promise<void>;
  chunk: (data: Uint8Array) => Promise<void>;
  /** Name of the finished file. */
  stop: () => Promise<string | null>;
}

export class MirrorRecorder {
  private frame = document.createElement("canvas");
  private ctx = this.frame.getContext("2d", { alpha: false })!;
  private rec: MediaRecorder | null = null;
  /** Pieces are written one after the other. */
  private queue: Promise<unknown> = Promise.resolve();
  private stopping: Promise<string | null> | null = null;
  readonly startedAt = Date.now();

  private constructor(
    private source: HTMLCanvasElement,
    private audio: MirrorAudio | null,
    private io: RecorderIo,
    private onFail: (e: unknown) => void,
  ) {}

  static async start(source: HTMLCanvasElement, audio: MirrorAudio | null, io: RecorderIo, onFail: (e: unknown) => void): Promise<MirrorRecorder> {
    const format = recordFormat();
    if (!format) throw new Error("no_recorder");
    const r = new MirrorRecorder(source, audio, io, onFail);
    r.frame.width = even(source.width);
    r.frame.height = even(source.height);
    r.paint();
    await io.start(format.ext);
    try {
      const stream = r.frame.captureStream();
      for (const t of audio?.record(true)?.getAudioTracks() ?? []) stream.addTrack(t);
      const bits = Math.min(24_000_000, Math.max(4_000_000, r.frame.width * r.frame.height * 6));
      r.rec = new MediaRecorder(stream, { mimeType: format.mime, videoBitsPerSecond: bits, audioBitsPerSecond: 160_000 });
      r.rec.ondataavailable = (e) => {
        if (!e.data.size) return;
        r.queue = r.queue
          .then(async () => io.chunk(new Uint8Array(await e.data.arrayBuffer())))
          .catch((err: unknown) => r.fail(err));
      };
      r.rec.onerror = (e) => r.fail((e as Event & { error?: unknown }).error ?? e);
      r.rec.start(1000);
      // Even a still picture has to be in the video.
      r.paint();
    } catch (e) {
      audio?.record(false);
      await io.stop().catch(() => undefined);
      throw e;
    }
    return r;
  }

  private failed = false;
  private fail(e: unknown) {
    if (this.failed) return;
    this.failed = true;
    void this.stop().catch(() => undefined);
    this.onFail(e);
  }

  /** Call after every new picture. */
  paint() {
    const { width: W, height: H } = this.frame;
    const r = fitInto(this.source.width, this.source.height, W, H);
    if (r.w !== W || r.h !== H) {
      this.ctx.fillStyle = "#000";
      this.ctx.fillRect(0, 0, W, H);
    }
    this.ctx.drawImage(this.source, r.x, r.y, r.w, r.h);
  }

  /** Ends the recording and returns the file name. Calling it twice is fine. */
  stop(): Promise<string | null> {
    this.stopping ??= (async () => {
      const rec = this.rec;
      if (rec && rec.state !== "inactive") {
        this.paint();
        await new Promise<void>((done) => {
          rec.addEventListener("stop", () => done(), { once: true });
          rec.stop();
        });
      }
      this.audio?.record(false);
      await this.queue;
      return this.io.stop();
    })();
    return this.stopping;
  }
}
