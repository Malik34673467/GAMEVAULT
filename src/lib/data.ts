// Read access to library data, switching between the real backend and the
// clearly marked demo data. Writes are blocked while demo mode is active.

import { api } from "./api";
import { demoCollections, demoGames, demoNotifications } from "./demo";
import { DemoBlockedError } from "./errors";
import { labelIndex, localOverview, localQuery } from "./localQuery";
import { useSettings } from "../stores/settings";
import type { GameQuery } from "../types/api";

export const isDemo = () => useSettings.getState().values.demoMode;

export function guardDemo(): void {
  if (isDemo()) throw new DemoBlockedError();
}

export const data = {
  queryGames: (q: GameQuery) => (isDemo() ? Promise.resolve(localQuery(demoGames(), q)) : api.queryGames(q)),
  overview: () => (isDemo() ? Promise.resolve(localOverview(demoGames())) : api.overview()),
  getGame: async (id: number) => {
    if (!isDemo()) return api.getGame(id);
    const g = demoGames().find((x) => x.id === id);
    if (!g) throw new DemoBlockedError();
    return g;
  },
  genres: () => (isDemo() ? Promise.resolve(labelIndex(demoGames(), "genres")) : api.genres()),
  tags: () => (isDemo() ? Promise.resolve(labelIndex(demoGames(), "tags")) : api.tags()),
  collections: () => (isDemo() ? Promise.resolve(demoCollections()) : api.collections()),
  notifications: () => (isDemo() ? Promise.resolve(demoNotifications()) : api.notifications()),
};
