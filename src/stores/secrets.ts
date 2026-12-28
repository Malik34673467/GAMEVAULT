// Hidden extras. Where they are is not written in any menu – only how many were found.

import { create } from "zustand";
import { currentLanguage, translate } from "../i18n";
import { useSettings } from "./settings";
import { toast } from "./toast";

export const SECRETS = ["cracker", "disco", "credits", "rain", "owl"] as const;
export type Secret = (typeof SECRETS)[number];

export const useSecrets = create<{ active: Secret | null }>(() => ({ active: null }));

export const closeSecret = () => useSecrets.setState({ active: null });

/** Starts an extra. The first time it counts as found. */
export function openSecret(id: Secret) {
  useSecrets.setState({ active: id });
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
export function secretWord(query: string): Secret | null {
  return ["regen", "es regnet", "rain", "let it rain"].includes(query.trim().toLowerCase()) ? "rain" : null;
}
