// The 3D vault of the library: a corridor with a deposit box for every game. Only draws when
// something moves, so it costs nothing while nobody walks around.

import * as THREE from "three";
import { RoomEnvironment } from "three/examples/jsm/environments/RoomEnvironment.js";
import { columnsFor, endZ, HALF_WIDTH, HEIGHT, letterSigns, PER_COLUMN, PITCH, slot, START_Z, walkRange } from "./roomLayout";

export interface RoomGame {
  id: number;
  title: string;
  /** Picture addresses, best first. */
  pictures: string[];
  /** Colours of the placeholder. */
  hue: number;
  installed: boolean;
  gold: boolean;
  light: string;
}

export interface RoomOptions {
  accent: string;
  letters: boolean;
  still: boolean;
  onHover: (game: RoomGame | null, x: number, y: number) => void;
  onSelect: (game: RoomGame | null) => void;
  /** 0–1: how far along the corridor. */
  onWalk: (progress: number) => void;
}

const COVER_W = 0.8;
const COVER_H = 1.2;
const EYE = 1.95;
const SEE = 26;
const MAX_TEXTURES = 170;
const TURN = Math.PI / 2;

const GOLD = new THREE.Color("#f0b53c");
const STEEL = new THREE.Color("#8b919f");

/** Rectangle with a hole, a little thick. */
function frameGeometry(w: number, h: number, rim: number, depth: number) {
  const s = new THREE.Shape();
  s.moveTo(-w / 2, -h / 2).lineTo(w / 2, -h / 2).lineTo(w / 2, h / 2).lineTo(-w / 2, h / 2).closePath();
  const hole = new THREE.Path();
  const [iw, ih] = [w / 2 - rim, h / 2 - rim];
  hole.moveTo(-iw, -ih).lineTo(-iw, ih).lineTo(iw, ih).lineTo(iw, -ih).closePath();
  s.holes.push(hole);
  return new THREE.ExtrudeGeometry(s, { depth, bevelEnabled: true, bevelSize: 0.012, bevelThickness: 0.012, bevelSegments: 2 });
}

function canvasTexture(w: number, h: number, draw: (x: CanvasRenderingContext2D) => void) {
  const c = document.createElement("canvas");
  c.width = w;
  c.height = h;
  draw(c.getContext("2d")!);
  const t = new THREE.CanvasTexture(c);
  t.colorSpace = THREE.SRGBColorSpace;
  t.anisotropy = 4;
  return t;
}

const loadImage = (url: string) =>
  new Promise<HTMLImageElement>((resolve, reject) => {
    const img = new Image();
    img.crossOrigin = "anonymous";
    img.onload = () => (img.naturalWidth > 0 ? resolve(img) : reject(new Error("empty")));
    img.onerror = () => reject(new Error("load"));
    img.src = url;
  });

interface Box {
  game: RoomGame;
  index: number;
  cover: THREE.Mesh<THREE.PlaneGeometry, THREE.MeshBasicMaterial>;
  mirror: THREE.Mesh;
  /** The whole front with its frame; only for the mouse, never drawn. */
  front: THREE.Mesh;
  home: THREE.Vector3;
  normal: THREE.Vector3;
  placeholder: THREE.Texture | null;
  texture: THREE.Texture | null;
  loading: boolean;
  failed: boolean;
  used: number;
  /** 0 = in the box, 1 = taken out. */
  out: number;
  hover: number;
}

export class VaultRoom {
  private readonly renderer: THREE.WebGLRenderer;
  private readonly scene = new THREE.Scene();
  private readonly camera = new THREE.PerspectiveCamera(62, 1, 0.05, 60);
  private readonly lamp = new THREE.PointLight("#fff1dc", 9, 11, 1.7);
  private readonly boxes: Box[] = [];
  private readonly keys = new Set<string>();
  private readonly range: { near: number; far: number };
  private readonly doors: THREE.InstancedMesh[] = [];
  private readonly cleanup: Array<() => void> = [];
  private readonly ray = new THREE.Raycaster();
  private wheel: THREE.Object3D | null = null;

  private x = 0;
  private z = START_Z;
  private goalZ: number | null = null;
  private yaw = 0;
  private pitch = 0;
  private vx = 0;
  private vz = 0;
  private bob = 0;
  private selected: Box | null = null;
  private hovered: Box | null = null;
  /** 0 = walking, 1 = in front of the open box. */
  private zoom = 0;
  private drag: { x: number; y: number; moved: number } | null = null;
  private pointer: { x: number; y: number } | null = null;
  private raf = 0;
  private last = 0;
  private dirty = true;
  private paused = false;
  private disposed = false;

