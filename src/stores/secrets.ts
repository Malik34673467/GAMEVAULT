// Hidden extras. Where they are is not written in any menu – only how many were found.

import { create } from "zustand";
import { currentLanguage, translate } from "../i18n";
import { useSettings } from "./settings";
import { toast } from "./toast";
import { useTracking } from "./tracking";

export const SECRETS = ["cracker", "disco", "credits", "rain", "owl", "globe", "gravity", "cat", "crt", "gold"] as const;
export type Secret = (typeof SECRETS)[number];

export const useSecrets = create<{ active: Secret | null }>(() => ({ active: null }));

export const closeSecret = () => useSecrets.setState({ active: null });

/** These only happen by themselves and cannot be started from the list. */
export const NOT_FROM_LIST: readonly Secret[] = ["owl", "gold"];
/** They move a lot: not while a game needs the PC. */
const BUSY: readonly Secret[] = ["globe", "gravity", "cat", "crt"];

/** Starts an extra. The first time it counts as found. */
export function openSecret(id: Secret) {
  if (BUSY.includes(id) && Object.keys(useTracking.getState().running).length > 0) return;
  useSecrets.setState({ active: id });
  countSecret(id);
}

export function countSecret(id: Secret) {
  const { values, set } = useSettings.getState();
  if (values.secretsFound.includes(id)) return;
  const found = [...values.secretsFound.filter((x) => (SECRETS as readonly string[]).includes(x)), id];
  void set("secretsFound", found).catch(() => undefined);
  toast.success(translate(currentLanguage(), "secrets.found", { n: found.length, total: SECRETS.length }));
}

/** ↑ ↑ ↓ ↓ ← → ← → B A – returns how far the row of keys is after this one. */
const CODE = ["ArrowUp", "ArrowUp", "ArrowDown", "ArrowDown", "ArrowLeft", "ArrowRight", "ArrowLeft", "ArrowRight", "b", "a"];
export function codeStep(at: number, key: string): number {
  const k = key.length === 1 ? key.toLowerCase() : key;
  if (k === CODE[at]) return at + 1;
  // A third "up" still leaves the first two in place.
  if (k === "ArrowUp") return at === 2 ? 2 : 1;
  return 0;
}
export const CODE_LENGTH = CODE.length;

/** Counts quick clicks on the same spot. */
export function clickCounter(needed: number, done: () => void, within = 900) {
  let n = 0;
  let last = 0;
  return () => {
    const now = Date.now();
    n = now - last < within ? n + 1 : 1;
    last = now;
    if (n < needed) return;
    n = 0;
    done();
  };
}

/** Words for the search field. */
const WORDS: Partial<Record<Secret, string[]>> = {
  rain: ["regen", "es regnet", "rain", "let it rain"],
  gravity: ["schwerkraft", "gravity"],
  crt: ["1985"],
};
export function secretWord(query: string): Secret | null {
  const q = query.trim().toLowerCase();
  return SECRETS.find((s) => WORDS[s]?.includes(q)) ?? null;
}

/**
 * Notices when the window is shaken: at least five changes of direction within 1.6 seconds,
 * each after a real movement. Moving a window normally has one or two.
 */
export class ShakeMeter {
  private turns: number[] = [];
  private edge = 0;
  private last: number | null = null;
  private dir = 0;

  push(x: number, now: number): boolean {
    if (this.last == null || now - (this.turns[this.turns.length - 1] ?? now) > 4000) this.turns = [];
    const prev = this.last ?? x;
    this.last = x;
    const d = Math.sign(x - prev);
    if (d === 0 || d === this.dir) return false;
    // Direction changed: does the way since the last change count?
    const way = Math.abs(prev - this.edge);
    this.edge = prev;
    const first = this.dir === 0;
    this.dir = d;
    if (first || way < 70) return false;
    this.turns = [...this.turns.filter((t) => now - t < 1600), now];
    if (this.turns.length < 5) return false;
    this.turns = [];
    return true;
  }
}

export const isFriday13 = (d: Date) => d.getDay() === 5 && d.getDate() === 13;

/** Covers that were turned to gold – until the next start. */
export const useGold = create<{ ids: ReadonlySet<number> }>(() => ({ ids: new Set() }));
export function gild(id: number) {
  useGold.setState((s) => ({ ids: new Set(s.ids).add(id) }));
  countSecret("gold");
}
