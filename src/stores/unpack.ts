// New games come as a card pack: finds out what joined the library since the last look.

import { create } from "zustand";
import { api } from "../lib/api";
import { isDemo } from "../lib/data";
import type { GameSummary } from "../types/api";
import { useSettings } from "./settings";

/** So many cards lie on the table; the rest is only counted. */
export const PACK_CARDS = 5;

export interface Pack {
  games: GameSummary[];
  /** Highest id inside, remembered once the pack is done. */
  upTo: number;
}

export const useUnpack = create<{ pack: Pack | null; opened: boolean }>(() => ({ pack: null, opened: false }));

/** Roblox experiences come on their own while playing – they are no new games. */
export function newGames(games: GameSummary[], seen: number): Pack | null {
  const fresh = games.filter((g) => g.id > seen).sort((a, b) => a.id - b.id);
  if (!fresh.length) return null;
  const shown = fresh.filter((g) => g.platformId !== "roblox" || g.isRobloxApp);
  return { games: shown, upTo: fresh[fresh.length - 1]!.id };
}

const remember = (id: number) => void useSettings.getState().set("unpackSeen", id).catch(() => undefined);

let timer: ReturnType<typeof setTimeout> | undefined;

/** Several changes in a row (an import) end up in one pack. */
export function checkUnpack(delay = 2500) {
  clearTimeout(timer);
  timer = setTimeout(() => {
    const { loaded, values } = useSettings.getState();
    if (!loaded || isDemo() || !values.setupCompleted || useUnpack.getState().opened) return;
    void api
      .queryGames({ sort: "added", sortDir: "desc" })
      .then((games) => {
        const top = games.reduce((m, g) => Math.max(m, g.id), 0);
        const seen = useSettings.getState().values.unpackSeen;
        // First look ever, or switched off: everything that is there counts as known.
        if (seen == null || !values.unpackGames) {
          if (top !== seen && (seen == null || top > seen)) remember(top);
          return useUnpack.setState({ pack: null });
        }
        const pack = newGames(games, seen);
        if (pack && !pack.games.length) remember(pack.upTo);
        useUnpack.setState({ pack: pack?.games.length ? pack : null });
      })
      .catch(() => undefined);
  }, delay);
}

export const packOpened = () => useUnpack.setState({ opened: true });

export function packDone() {
  const { pack } = useUnpack.getState();
  if (pack) remember(pack.upTo);
  useUnpack.setState({ pack: null, opened: false });
}