  constructor(
    private readonly host: HTMLElement,
    games: RoomGame[],
    private readonly options: RoomOptions,
    start?: { z: number; yaw: number },
  ) {
    this.renderer = new THREE.WebGLRenderer({ antialias: true, powerPreference: "high-performance" });
    this.renderer.toneMapping = THREE.ACESFilmicToneMapping;
    this.renderer.toneMappingExposure = 0.95;
    this.renderer.domElement.style.display = "block";
    host.appendChild(this.renderer.domElement);

    const columns = columnsFor(games.length);
    this.range = walkRange(columns);
    if (start) {
      this.z = Math.max(this.range.far, Math.min(this.range.near, start.z));
      this.yaw = start.yaw;
    }
    this.scene.background = new THREE.Color("#07080c");
    this.scene.fog = new THREE.Fog("#07080c", 7, SEE);

    const pmrem = new THREE.PMREMGenerator(this.renderer);
    const room = new RoomEnvironment();
    const env = pmrem.fromScene(room, 0.04);
    this.scene.environment = env.texture;
    this.scene.environmentIntensity = 0.32;
    pmrem.dispose();
    room.dispose();
    this.cleanup.push(() => env.dispose());

    this.scene.add(new THREE.HemisphereLight("#cfd6ff", "#1a1420", 0.5), this.lamp);
    this.buildHall(columns);
    this.buildBoxes(games, columns);
    if (options.letters) this.buildSigns(games);
    this.buildDoor(columns);
    this.listen();
    this.resize();
    this.wake();
  }

  // ----- Building ------------------------------------------------------------------------------

  private keep<T extends { dispose: () => void }>(thing: T): T {
    this.cleanup.push(() => thing.dispose());
    return thing;
  }

  private buildHall(columns: number) {
    const far = endZ(columns);
    const near = START_Z + 1.5;
    const length = near - far;
    const middle = (near + far) / 2;
    const wall = this.keep(new THREE.MeshStandardMaterial({ color: "#23262f", metalness: 0.75, roughness: 0.52 }));
    const side = this.keep(new THREE.PlaneGeometry(length, HEIGHT));
    for (const s of [-1, 1]) {
      const m = new THREE.Mesh(side, wall);
      m.position.set(s * (HALF_WIDTH + 0.16), HEIGHT / 2, middle);
      m.rotation.y = -s * TURN;
      this.scene.add(m);
    }
    const end = this.keep(new THREE.PlaneGeometry(HALF_WIDTH * 2 + 0.4, HEIGHT));
    const back = new THREE.Mesh(end, wall);
    back.position.set(0, HEIGHT / 2, near);
    back.rotation.y = Math.PI;
    const front = new THREE.Mesh(end, wall);
    front.position.set(0, HEIGHT / 2, far);
    this.scene.add(back, front);

    const flat = this.keep(new THREE.PlaneGeometry(HALF_WIDTH * 2 + 0.4, length));
    const ceiling = new THREE.Mesh(flat, this.keep(new THREE.MeshStandardMaterial({ color: "#15171d", metalness: 0.4, roughness: 0.8 })));
    ceiling.position.set(0, HEIGHT, middle);
    ceiling.rotation.x = TURN;
    // Dark polished floor: the mirrored hall below shines through.
    const tiles = this.keep(
      canvasTexture(256, 256, (x) => {
        x.fillStyle = "#13151b";
        x.fillRect(0, 0, 256, 256);
        x.strokeStyle = "#2a2e39";
        x.lineWidth = 3;
        x.strokeRect(0, 0, 256, 256);
      }),
    );
    tiles.wrapS = tiles.wrapT = THREE.RepeatWrapping;
    tiles.repeat.set(4, Math.round(length / 1.37));
    const floor = new THREE.Mesh(flat, this.keep(new THREE.MeshStandardMaterial({ map: tiles, metalness: 0.35, roughness: 0.3, transparent: true, opacity: 0.86 })));
    floor.position.set(0, 0, middle);
    floor.rotation.x = -TURN;
    floor.renderOrder = 1;
    this.scene.add(ceiling, floor);

    // Light strips: warm above, accent colour along the floor.
    const warm = this.keep(new THREE.MeshBasicMaterial({ color: "#ffe9c9", toneMapped: false }));
    const accent = this.keep(new THREE.MeshBasicMaterial({ color: this.options.accent, toneMapped: false }));
    const top = this.keep(new THREE.BoxGeometry(0.07, 0.03, length));
    const low = this.keep(new THREE.BoxGeometry(0.03, 0.035, length));
    for (const s of [-1, 1]) {
      const a = new THREE.Mesh(top, warm);
      a.position.set(s * 1.25, HEIGHT - 0.02, middle);
      const b = new THREE.Mesh(low, accent);
      b.position.set(s * (HALF_WIDTH + 0.12), 0.05, middle);
      this.scene.add(a, b);
    }
    // Ribs over the ceiling give a feeling for the distance.
    const rib = this.keep(new THREE.BoxGeometry(HALF_WIDTH * 2 + 0.4, 0.12, 0.16));
    const ribs = new THREE.InstancedMesh(rib, wall, Math.max(1, Math.floor(length / (PITCH * 3))));
    const m = new THREE.Matrix4();
    for (let i = 0; i < ribs.count; i++) ribs.setMatrixAt(i, m.makeTranslation(0, HEIGHT - 0.06, near - 1.2 - i * PITCH * 3));
    this.scene.add(ribs);
    this.cleanup.push(() => ribs.dispose());
    for (let i = 0; i * 7 < length; i++) {
      const l = new THREE.PointLight("#ffe6c4", 7, 9, 1.8);
      l.position.set(0, HEIGHT - 0.5, near - 2.5 - i * 7);
      if (i < 5) this.scene.add(l);
    }
  }

