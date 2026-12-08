import { translate } from "../i18n";
import type { Language } from "../types/api";
import { ApiError } from "./api";

/** Converts any error into a short, user-friendly sentence. */
export function errorMessage(e: unknown, lang: Language): string {
  if (e instanceof DemoBlockedError) return translate(lang, "demo.blocked");
  if (!(e instanceof ApiError)) return translate(lang, "errors.generic");
  const p = e.payload;
  if (p.reason) {
    const r = translate(lang, `errors.reasons.${p.reason}`);
    if (r !== `errors.reasons.${p.reason}`) return r;
  }
  const c = translate(lang, `errors.${p.code}`);
  return c !== `errors.${p.code}` ? c : translate(lang, "errors.generic");
}

export class DemoBlockedError extends Error {
  constructor() {
    super("demo mode");
  }
}
