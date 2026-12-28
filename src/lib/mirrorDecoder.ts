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

/** After an error the browser has already closed the decoder – closing it again throws. */
function shut(d: VideoDecoder | null) {
  if (d && d.state !== "closed") d.close();
}

export class MirrorDecoder {
  private decoder: VideoDecoder | null = null;
  private config: Uint8Array | null = null;
  private codec: string | null = null;
  private waitingForKey = true;
  private frames = 0;
  private bytes = 0;
  private dropped = 0;
  private decoded = 0;
  private hardware = true;
  private lastStats = performance.now();
  private stats: MirrorStats = { width: 0, height: 0, fps: 0, kbps: 0, dropped: 0 };
  private ctx: CanvasRenderingContext2D | null;
  private pending: VideoFrame | null = null;
  private raf: number | null = null;
  /** Sound from the phone (set when the session carries audio). */
  audio: MirrorAudio | null = null;
  /** Called after a picture was drawn (recording). */
  onPaint: (() => void) | null = null;

  constructor(
    private canvas: HTMLCanvasElement,
    private onStats: (s: MirrorStats) => void,
    private requestKeyframe: () => void,
  ) {
    this.ctx = canvas.getContext("2d", { alpha: false, desynchronized: true });
  }

  private setup() {
    if (!this.codec) return;
    shut(this.decoder);
    this.decoder = new VideoDecoder({
      output: (frame) => this.draw(frame),
      error: () => this.recover(),
    });
    // No `description`: the stream is Annex-B, configuration travels in-band.
    this.decoder.configure({ codec: this.codec, optimizeForLatency: true, hardwareAcceleration: this.hardware ? "prefer-hardware" : "no-preference" });
    this.waitingForKey = true;
  }

  private recover() {
    this.waitingForKey = true;
    // Not a single picture so far: this PC has no hardware decoder for it.
    if (this.decoded === 0) this.hardware = false;
    try {
      this.setup();
    } catch {
      /* configured again with the next config */
    }
    this.requestKeyframe();
  }

  /** Keeps only the newest decoded picture; it is drawn on the next display refresh. */
  private draw(frame: VideoFrame) {
    this.pending?.close();
    this.pending = frame;
    this.frames++;
    this.decoded++;
    if (this.raf == null) this.raf = requestAnimationFrame(() => this.paint());
  }

  private paint() {
    this.raf = null;
    const frame = this.pending;
    this.pending = null;
    if (!frame) return;
    const w = frame.displayWidth;
    const h = frame.displayHeight;
    if (this.canvas.width !== w || this.canvas.height !== h) {
      this.canvas.width = w;
      this.canvas.height = h;
    }
    this.ctx?.drawImage(frame, 0, 0, w, h);
    frame.close();
    this.onPaint?.();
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
    if (flags & 4) {
      this.audio?.push(flags, ts, data);
      return;
    }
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
    if (this.raf != null) cancelAnimationFrame(this.raf);
    this.pending?.close();
    this.pending = null;
    shut(this.decoder);
    this.decoder = null;
    this.audio?.close();
    this.audio = null;
  }
}

export function audioDecodingAvailable(): boolean {
  return typeof window !== "undefined" && "AudioDecoder" in window && "AudioContext" in window;
}

/**
 * Plays the phone's sound (Opus or AAC packets) with a small, steady delay:
 * decoded chunks are queued on an AudioContext clock ~80 ms ahead. When the queue
 * runs empty or drifts too far ahead it is reset, so the sound never lags behind.
 */
export class MirrorAudio {
  private ctx: AudioContext;
  private gain: GainNode;
  private decoder: AudioDecoder | null = null;
  private next = 0;
  private configured = false;
  private failed = false;
  private tap: MediaStreamAudioDestinationNode | null = null;

  constructor(
    private codec: "opus" | "aac",
    private sampleRate: number,
    private channels: number,
    volume: number,
  ) {
    this.ctx = new AudioContext({ latencyHint: "interactive", sampleRate: this.sampleRate });
    this.gain = this.ctx.createGain();
    this.gain.gain.value = volume;
    this.gain.connect(this.ctx.destination);
    // Opus needs no extra configuration; AAC waits for its config packet.
    if (codec === "opus") this.setup();
  }

  get broken() {
    return this.failed;
  }

  setVolume(v: number) {
    this.gain.gain.setTargetAtTime(v, this.ctx.currentTime, 0.02);
  }

  /** The sound for a recording – at full level, no matter what the volume slider says. */
  record(on: boolean): MediaStream | null {
    this.tap?.disconnect();
    this.tap = on ? this.ctx.createMediaStreamDestination() : null;
    return this.tap?.stream ?? null;
  }

  /** Browsers start audio only after a user action; call from a click if needed. */
  resume() {
    if (this.ctx.state === "suspended") void this.ctx.resume();
  }

  private setup(description?: Uint8Array) {
    try {
      this.decoder?.close();
    } catch {
      /* closed */
    }
    this.decoder = new AudioDecoder({
      output: (d) => this.play(d),
      error: () => {
        this.failed = true;
      },
    });
    this.decoder.configure({
      codec: this.codec === "opus" ? "opus" : "mp4a.40.2",
      sampleRate: this.sampleRate,
      numberOfChannels: this.channels,
      ...(description ? { description } : {}),
    });
    this.configured = true;
  }

  push(flags: number, ts: number, data: Uint8Array) {
    if (this.failed) return;
    if (flags & 1) {
      if (this.codec === "aac") this.setup(data.slice());
      return;
    }
    if (!this.configured || !this.decoder || this.decoder.state !== "configured") return;
    try {
      this.decoder.decode(new EncodedAudioChunk({ type: "key", timestamp: ts, data }));
    } catch {
      this.failed = true;
    }
  }

  private play(d: AudioData) {
    const frames = d.numberOfFrames;
    const ch = Math.min(d.numberOfChannels, 2);
    const buffer = this.ctx.createBuffer(ch, frames, d.sampleRate);
    try {
      for (let c = 0; c < ch; c++) {
        const plane = new Float32Array(frames);
        d.copyTo(plane, { planeIndex: c, format: "f32-planar" });
        buffer.copyToChannel(plane, c);
      }
    } catch {
      this.failed = true;
      d.close();
      return;
    }
    d.close();
    const now = this.ctx.currentTime;
    // Too far behind (gap) or too far ahead (lag builds up): start over close to "now".
    if (this.next < now + 0.02 || this.next > now + 0.35) this.next = now + 0.08;
    const src = this.ctx.createBufferSource();
    src.buffer = buffer;
    src.connect(this.gain);
    if (this.tap) src.connect(this.tap);
    src.start(this.next);
    this.next += buffer.duration;
  }

  close() {
    try {
      this.decoder?.close();
    } catch {
      /* closed */
    }
    this.decoder = null;
    void this.ctx.close().catch(() => undefined);
  }
}