  private buildBoxes(games: RoomGame[], columns: number) {
    const total = columns * PER_COLUMN;
    const frame = this.keep(frameGeometry(0.98, 1.33, 0.075, 0.1));
    const rim = this.keep(frameGeometry(COVER_W + 0.03, COVER_H + 0.03, 0.028, 0.012));
    rim.translate(COVER_W / 2, 0, 0);
    const pane = this.keep(new THREE.PlaneGeometry(COVER_W, COVER_H));
    pane.translate(COVER_W / 2, 0, 0.012);
    const steel = this.keep(new THREE.MeshStandardMaterial({ metalness: 0.92, roughness: 0.34 }));
    const glass = this.keep(new THREE.MeshStandardMaterial({ color: "#ffffff", metalness: 1, roughness: 0.06, transparent: true, opacity: 0.09, depthWrite: false }));
    const lid = this.keep(new THREE.BoxGeometry(COVER_W, COVER_H, 0.04));
    const lidMat = this.keep(new THREE.MeshStandardMaterial({ color: "#4a4f5c", metalness: 0.9, roughness: 0.42 }));
    const knob = this.keep(new THREE.CylinderGeometry(0.055, 0.055, 0.05, 20));
    knob.rotateX(TURN);
    const lamp = this.keep(new THREE.SphereGeometry(0.017, 10, 8));

    const frames = new THREE.InstancedMesh(frame, steel, total);
    const rims = new THREE.InstancedMesh(rim, steel, games.length || 1);
    const panes = new THREE.InstancedMesh(pane, glass, games.length || 1);
    const lids = new THREE.InstancedMesh(lid, lidMat, Math.max(1, total - games.length));
    const knobs = new THREE.InstancedMesh(knob, steel, Math.max(1, total - games.length));
    const lamps = new THREE.InstancedMesh(lamp, this.keep(new THREE.MeshBasicMaterial({ toneMapped: false })), games.length || 1);
    rims.count = panes.count = lamps.count = games.length;
    lids.count = knobs.count = total - games.length;
    panes.renderOrder = 3;
    this.doors.push(rims, panes);

    const m = new THREE.Matrix4();
    const q = new THREE.Quaternion();
    const one = new THREE.Vector3(1, 1, 1);
    const up = new THREE.Vector3(0, 1, 0);
    const plane = this.keep(new THREE.PlaneGeometry(COVER_W, COVER_H));
    const whole = this.keep(new THREE.PlaneGeometry(PITCH, 1.36));
    const mirrored = new THREE.Group();
    mirrored.scale.y = -1;

    for (let i = 0; i < total; i++) {
      const s = slot(i);
      const game = games[i];
      q.setFromAxisAngle(up, -s.side * TURN);
      const normal = new THREE.Vector3(-s.side, 0, 0);
      const at = (out: number, dy = 0, along = 0) => new THREE.Vector3(s.x - s.side * out, s.y + dy, s.z + along);
      frames.setMatrixAt(i, m.compose(at(-0.1), q, one));
      frames.setColorAt(i, game?.gold ? GOLD : STEEL);
      if (!game) {
        lids.setMatrixAt(i - games.length, m.compose(at(-0.03), q, one));
        knobs.setMatrixAt(i - games.length, m.compose(at(0.01), q, one));
        knobs.setColorAt(i - games.length, STEEL);
        continue;
      }
      rims.setColorAt(i, game.gold ? GOLD : STEEL);
      lamps.setMatrixAt(i, m.compose(at(0.02, -0.63), q, one));
      lamps.setColorAt(i, new THREE.Color(game.light));
      const mat = new THREE.MeshBasicMaterial({ toneMapped: false, color: game.installed ? "#ffffff" : "#8a8f9c" });
      const cover = new THREE.Mesh(plane, mat);
      cover.position.copy(at(-0.05));
      cover.quaternion.copy(q);
      const mirror = new THREE.Mesh(plane, mat);
      mirror.position.copy(cover.position);
      mirror.quaternion.copy(q);
      mirrored.add(mirror);
      this.scene.add(cover);
      this.cleanup.push(() => mat.dispose());
      const front = new THREE.Mesh(whole, mat);
      front.position.copy(cover.position);
      front.quaternion.copy(q);
      front.updateMatrixWorld();
      const box: Box = { game, index: i, cover, mirror, front, home: cover.position.clone(), normal, placeholder: null, texture: null, loading: false, failed: false, used: 0, out: 0, hover: 0 };
      front.userData.box = box;
      this.boxes.push(box);
      this.setDoor(box);
      this.showPlaceholder(box);
    }
    const mirrorFrames = new THREE.InstancedMesh(frame, steel, total);
    mirrorFrames.instanceMatrix = frames.instanceMatrix;
    mirrorFrames.instanceColor = frames.instanceColor;
    mirrored.add(mirrorFrames);

    // A warm shine around finished games.
    const golden = this.boxes.filter((b) => b.game.gold);
    if (golden.length) {
      const glowMap = this.keep(
        canvasTexture(128, 160, (x) => {
          x.filter = "blur(11px)";
          x.strokeStyle = "#ffcf66";
          x.lineWidth = 9;
          x.strokeRect(30, 34, 68, 92);
        }),
      );
      const glow = new THREE.InstancedMesh(
        this.keep(new THREE.PlaneGeometry(1.72, 2.24)),
        this.keep(new THREE.MeshBasicMaterial({ map: glowMap, blending: THREE.AdditiveBlending, transparent: true, depthWrite: false, opacity: 0.8 })),
        golden.length,
      );
      golden.forEach((b, i) => glow.setMatrixAt(i, m.compose(b.home.clone().addScaledVector(b.normal, 0.075), b.cover.quaternion, one)));
      glow.renderOrder = 2;
      this.scene.add(glow);
      this.cleanup.push(() => glow.dispose());
    }
    this.scene.add(frames, rims, panes, lids, knobs, lamps, mirrored);
    // Everything is spread along the hall; the bounding boxes of the instances are not needed.
    for (const x of [frames, rims, panes, lids, knobs, lamps, mirrorFrames]) {
      x.frustumCulled = false;
      this.cleanup.push(() => x.dispose());
    }
  }

