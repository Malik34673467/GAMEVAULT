// In-memory implementation of the library query. Used ONLY for the clearly
// marked demo mode and the browser preview. The desktop app filters in SQL
// (see services/library.rs) – both follow the same rules.

import type { GameDetails, GameQuery, GameSummary, LibraryOverview, NamedItem } from "../types/api";

const DAY = 86_400_000;

export function labelIndex(games: GameDetails[], field: "genres" | "tags"): NamedItem[] {
  const counts = new Map<string, number>();
  for (const g of games) for (const n of g[field]) counts.set(n, (counts.get(n) ?? 0) + 1);
  return [...counts.entries()]
    .sort(([a], [b]) => a.localeCompare(b, undefined, { sensitivity: "base" }))
    .map(([name, gameCount], i) => ({ id: i + 1, name, gameCount }));
}

export function toSummary(g: GameDetails): GameSummary {
  return {
    id: g.id,
    title: g.title,
    platformId: g.platformId,
    isInstalled: g.isInstalled,
    isFavorite: g.isFavorite,
    playtimeSeconds: g.playtimeSeconds,
    lastPlayedAt: g.lastPlayedAt,
    addedAt: g.addedAt,
    coverPath: g.coverPath,
    genres: g.genres,
    completionStatus: g.completionStatus,
    bannerPath: g.bannerPath,
    modsActive: g.modsActive,
    beatMinutes: g.beatMinutes,
  };
}

export function localQuery(games: GameDetails[], q: GameQuery, now = Date.now()): GameSummary[] {
  const genres = labelIndex(games, "genres");
  const tags = labelIndex(games, "tags");
  const nameOf = (list: NamedItem[], id: number) => list.find((x) => x.id === id)?.name.toLowerCase();
  const search = q.search?.trim().toLowerCase();

  let out = games.filter((g) => {
    if (search) {
      const hay = [g.title, g.developer, g.publisher, g.notes, ...g.genres, ...g.tags]
        .filter(Boolean)
        .join("\u001f")
        .toLowerCase();
      if (!hay.includes(search)) return false;
    }
    if (q.installed != null && g.isInstalled !== q.installed) return false;
    if (q.favoritesOnly && !g.isFavorite) return false;
    if (q.recentlyPlayed && !(g.lastPlayedAt && now - Date.parse(g.lastPlayedAt) <= 14 * DAY)) return false;
    if (q.recentlyAdded && now - Date.parse(g.addedAt) > 14 * DAY) return false;
    if (q.platforms?.length && !q.platforms.includes(g.platformId)) return false;
    if (q.statuses?.length && !q.statuses.includes(g.completionStatus)) return false;
    for (const id of q.genreIds ?? []) {
      const n = nameOf(genres, id);
      if (!g.genres.some((x) => x.toLowerCase() === n)) return false;
    }
    for (const id of q.tagIds ?? []) {
      const n = nameOf(tags, id);
      if (!g.tags.some((x) => x.toLowerCase() === n)) return false;
    }
    if (q.collectionId != null && !g.collectionIds.includes(q.collectionId)) return false;
    if (q.minPlaytimeMinutes != null && g.playtimeSeconds < q.minPlaytimeMinutes * 60) return false;
    if (q.maxPlaytimeMinutes != null && g.playtimeSeconds > q.maxPlaytimeMinutes * 60) return false;
    return true;
  });

  const dir = q.sortDir === "desc" ? -1 : 1;
  const byTitle = (a: GameDetails, b: GameDetails) => a.title.toLowerCase().localeCompare(b.title.toLowerCase());
  out = [...out].sort((a, b) => {
    switch (q.sort ?? "title") {
      case "lastPlayed": {
        if (!a.lastPlayedAt && !b.lastPlayedAt) return byTitle(a, b);
        if (!a.lastPlayedAt) return 1;
        if (!b.lastPlayedAt) return -1;
        return dir * a.lastPlayedAt.localeCompare(b.lastPlayedAt) || byTitle(a, b);
      }
      case "playtime":
        return dir * (a.playtimeSeconds - b.playtimeSeconds) || byTitle(a, b);
      case "added":
        return dir * (a.addedAt.localeCompare(b.addedAt) || a.id - b.id);
      case "platform":
        return dir * a.platformId.localeCompare(b.platformId) || byTitle(a, b);
      case "installed":
        return dir * (Number(a.isInstalled) - Number(b.isInstalled)) || byTitle(a, b);
      default:
        return dir * byTitle(a, b);
    }
  });
  if (q.limit) out = out.slice(0, q.limit);
  return out.map(toSummary);
}

export function localOverview(games: GameDetails[], now = Date.now()): LibraryOverview {
  const top = [...games].sort((a, b) => b.playtimeSeconds - a.playtimeSeconds)[0];
  return {
    totalGames: games.length,
    installedGames: games.filter((g) => g.isInstalled).length,
    favoriteGames: games.filter((g) => g.isFavorite).length,
    totalPlaytimeSeconds: games.reduce((s, g) => s + g.playtimeSeconds, 0),
    gamesPlayedThisWeek: games.filter((g) => g.lastPlayedAt && now - Date.parse(g.lastPlayedAt) <= 7 * DAY).length,
    mostPlayed:
      top && top.playtimeSeconds > 0
        ? { gameId: top.id, title: top.title, playtimeSeconds: top.playtimeSeconds }
        : null,
  };
}
