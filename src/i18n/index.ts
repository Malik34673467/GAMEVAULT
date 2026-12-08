import { useCallback } from "react";
import de from "./de";
import en from "./en";
import { useSettings } from "../stores/settings";
import type { Language } from "../types/api";

/** Same shape as the German dictionary, every leaf a string. */
type DeepStrings<T> = { [K in keyof T]: T[K] extends string ? string : DeepStrings<T[K]> };
export type Translations = DeepStrings<typeof de>;

/** All dot-separated keys, e.g. "library.sort.title". */
type Leaves<T, P extends string = ""> = {
  [K in keyof T & string]: T[K] extends string ? `${P}${K}` : Leaves<T[K], `${P}${K}.`>;
}[keyof T & string];
export type TKey = Leaves<Translations>;

export type TParams = Record<string, string | number>;

const dictionaries: Record<Language, Translations> = { de, en };

export function detectLanguage(): Language {
  const nav = typeof navigator !== "undefined" ? navigator.language : "en";
  return nav.toLowerCase().startsWith("de") ? "de" : "en";
}

function lookup(dict: Translations, key: string): string | undefined {
  let node: unknown = dict;
  for (const part of key.split(".")) {
    if (node && typeof node === "object" && part in node) {
      node = (node as Record<string, unknown>)[part];
    } else {
      return undefined;
    }
  }
  return typeof node === "string" ? node : undefined;
}

export function translate(lang: Language, key: TKey | string, params?: TParams): string {
  const text = lookup(dictionaries[lang], key) ?? lookup(dictionaries.en, key) ?? key;
  if (!params) return text;
  return text.replace(/\{(\w+)\}/g, (m, name: string) => (name in params ? String(params[name]) : m));
}

export function currentLanguage(): Language {
  return useSettings.getState().values.language ?? detectLanguage();
}

/** Translation hook. Re-renders when the language changes. */
export function useT() {
  const lang = useSettings((s) => s.values.language) ?? detectLanguage();
  return useCallback((key: TKey, params?: TParams) => translate(lang, key, params), [lang]);
}

export function useLanguage(): Language {
  return useSettings((s) => s.values.language) ?? detectLanguage();
}

/** Lists every key of a dictionary – used by the completeness test. */
export function allKeys(obj: object, prefix = ""): string[] {
  return Object.entries(obj).flatMap(([k, v]) =>
    typeof v === "string" ? [`${prefix}${k}`] : allKeys(v as object, `${prefix}${k}.`),
  );
}

export { dictionaries };