  /** The glass door hangs on the left side of the box. */
  private setDoor(b: Box) {
    const m = new THREE.Matrix4();
    const place = new THREE.Matrix4().compose(b.home.clone().addScaledVector(b.normal, 0.07), b.cover.quaternion.clone(), new THREE.Vector3(1, 1, 1));
    m.makeTranslation(-COVER_W / 2, 0, 0).premultiply(place);
    m.multiply(new THREE.Matrix4().makeRotationY(-b.out * 1.95));
    for (const d of this.doors) {
      d.setMatrixAt(b.index, m);
      d.instanceMatrix.needsUpdate = true;
    }
  }

  private showPlaceholder(b: Box) {
    if (!b.placeholder) {
      const words = b.game.title.split(/\s+/);
      b.placeholder = canvasTexture(128, 192, (x) => {
        const g = x.createLinearGradient(0, 0, 70, 192);
        g.addColorStop(0, `hsl(${b.game.hue} 42% 32%)`);
        g.addColorStop(1, `hsl(${(b.game.hue + 60) % 360} 34% 11%)`);
        x.fillStyle = g;
        x.fillRect(0, 0, 128, 192);
        x.fillStyle = "rgb(255 255 255 / 0.9)";
        x.font = "700 13px Inter, 'Segoe UI', sans-serif";
        const lines: string[] = [];
        for (const w of words) {
          const l = lines[lines.length - 1];
          if (l && x.measureText(`${l} ${w}`).width < 108) lines[lines.length - 1] = `${l} ${w}`;
          else lines.push(w);
        }
        const show = lines.slice(0, 5);
        show.forEach((l, i) => x.fillText(l, 10, 180 - (show.length - 1 - i) * 16, 108));
      });
    }
    b.cover.material.map = b.placeholder;
    b.cover.material.needsUpdate = true;
  }

