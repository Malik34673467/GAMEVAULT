import { useEffect, useMemo, useRef, useState } from "react";
import { History, Layers, Search, X } from "lucide-react";
import { useT } from "../../i18n";
import { data } from "../../lib/data";
import { cn } from "../../lib/format";
import { useLibrary } from "../../stores/library";
import { useNav } from "../../stores/nav";
import { openSecret, secretWord } from "../../stores/secrets";
import { useSettings } from "../../stores/settings";
import type { GameSummary } from "../../types/api";
import { GameCover } from "../games/GameCover";

type Result =
  | { kind: "game"; game: GameSummary }
  | { kind: "collection"; id: number; name: string }
  | { kind: "history"; term: string }
  | { kind: "all" };

/** Top bar search: games and collections, keyboard navigable, Ctrl+K. */
export function GlobalSearch() {
  const t = useT();
  const input = useRef<HTMLInputElement>(null);
  const box = useRef<HTMLDivElement>(null);
  const [query, setQuery] = useState("");
  const [open, setOpen] = useState(false);
  const [games, setGames] = useState<GameSummary[]>([]);
  const [active, setActive] = useState(0);
  const collections = useLibrary((s) => s.collections);
  const history = useSettings((s) => s.values.searchHistory);
  const setSetting = useSettings((s) => s.set);
  const demo = useSettings((s) => s.values.demoMode);
  const version = useLibrary((s) => s.version);

  // Ctrl+K / Ctrl+F focuses the search – only while GAMEVAULT has focus.
  useEffect(() => {
    const onKey = (e: KeyboardEvent) => {
      if ((e.ctrlKey || e.metaKey) && (e.key === "k" || e.key === "K")) {
        e.preventDefault();
        input.current?.focus();
        input.current?.select();
      }
    };
    window.addEventListener("keydown", onKey);
    return () => window.removeEventListener("keydown", onKey);
  }, []);

  // Debounced search.
  useEffect(() => {
    const q = query.trim();
    if (!q) {
      setGames([]);
      return;
    }
    const timer = setTimeout(() => {
      data.queryGames({ search: q, limit: 6, sort: "title" }).then(setGames).catch(() => setGames([]));
    }, 150);
    return () => clearTimeout(timer);
  }, [query, demo, version]);

  useEffect(() => {
    const onDown = (e: MouseEvent) => {
      if (!box.current?.contains(e.target as Node)) setOpen(false);
    };
    window.addEventListener("mousedown", onDown);
    return () => window.removeEventListener("mousedown", onDown);
  }, []);

  const results: Result[] = useMemo(() => {
    const q = query.trim().toLowerCase();
    if (!q) return history.map((term) => ({ kind: "history", term }) as const);
    const cols = collections
      .filter((c) => c.name.toLowerCase().includes(q))
      .slice(0, 3)
      .map((c) => ({ kind: "collection", id: c.id, name: c.name }) as const);
    return [...games.map((game) => ({ kind: "game", game }) as const), ...cols, { kind: "all" } as const];
  }, [query, games, collections, history]);

  useEffect(() => setActive(0), [results.length, query]);

  const remember = (term: string) => {
    const tr = term.trim();
    if (!tr) return;
    const next = [tr, ...history.filter((h) => h.toLowerCase() !== tr.toLowerCase())].slice(0, 8);
    void setSetting("searchHistory", next).catch(() => undefined);
  };

  const choose = (r: Result) => {
    const nav = useNav.getState();
    const lib = useLibrary.getState();
    switch (r.kind) {
      case "game":
        remember(query);
        nav.navigate("game", r.game.id);
        break;
      case "collection":
        remember(query);
        lib.setView({ kind: "collection", id: r.id });
        nav.navigate("library");
        break;
      case "history":
        setQuery(r.term);
        return;
      case "all":
        remember(query);
        lib.setFilters({ search: query.trim() });
        nav.navigate("library");
        break;
    }
    setOpen(false);
    setQuery("");
    input.current?.blur();
  };

  const onKeyDown = (e: React.KeyboardEvent) => {
    if (e.key === "ArrowDown") {
      e.preventDefault();
      setOpen(true);
      setActive((a) => Math.min(a + 1, results.length - 1));
    } else if (e.key === "ArrowUp") {
      e.preventDefault();
      setActive((a) => Math.max(a - 1, 0));
    } else if (e.key === "Enter") {
      const secret = secretWord(query);
      if (secret) {
        setOpen(false);
        setQuery("");
        input.current?.blur();
        return openSecret(secret);
      }
      const r = results[active];
      if (r) choose(r);
    } else if (e.key === "Escape") {
      if (query) setQuery("");
      else {
        setOpen(false);
        input.current?.blur();
      }
    }
  };

  const showPanel = open && (query.trim() !== "" || history.length > 0);

  return (
    <div ref={box} data-tour="search" className="relative w-full max-w-[460px]">
      <Search className="pointer-events-none absolute top-1/2 left-3 size-4 -translate-y-1/2 text-muted" />
      <input
        ref={input}
        value={query}
        onChange={(e) => {
          setQuery(e.target.value);
          setOpen(true);
        }}
        onFocus={() => setOpen(true)}
        onKeyDown={onKeyDown}
        placeholder={t("search.placeholder")}
        aria-label={t("search.placeholder")}
        role="combobox"
        aria-expanded={showPanel}
        aria-controls="gv-search-results"
        spellCheck={false}
        className="h-9 w-full rounded-lg border border-line bg-bg-2 pr-16 pl-9 text-sm placeholder:text-muted hover:border-line-strong focus:border-accent focus:outline-none"
      />
      {query ? (
        <button
          type="button"
          onClick={() => setQuery("")}
          aria-label={t("search.clear")}
          className="absolute top-1/2 right-2.5 -translate-y-1/2 text-muted hover:text-fg"
        >
          <X className="size-4" />
        </button>
      ) : (
        <kbd className="pointer-events-none absolute top-1/2 right-2.5 -translate-y-1/2 rounded border border-line px-1.5 py-px text-[10px] text-muted">
          {t("search.shortcut")}
        </kbd>
      )}

      {showPanel && (
        <div
          id="gv-search-results"
          role="listbox"
          className="gv-pop-in absolute top-11 right-0 left-0 z-40 overflow-hidden rounded-xl border border-line bg-elevated p-1.5 shadow-gv"
        >
          {!query.trim() && (
            <div className="flex items-center justify-between px-2.5 pt-1 pb-1.5">
              <span className="text-[11px] font-semibold tracking-wide text-muted uppercase">{t("search.history")}</span>
              <button
                type="button"
                onClick={() => setSetting("searchHistory", []).catch(() => undefined)}
                className="text-[11px] text-muted hover:text-fg"
              >
                {t("search.clearHistory")}
              </button>
            </div>
          )}
          {query.trim() && games.length === 0 && (
            <p className="px-3 py-3 text-[13px] text-muted">{t("search.noResults", { query: query.trim() })}</p>
          )}
          {results.map((r, i) => (
            <button
              key={r.kind === "game" ? `g${r.game.id}` : r.kind === "collection" ? `c${r.id}` : r.kind === "history" ? `h${r.term}` : "all"}
              type="button"
              role="option"
              aria-selected={i === active}
              onMouseEnter={() => setActive(i)}
              onClick={() => choose(r)}
              className={cn(
                "flex w-full items-center gap-3 rounded-lg px-2.5 py-2 text-left text-[13px]",
                i === active ? "bg-card" : "",
                r.kind === "all" && "mt-1 border-t border-line pt-2.5 text-accent-2",
              )}
            >
              {r.kind === "game" && (
                <>
                  <div className="w-7 shrink-0">
                    <GameCover title={r.game.title} path={r.game.coverPath} banner={r.game.bannerPath} rounded="rounded" showTitle={false} className="text-[6px]" />
                  </div>
                  <span className="truncate font-medium">{r.game.title}</span>
                  <span className="ml-auto shrink-0 text-xs text-muted">{t(`platforms.${r.game.platformId}`)}</span>
                </>
              )}
              {r.kind === "collection" && (
                <>
                  <Layers className="size-4 text-muted" />
                  <span className="truncate">{r.name}</span>
                  <span className="ml-auto text-xs text-muted">{t("search.collections")}</span>
                </>
              )}
              {r.kind === "history" && (
                <>
                  <History className="size-4 text-muted" />
                  <span className="truncate">{r.term}</span>
                </>
              )}
              {r.kind === "all" && t("search.showAll")}
            </button>
          ))}
        </div>
      )}
    </div>
  );
}
