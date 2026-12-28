// Remembers how far a list was scrolled – by the game at the top, not by pixels. So the
// place is right even after covers loaded, the card size changed or new games arrived.

import { useCallback, useEffect, useLayoutEffect, useRef, type RefObject } from "react";
import { uiZoom } from "./zoom";

interface Place {
  /** `data-game` of the first visible entry. */
  id: string | null;
  /** Its distance to the upper edge (negative: partly scrolled out). */
  offset: number;
  top: number;
}

const KEY = "gv.scroll";
const places = new Map<string, Place>(read());

function read(): Array<[string, Place]> {
  try {
    const raw: unknown = JSON.parse(localStorage.getItem(KEY) ?? "[]");
    return Array.isArray(raw) ? (raw as Array<[string, Place]>).slice(0, 40) : [];
  } catch {
    return [];
  }
}

function write() {
  try {
    localStorage.setItem(KEY, JSON.stringify([...places].slice(-40)));
  } catch {
    /* then it is only remembered until GAMEVAULT closes */
  }
}

/** The entry at the upper edge. Entries are in reading order, so a binary search is enough. */
export function firstVisible(entries: ArrayLike<{ bottom: number }>, edge: number): number {
  let lo = 0;
  let hi = entries.length;
  while (lo < hi) {
    const mid = (lo + hi) >> 1;
    if (entries[mid]!.bottom > edge) hi = mid;
    else lo = mid + 1;
  }
  return lo;
}

function capture(scroller: HTMLElement, host: HTMLElement): Place {
  const edge = scroller.getBoundingClientRect().top;
  const items = host.querySelectorAll<HTMLElement>("[data-game]");
  // Only the rects a binary search asks for are measured.
  const lazy = new Proxy({ length: items.length } as ArrayLike<{ bottom: number }>, {
    get: (t, k) => (k === "length" ? t.length : items[Number(k)]?.getBoundingClientRect()),
  });
  const el = scroller.scrollTop > 0 ? items[firstVisible(lazy, edge + 1)] : undefined;
  return { id: el?.dataset.game ?? null, offset: el ? (el.getBoundingClientRect().top - edge) / uiZoom() : 0, top: scroller.scrollTop };
}

function restore(scroller: HTMLElement, host: HTMLElement, p: Place | undefined) {
  if (!p) return void scroller.scrollTo({ top: 0 });
  const el = p.id ? host.querySelector<HTMLElement>(`[data-game="${CSS.escape(p.id)}"]`) : null;
  if (!el) return void scroller.scrollTo({ top: p.top });
  scroller.scrollTop += (el.getBoundingClientRect().top - scroller.getBoundingClientRect().top) / uiZoom() - p.offset;
}

/**
 * Cards near the edge only get their real height once they are drawn, so the place is set
 * again for a moment. Ends as soon as the user does something.
 */
function keepPlace(scroller: HTMLElement, host: HTMLElement, place: Place): () => void {
  const inputs = ["wheel", "pointerdown", "keydown"] as const;
  let frames = 0;
  let frame = 0;
  const stop = () => {
    cancelAnimationFrame(frame);
    inputs.forEach((e) => window.removeEventListener(e, stop));
  };
  const again = () => {
    if (!host.isConnected || ++frames > 30) return stop();
    restore(scroller, host, place);
    frame = requestAnimationFrame(again);
  };
  frame = requestAnimationFrame(again);
  inputs.forEach((e) => window.addEventListener(e, stop, { passive: true }));
  return stop;
}

/**
 * Keeps the place of the list inside `host` (which scrolls in the nearest `<main>`).
 * `ready`: the entries are there. `key`: every view has its own place.
 */
export function useScrollMemory(host: RefObject<HTMLElement | null>, key: string, ready: boolean) {
  const current = useRef(key);
  const restored = useRef<string | null>(null);
  const settle = useRef<() => void>(() => undefined);
  const save = useCallback(() => {
    const h = host.current;
    const s = h?.closest("main");
    if (!h || !s || restored.current !== current.current) return;
    places.delete(current.current);
    places.set(current.current, capture(s, h));
  }, [host]);

  // Before another view takes over, the old place is noted.
  if (current.current !== key) {
    save();
    current.current = key;
  }

  useLayoutEffect(() => {
    const h = host.current;
    const s = h?.closest("main");
    if (!h || !s || !ready || restored.current === key) return;
    const place = places.get(key);
    restore(s, h, place);
    restored.current = key;
    settle.current();
    if (place) settle.current = keepPlace(s, h, place);
  }, [host, key, ready]);

  useLayoutEffect(
    () => () => {
      settle.current();
      save();
      write();
    },
    [save],
  );

  useEffect(() => {
    const s = host.current?.closest("main");
    if (!s) return;
    let timer: ReturnType<typeof setTimeout> | undefined;
    const onScroll = () => {
      clearTimeout(timer);
      timer = setTimeout(() => {
        save();
        write();
      }, 500);
    };
    s.addEventListener("scroll", onScroll, { passive: true });
    return () => {
      clearTimeout(timer);
      s.removeEventListener("scroll", onScroll);
    };
  }, [host, save]);
}