  private buildSigns(games: RoomGame[]) {
    const plane = this.keep(new THREE.PlaneGeometry(0.42, 0.3));
    for (const { letter, index } of letterSigns(games.map((g) => g.title))) {
      const s = slot(index);
      const map = this.keep(
        canvasTexture(112, 80, (x) => {
          x.fillStyle = "#0d0e13";
          x.beginPath();
          x.roundRect(2, 2, 108, 76, 14);
          x.fill();
          x.strokeStyle = this.options.accent;
          x.lineWidth = 4;
          x.stroke();
          x.fillStyle = "#ffffff";
          x.font = "800 52px Inter, 'Segoe UI', sans-serif";
          x.textAlign = "center";
          x.textBaseline = "middle";
          x.fillText(letter, 56, 43);
        }),
      );
      const mat = this.keep(new THREE.MeshBasicMaterial({ map, toneMapped: false, transparent: true, side: THREE.DoubleSide }));
      const sign = new THREE.Mesh(plane, mat);
      // Stands out from the wall, readable while walking.
      sign.position.set(s.side * (HALF_WIDTH - 0.24), HEIGHT - 0.3, s.z + PITCH / 2);
      this.scene.add(sign);
    }
  }

  /** The door of the logo at the end of the hall. */
  private buildDoor(columns: number) {
    const g = new THREE.Group();
    g.position.set(0, 2.1, endZ(columns) + 0.05);
    const steel = this.keep(new THREE.MeshStandardMaterial({ color: "#5b606e", metalness: 0.9, roughness: 0.36 }));
    const dark = this.keep(new THREE.MeshStandardMaterial({ color: "#1a1a24", metalness: 0.6, roughness: 0.5 }));
    const white = this.keep(new THREE.MeshStandardMaterial({ color: "#e9ebf2", metalness: 0.7, roughness: 0.26 }));
    // Shines through the dark: the goal at the end of the hall is seen from the entrance.
    const ring = this.keep(new THREE.MeshBasicMaterial({ color: this.options.accent, toneMapped: false, fog: false }));
    const add = (geo: THREE.BufferGeometry, mat: THREE.Material, z: number, parent: THREE.Object3D = g) => {
      const mesh = new THREE.Mesh(this.keep(geo), mat);
      mesh.position.z = z;
      parent.add(mesh);
      return mesh;
    };
    const disc = (r: number, d: number, seg = 72) => new THREE.CylinderGeometry(r, r, d, seg).rotateX(TURN);
    add(disc(1.92, 0.12), dark, 0.06);
    add(disc(1.74, 0.3), steel, 0.2);
    add(disc(1.3, 0.06), dark, 0.37);
    add(new THREE.TorusGeometry(1.24, 0.075, 18, 96), ring, 0.4);
    for (let i = 0; i < 8; i++) {
      const bolt = add(new THREE.CylinderGeometry(0.1, 0.1, 0.34, 18), white, 0.2);
      const a = (i * Math.PI) / 4 + Math.PI / 8;
      bolt.position.set(Math.cos(a) * 1.8, Math.sin(a) * 1.8, 0.2);
      bolt.rotation.z = a - TURN;
    }
    for (let i = 0; i < 24; i++) {
      const rivet = add(new THREE.SphereGeometry(0.035, 10, 8), white, 0.35);
      const a = (i * Math.PI) / 12;
      rivet.position.set(Math.cos(a) * 1.55, Math.sin(a) * 1.55, 0.35);
    }
    const wheel = new THREE.Group();
    wheel.position.z = 0.52;
    for (let i = 0; i < 3; i++) {
      const a = TURN + (i * Math.PI * 2) / 3;
      const spoke = add(new THREE.CylinderGeometry(0.05, 0.05, 0.86, 14), white, 0, wheel);
      spoke.position.set(Math.cos(a) * 0.43, Math.sin(a) * 0.43, 0);
      spoke.rotation.z = a - TURN;
      const end = add(new THREE.SphereGeometry(0.11, 18, 14), white, 0, wheel);
      end.position.set(Math.cos(a) * 0.88, Math.sin(a) * 0.88, 0);
    }
    add(disc(0.2, 0.18, 32), ring, 0.02, wheel);
    g.add(wheel);
    this.wheel = wheel;
    this.scene.add(g);
    const l = new THREE.PointLight(this.options.accent, 8, 7, 1.6);
    l.position.set(0, 2.2, endZ(columns) + 1.7);
    this.scene.add(l);
  }

