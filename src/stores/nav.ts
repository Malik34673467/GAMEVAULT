import { create } from "zustand";
import type { PageName, PageState } from "../types/api";
import { useSettings } from "./settings";

interface NavState {
  current: PageState;
  history: PageState[];
  navigate: (page: PageName, gameId?: number | null) => void;
  back: () => void;
  /** Restore without touching history (startup). */
  restore: (state: PageState) => void;
}

let persistTimer: ReturnType<typeof setTimeout> | undefined;
function persist(state: PageState) {
  clearTimeout(persistTimer);
  persistTimer = setTimeout(() => {
    void useSettings.getState().set("lastPage", state).catch(() => undefined);
  }, 400);
}

const same = (a: PageState, b: PageState) => a.page === b.page && (a.gameId ?? null) === (b.gameId ?? null);

export const useNav = create<NavState>((set, get) => ({
  current: { page: "home" },
  history: [],
  navigate: (page, gameId = null) => {
    const next: PageState = page === "game" ? { page, gameId } : { page };
    const { current, history } = get();
    if (same(current, next)) return;
    set({ current: next, history: [...history.slice(-30), current] });
    persist(next);
  },
  back: () => {
    const { history } = get();
    const prev = history[history.length - 1];
    if (!prev) return;
    set({ current: prev, history: history.slice(0, -1) });
    persist(prev);
  },
  restore: (state) => set({ current: state, history: [] }),
}));
