// Decodes the phone's H.264 screen stream with the web view's hardware decoder
// (WebCodecs) and draws it on a canvas. Frame format from the PC:
// [1 byte flags][8 bytes timestamp µs][H.264 Annex-B]; flags 1 = config, 2 = key frame.

export interface MirrorStats {
  width: number;
  height: number;
  fps: number;
  kbps: number;
  dropped: number;
}

export function webCodecsAvailable(): boolean {
  return typeof window !== "undefined" && "VideoDecoder" in window;
}

/** "avc1.PPCCLL" from the first SPS (NAL type 7) in Annex-B data. */
export function codecFromConfig(data: Uint8Array): string | null {
  for (let i = 0; i + 4 < data.length; i++) {
    const three = data[i] === 0 && data[i + 1] === 0 && data[i + 2] === 1;
    if (!three) continue;
    const nal = data[i + 3] ?? 0;
    if ((nal & 0x1f) === 7 && i + 6 < data.length) {
      const hex = (b: number | undefined) => (b ?? 0).toString(16).padStart(2, "0");
      return `avc1.${hex(data[i + 4])}${hex(data[i + 5])}${hex(data[i + 6])}`;
    }
  }
  return null;
}

function concat(a: Uint8Array, b: Uint8Array): Uint8Array {
  const out = new Uint8Array(a.length + b.length);
  out.set(a, 0);
  out.set(b, a.length);
  return out;
}

export class MirrorDecoder {
  private decoder: VideoDecoder | null = null;
  private config: Uint8Array | null = null;
  private codec: string | null = null;
  private waitingForKey = true;
  private frames = 0;
  private bytes = 0;
  private dropped = 0;
  private lastStats = performance.now();
  private stats: MirrorStats = { width: 0, height: 0, fps: 0, kbps: 0, dropped: 0 };
  private ctx: CanvasRenderingContext2D | null;

  constructor(
    private canvas: HTMLCanvasElement,
    private onStats: (s: MirrorStats) => void,
    private requestKeyframe: () => void,
  ) {
    this.ctx = canvas.getContext("2d", { alpha: false, desynchronized: true });
  }

  private setup() {
    if (!this.codec) return;
    this.decoder?.close();
    this.decoder = new VideoDecoder({
      output: (frame) => this.draw(frame),
      error: () => this.recover(),
    });
    // No `description`: the stream is Annex-B, configuration travels in-band.
    this.decoder.configure({ codec: this.codec, optimizeForLatency: true, hardwareAcceleration: "prefer-hardware" });
    this.waitingForKey = true;
  }

  private recover() {
    this.waitingForKey = true;
    try {
      this.setup();
    } catch {
      /* configured again with the next config */
    }
    this.requestKeyframe();
  }

  private draw(frame: VideoFrame) {
    const w = frame.displayWidth;
    const h = frame.displayHeight;
    if (this.canvas.width !== w || this.canvas.height !== h) {
      this.canvas.width = w;
      this.canvas.height = h;
    }
    this.ctx?.drawImage(frame, 0, 0, w, h);
    frame.close();
    this.frames++;
    this.stats.width = w;
    this.stats.height = h;
    const now = performance.now();
    if (now - this.lastStats >= 1000) {
      const s = (now - this.lastStats) / 1000;
      this.stats = { width: w, height: h, fps: Math.round(this.frames / s), kbps: Math.round((this.bytes * 8) / 1000 / s), dropped: this.dropped };
      this.frames = 0;
      this.bytes = 0;
      this.lastStats = now;
      this.onStats(this.stats);
    }
  }

  push(buf: ArrayBuffer) {
    if (buf.byteLength < 10) return;
    const view = new DataView(buf);
    const flags = view.getUint8(0);
    const ts = Number(view.getBigUint64(1));
    const data = new Uint8Array(buf, 9);
    this.bytes += buf.byteLength;
    if (flags & 1) {
      this.config = data.slice();
      const codec = codecFromConfig(this.config);
      if (codec && (codec !== this.codec || !this.decoder || this.decoder.state === "closed")) {
        this.codec = codec;
        this.setup();
      }
      return;
    }
    if (!this.decoder || this.decoder.state !== "configured") {
      if (!this.config) this.requestKeyframe();
      return;
    }
    const key = (flags & 2) !== 0;
    if (this.waitingForKey && !key) return;
    // Behind? Skip until the next key frame instead of building up delay.
    if (!key && this.decoder.decodeQueueSize > 4) {
      this.dropped++;
      this.waitingForKey = true;
      this.requestKeyframe();
      return;
    }
    const payload = key && this.config ? concat(this.config, data) : data;
    try {
      this.decoder.decode(new EncodedVideoChunk({ type: key ? "key" : "delta", timestamp: ts, data: payload }));
      if (key) this.waitingForKey = false;
    } catch {
      this.recover();
    }
  }

  close() {
    try {
      this.decoder?.close();
    } catch {
      /* already closed */
    }
    this.decoder = null;
  }
}