  // ----- Input -----------------------------------------------------------------------------------

  private listen() {
    const el = this.renderer.domElement;
    const on = <K extends keyof HTMLElementEventMap>(t: HTMLElement | Window, k: K, f: (e: HTMLElementEventMap[K]) => void, o?: AddEventListenerOptions) => {
      t.addEventListener(k, f as EventListener, o);
      this.cleanup.push(() => t.removeEventListener(k, f as EventListener, o));
    };
    el.style.touchAction = "none";
    on(el, "pointerdown", (e) => {
      if (e.button !== 0) return;
      this.drag = { x: e.clientX, y: e.clientY, moved: 0 };
      el.setPointerCapture(e.pointerId);
      this.host.focus({ preventScroll: true });
    });
    on(el, "pointermove", (e) => {
      const r = el.getBoundingClientRect();
      this.pointer = { x: ((e.clientX - r.left) / r.width) * 2 - 1, y: 1 - ((e.clientY - r.top) / r.height) * 2 };
      const d = this.drag;
      if (d && !this.selected) {
        const dx = e.clientX - d.x;
        const dy = e.clientY - d.y;
        d.moved += Math.abs(dx) + Math.abs(dy);
        d.x = e.clientX;
        d.y = e.clientY;
        if (d.moved > 5) {
          // The hall follows the hand.
          this.yaw += dx * 0.0042;
          this.pitch = Math.max(-0.75, Math.min(0.75, this.pitch + dy * 0.0036));
        }
      }
      this.wake();
    });
    on(el, "pointerup", (e) => {
      const d = this.drag;
      this.drag = null;
      if (!d || d.moved > 5 || e.button !== 0) return;
      const hit = this.pick();
      if (this.selected) this.select(hit && hit !== this.selected ? hit : null);
      else if (hit) this.select(hit);
    });
    on(el, "pointerleave", () => {
      this.pointer = null;
      this.wake();
    });
    on(
      el,
      "wheel",
      (e) => {
        e.preventDefault();
        if (this.selected) return this.select(null);
        // Like in every list: turning down goes on – towards where one looks.
        const dir = Math.cos(this.yaw) >= 0 ? -1 : 1;
        const from = this.goalZ ?? this.z;
        this.goalZ = this.clampZ(from + dir * Math.sign(e.deltaY) * Math.min(1.7, Math.abs(e.deltaY) * 0.012));
        this.wake();
      },
      { passive: false },
    );
    on(this.host, "keydown", (e) => {
      const k = e.key.length === 1 ? e.key.toLowerCase() : e.key;
      if (e.ctrlKey || e.altKey || e.metaKey) return;
      if (WALK.includes(k)) {
        e.preventDefault();
        if (this.selected) this.select(null);
        this.keys.add(k);
        this.goalZ = null;
        this.wake();
      }
    });
    on(window, "keyup", (e) => this.keys.delete(e.key.length === 1 ? e.key.toLowerCase() : e.key));
    on(window, "blur", () => this.keys.clear());
    on(el, "webglcontextlost" as "error", (e) => e.preventDefault());
    const o = new ResizeObserver(() => this.resize());
    o.observe(this.host);
    this.cleanup.push(() => o.disconnect());
  }

  private clampZ = (z: number) => Math.max(this.range.far, Math.min(this.range.near, z));

  private pick(): Box | null {
    if (!this.pointer) return null;
    this.ray.setFromCamera(new THREE.Vector2(this.pointer.x, this.pointer.y), this.camera);
    this.ray.far = 15;
    const near = this.boxes.filter((b) => Math.abs(b.home.z - this.camera.position.z) < 15).map((b) => b.front);
    return (this.ray.intersectObjects(near, false)[0]?.object.userData.box as Box | undefined) ?? null;
  }

  select(box: Box | null) {
    this.selected = box;
    this.keys.clear();
    this.goalZ = null;
    if (box) this.setHover(null);
    this.options.onSelect(box?.game ?? null);
    this.wake();
  }

  close() {
    if (this.selected) this.select(null);
  }

  /** From the slider: 0 = entrance, 1 = vault door. */
  walkTo(progress: number) {
    if (this.selected) this.select(null);
    this.goalZ = this.range.near + (this.range.far - this.range.near) * progress;
    this.wake();
  }

