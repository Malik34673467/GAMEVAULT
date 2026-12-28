// Building blocks of the settings page. Rows hide themselves when they do not match the search.

import { createContext, useContext, type ReactNode } from "react";
import { X } from "lucide-react";
import { useT } from "../../i18n";
import { cn } from "../../lib/format";
import { useSettings } from "../../stores/settings";
import { toast } from "../../stores/toast";
import type { SettingKey, Settings } from "../../types/api";

/** The search text; rows that do not match it hide themselves. */
export const SearchCtx = createContext<{ query: string; all: boolean }>({ query: "", all: true });

export function matches(q: string, ...texts: Array<string | undefined>) {
  const needle = q.trim().toLowerCase();
  return !needle || texts.some((t) => t?.toLowerCase().includes(needle));
}

export function Section({ title, children, hint }: { title: string; hint?: string; children: ReactNode }) {
  return (
    // Hidden automatically when the search leaves no row in it.
    <section className="rounded-xl border border-line bg-card [&:not(:has([data-row]))]:hidden">
      <div className="border-b border-line px-6 py-4">
        <h2 className="text-[15px] font-semibold">{title}</h2>
        {hint && <p className="mt-0.5 text-xs text-muted">{hint}</p>}
      </div>
      <div className="divide-y divide-line/70 px-6">{children}</div>
    </section>
  );
}

export function Row({ label, hint, children }: { label: string; hint?: string; children: ReactNode }) {
  const { query, all } = useContext(SearchCtx);
  if (!all && !matches(query, label, hint)) return null;
  return (
    <div data-row className="flex items-center justify-between gap-8 py-4">
      <div className="min-w-0">
        <p className="text-sm font-medium">{label}</p>
        {hint && <p className="mt-0.5 text-xs leading-relaxed text-muted">{hint}</p>}
      </div>
      <div className="shrink-0">{children}</div>
    </div>
  );
}

/** A row whose control sits below the text (lists, inputs). */
export function Block({ label, hint, children, keywords }: { label: string; hint?: string; children: ReactNode; keywords?: string }) {
  const { query, all } = useContext(SearchCtx);
  if (!all && !matches(query, label, hint, keywords)) return null;
  return (
    <div data-row className="py-4">
      <p className="text-sm font-medium">{label}</p>
      {hint && <p className="mt-0.5 text-xs leading-relaxed text-muted">{hint}</p>}
      <div className="mt-3">{children}</div>
    </div>
  );
}

/** Plain text that only shows when no search is active. */
export function Note({ children, className }: { children: ReactNode; className?: string }) {
  const { query } = useContext(SearchCtx);
  if (query.trim()) return null;
  return (
    <div data-row className={cn("py-4 text-xs leading-relaxed text-muted", className)}>
      {children}
    </div>
  );
}

export function useSet() {
  const setSetting = useSettings((s) => s.set);
  return <K extends SettingKey>(key: K, value: Settings[K]) => {
    setSetting(key, value).catch(toast.error);
  };
}

export function ChipList(props: { items: string[]; onRemove: (v: string) => void; mono?: boolean }) {
  const t = useT();
  return (
    <>
      {props.items.map((p) => (
        <span key={p} className={cn("inline-flex max-w-full items-center gap-1 rounded-lg border border-line bg-elevated py-0.5 pr-1 pl-2.5 text-xs", props.mono && "font-mono")}>
          <span className="truncate">{p}</span>
          <button type="button" aria-label={`${t("common.remove")}: ${p}`} onClick={() => props.onRemove(p)} className="rounded p-0.5 text-muted hover:text-fg">
            <X className="size-3" />
          </button>
        </span>
      ))}
    </>
  );
}