  place = () => ({ z: this.z, yaw: this.yaw });

  pause(on: boolean) {
    this.paused = on;
    if (!on) this.wake();
  }

  private setHover(b: Box | null) {
    if (b === this.hovered) return;
    this.hovered = b;
    this.renderer.domElement.style.cursor = b ? "pointer" : "grab";
    this.wake();
  }

  // ----- Every frame ---------------------------------------------------------------------------

  private resize() {
    const w = this.host.clientWidth;
    const h = this.host.clientHeight;
    if (!w || !h) return;
    this.renderer.setPixelRatio(Math.min(window.devicePixelRatio || 1, 1.75));
    this.renderer.setSize(w, h);
    this.camera.aspect = w / h;
    this.camera.updateProjectionMatrix();
    this.wake();
  }

  private wake() {
    this.dirty = true;
    if (this.raf || this.disposed || this.paused) return;
    this.last = performance.now();
    this.raf = requestAnimationFrame(this.frame);
  }

  private readonly frame = (now: number) => {
    this.raf = 0;
    if (this.disposed || this.paused) return;
    // Marks "in the middle of a picture", so `wake` does not start a second loop.
    this.raf = -1;
    const dt = Math.min(0.05, Math.max(0.001, (now - this.last) / 1000));
    this.last = now;
    this.dirty = false;
    const busy = this.move(dt);
    this.pictures(now);
    this.renderer.render(this.scene, this.camera);
    this.raf = busy || this.dirty ? requestAnimationFrame(this.frame) : 0;
  };

  /** Moves everything one step. True while something is still on its way. */
  private move(dt: number): boolean {
    const still = this.options.still;
    const k = (...names: string[]) => names.some((n) => this.keys.has(n));
    const forward = Number(k("w", "ArrowUp")) - Number(k("s", "ArrowDown"));
    const side = Number(k("d")) - Number(k("a"));
    const turn = Number(k("ArrowLeft")) - Number(k("ArrowRight"));
    const ease = (from: number, to: number, speed: number) => (still ? to : from + (to - from) * (1 - Math.exp(-speed * dt)));

    this.yaw += turn * 1.7 * dt;
    const speed = this.keys.has("Shift") ? 7 : 3.9;
    const sin = Math.sin(this.yaw);
    const cos = Math.cos(this.yaw);
    this.vx = ease(this.vx, (-sin * forward + cos * side) * speed, 9);
    this.vz = ease(this.vz, (-cos * forward - sin * side) * speed, 9);
    if (Math.abs(this.vx) + Math.abs(this.vz) < 0.01) this.vx = this.vz = 0;
    this.x = Math.max(-1.55, Math.min(1.55, this.x + this.vx * dt));
    this.z = this.clampZ(this.z + this.vz * dt);
    if (this.goalZ != null) {
      this.z = ease(this.z, this.goalZ, 6);
      if (Math.abs(this.z - this.goalZ) < 0.004) {
        this.z = this.goalZ;
        this.goalZ = null;
      }
    }
    const walked = Math.hypot(this.vx, this.vz);
    this.bob += walked * dt;

    this.zoom = ease(this.zoom, this.selected ? 1 : 0, 6.5);
    if (Math.abs(this.zoom - (this.selected ? 1 : 0)) < 0.002) this.zoom = this.selected ? 1 : 0;

    const eye = new THREE.Vector3(this.x, EYE + (still ? 0 : Math.sin(this.bob * 3.4) * 0.018 * Math.min(1, walked / 3)), this.z);
    const look = new THREE.Quaternion().setFromEuler(new THREE.Euler(this.pitch, this.yaw, 0, "YXZ"));
    if (this.selected) this.lastBox = this.selected;
    if (this.zoom > 0 && this.lastBox) {
      const b = this.lastBox;
      // A little to the side: the text stands to the right of the cover.
      const right = new THREE.Vector3(1, 0, 0).applyQuaternion(b.cover.quaternion);
      const spot = b.home.clone().addScaledVector(b.normal, 2.5).addScaledVector(right, 0.66);
      eye.lerp(spot, smooth(this.zoom));
      const facing = new THREE.Quaternion().setFromAxisAngle(new THREE.Vector3(0, 1, 0), b.normal.x > 0 ? TURN : -TURN);
      look.slerp(facing, smooth(this.zoom));
    }
    this.camera.position.copy(eye);
    this.camera.quaternion.copy(look);
    this.camera.updateMatrixWorld();
    this.lamp.position.set(eye.x, eye.y + 0.7, eye.z);

    const hit = !this.drag && !this.selected && this.zoom < 0.2 ? this.pick() : null;
    this.setHover(hit);

    let busy = walked > 0 || turn !== 0 || forward !== 0 || side !== 0 || this.goalZ != null || (this.zoom > 0 && this.zoom < 1);
    for (const b of this.boxes) {
      const out = b === this.selected ? 1 : 0;
      const hover = b === this.hovered ? 1 : 0;
      if (b.out === out && b.hover === hover) continue;
      b.out = ease(b.out, out, 6);
      b.hover = ease(b.hover, hover, 14);
      if (Math.abs(b.out - out) < 0.003) b.out = out;
      if (Math.abs(b.hover - hover) < 0.01) b.hover = hover;
      this.setDoor(b);
      // First the door, then the game comes out.
      const o = smooth(Math.max(0, b.out * 1.7 - 0.7));
      b.cover.position.copy(b.home).addScaledVector(b.normal, o * 0.34 + b.hover * 0.035);
      b.cover.scale.setScalar(1 + b.hover * 0.025);
      b.cover.rotation.set(0, (b.normal.x > 0 ? TURN : -TURN) + o * 0.12, 0);
      busy = true;
    }
    if (this.wheel) this.wheel.rotation.z = this.z * 0.55;

    const progress = (this.range.near - this.z) / (this.range.near - this.range.far);
    this.options.onWalk(progress);
    if (this.hovered) {
      const p = this.hovered.home.clone().addScaledVector(this.hovered.normal, 0.1);
      p.y += COVER_H / 2 + 0.1;
      p.project(this.camera);
      this.options.onHover(this.hovered.game, ((p.x + 1) / 2) * this.host.clientWidth, ((1 - p.y) / 2) * this.host.clientHeight);
    } else this.options.onHover(null, 0, 0);
    return busy;
  }

  private lastBox: Box | null = null;
  private inFlight = 0;

  /** Loads covers close to the visitor and lets go of the ones far away. */
  private pictures(now: number) {
    const near = this.boxes.filter((b) => {
      const d = Math.abs(b.home.z - this.camera.position.z);
      b.cover.visible = b.mirror.visible = d < SEE;
      if (d < SEE) b.used = now;
      return d < SEE && !b.texture && !b.loading && !b.failed && b.game.pictures.length > 0;
    });
    near.sort((a, b) => Math.abs(a.home.z - this.z) - Math.abs(b.home.z - this.z));
    for (const b of near.slice(0, Math.max(0, 6 - this.inFlight))) void this.load(b);

    const loaded = this.boxes.filter((b) => b.texture);
    if (loaded.length <= MAX_TEXTURES) return;
    loaded.sort((a, b) => a.used - b.used);
    for (const b of loaded.slice(0, loaded.length - MAX_TEXTURES)) {
      if (b.used === now) break;
      b.texture?.dispose();
      b.texture = null;
      this.showPlaceholder(b);
    }
  }

  private async load(b: Box) {
    b.loading = true;
    this.inFlight++;
    let img: HTMLImageElement | null = null;
    let portrait = true;
    for (const [i, url] of b.game.pictures.entries()) {
      img = await loadImage(url).catch(() => null);
      portrait = i === 0;
      if (img) break;
    }
    b.loading = false;
    this.inFlight--;
    if (this.disposed) return;
    if (!img) b.failed = true;
    else {
      const picture = img;
      // One size for all: the graphics memory stays small and mipmaps work.
      b.texture = canvasTexture(320, 480, (x) => {
        const s = Math.max(320 / picture.naturalWidth, 480 / picture.naturalHeight);
        const [w, h] = [picture.naturalWidth * s, picture.naturalHeight * s];
        x.drawImage(picture, (320 - w) / 2, portrait ? (480 - h) / 2 : 0, w, h);
      });
      b.cover.material.map = b.texture;
      b.cover.material.needsUpdate = true;
    }
    this.wake();
  }

  dispose() {
    this.disposed = true;
    cancelAnimationFrame(this.raf);
    this.cleanup.forEach((f) => f());
    for (const b of this.boxes) {
      b.texture?.dispose();
      b.placeholder?.dispose();
    }
    this.renderer.dispose();
    this.renderer.forceContextLoss();
    this.renderer.domElement.remove();
  }
}

const WALK = ["w", "a", "s", "d", "ArrowUp", "ArrowDown", "ArrowLeft", "ArrowRight", "Shift"];
const smooth = (t: number) => t * t * (3 - 2 * t);
