// Sample content for the clearly marked DEMO MODE.
// All titles are fictional. Nothing here is ever written to the database.

import type { AppNotification, Collection, CompletionStatus, GameDetails, PlatformId } from "../types/api";

const HOUR = 3600;
const DAY_MS = 86_400_000;

interface Seed {
  title: string;
  platform: PlatformId;
  genres: string[];
  hours: number;
  lastPlayedDays: number | null;
  addedDays: number;
  favorite?: boolean;
  installed?: boolean;
  status?: CompletionStatus;
  developer: string;
  year: string;
  tags?: string[];
  collections?: number[];
  description: string;
  mods?: number;
  /** Hours for the main story. */
  beat?: number;
}

const seeds: Seed[] = [
  { title: "Neon Drift", platform: "steam", genres: ["Racing", "Arcade"], hours: 46.5, lastPlayedDays: 0.2, addedDays: 210, favorite: true, status: "playing", developer: "Lumen Works", year: "2024", tags: ["Couch"], collections: [1], description: "Arcade-Rennen durch eine verregnete Neonstadt – driften, boosten, Bestzeiten jagen." },
  { title: "Ashen Crown", platform: "gog", genres: ["RPG", "Open World"], hours: 132, lastPlayedDays: 1.5, addedDays: 400, favorite: true, status: "playing", developer: "Grey Harbor", year: "2023", mods: 6, beat: 140, description: "Ein düsteres Rollenspiel in einem zerfallenen Königreich mit hunderten Nebenquests." },
  { title: "Starfall Outpost", platform: "epic", genres: ["Strategy", "Sci-Fi"], hours: 28, lastPlayedDays: 3, addedDays: 90, status: "backlog", developer: "Orbital Nine", year: "2025", description: "Baue eine Forschungsstation am Rand der Galaxie und halte sie am Leben." },
  { title: "Hollow Pines", platform: "steam", genres: ["Horror", "Adventure"], hours: 11.5, lastPlayedDays: 6, addedDays: 30, developer: "Quiet Lantern", year: "2025", tags: ["Story"], beat: 18, description: "Ein Psycho-Horror-Abenteuer in einer Kleinstadt, in der das Licht dein einziger Verbündeter ist." },
  { title: "Iron Tide", platform: "ea", genres: ["Shooter"], hours: 74, lastPlayedDays: 9, addedDays: 300, installed: false, developer: "Bastion Interactive", year: "2022", tags: ["Multiplayer"], collections: [1], description: "Taktischer Mehrspieler-Shooter auf Hafenkarten mit zerstörbarer Umgebung." },
  { title: "Pixel Kingdoms", platform: "manual", genres: ["Strategy", "Pixel Art"], hours: 19, lastPlayedDays: 20, addedDays: 160, favorite: true, status: "completed", developer: "Tiny Forge", year: "2021", description: "Gemütliche Königreich-Aufbausimulation im Pixel-Look." },
  { title: "Frostbound", platform: "ubisoft", genres: ["Survival", "Open World"], hours: 0, lastPlayedDays: null, addedDays: 2, status: "backlog", developer: "Northlight Studio", year: "2026", collections: [2], description: "Überlebe einen endlosen Winter mit deiner Crew in einem gefrorenen Tal." },
  { title: "Circuit Breakers", platform: "battlenet", genres: ["Action", "Co-op"], hours: 55, lastPlayedDays: 12, addedDays: 500, developer: "Voltage Games", year: "2020", tags: ["Multiplayer", "Couch"], collections: [1], description: "Vier-Spieler-Koop-Action gegen eine außer Kontrolle geratene Fabrik-KI." },
  { title: "Wildroot", platform: "xbox", genres: ["Adventure", "Platformer"], hours: 8, lastPlayedDays: 45, addedDays: 60, installed: false, status: "abandoned", developer: "Mossy Stone", year: "2024", description: "Ein Jump'n'Run durch einen lebendigen Wald voller Geheimnisse." },
  { title: "Echoes of Vael", platform: "steam", genres: ["RPG", "Story"], hours: 0, lastPlayedDays: null, addedDays: 5, developer: "Silver Quill", year: "2026", collections: [2], description: "Ein erzählerisches Rollenspiel über Erinnerungen, die nicht dir gehören." },
  { title: "Midnight Garage", platform: "emulator", genres: ["Racing", "Simulation"], hours: 23, lastPlayedDays: 2.5, addedDays: 120, developer: "Retro Lane", year: "2019", description: "Tuning-Simulation: Restauriere Klassiker in deiner Garage nach Feierabend." },
  { title: "Skyline Rally", platform: "epic", genres: ["Racing"], hours: 4, lastPlayedDays: 30, addedDays: 75, developer: "Summit Speed", year: "2023", description: "Rallye über Bergpässe mit dynamischem Wetter." },
];

let cache: GameDetails[] | null = null;

export function demoGames(now = Date.now()): GameDetails[] {
  if (cache) return cache;
  const iso = (daysAgo: number) => new Date(now - daysAgo * DAY_MS).toISOString();
  cache = seeds.map((s, i) => {
    const id = -(i + 1); // negative ids can never collide with real records
    const installed = s.installed ?? true;
    return {
      id,
      title: s.title,
      platformId: s.platform,
      isInstalled: installed,
      isFavorite: s.favorite ?? false,
      playtimeSeconds: Math.round(s.hours * HOUR),
      lastPlayedAt: s.lastPlayedDays == null ? null : iso(s.lastPlayedDays),
      addedAt: iso(s.addedDays),
      coverPath: null,
      genres: [...s.genres].sort(),
      completionStatus: s.status ?? "none",
      description: s.description,
      developer: s.developer,
      publisher: s.developer,
      releaseDate: s.year,
      installPath: installed ? `D:\\Games\\${s.title.replace(/[^A-Za-z]/g, "")}` : null,
      sizeBytes: installed ? (8 + ((i * 7) % 60)) * 1024 ** 3 : null,
      launch: null,
      launchUri: null,
      tags: s.tags ?? [],
      rating: s.favorite ? 9 : null,
      notes: null,
      backgroundPath: null,
      logoPath: null,
      trackingEnabled: true,
      processNames: [],
      collectionIds: (s.collections ?? []).map((c) => -c),
      sessionCount: Math.round(s.hours * 0.8),
      updatedAt: iso(s.addedDays),
      bannerPath: null,
      trackedSeconds: Math.round(s.hours * HOUR),
      externalPlaytimeSeconds: null,
      externalLastPlayedAt: null,
      platformGameId: null,
      modsActive: s.mods ?? 0,
      beatMinutes: s.beat ? s.beat * 60 : null,
    };
  });
  return cache;
}

export function demoCollections(): Collection[] {
  const games = demoGames();
  const count = (id: number) => games.filter((g) => g.collectionIds.includes(id)).length;
  return [
    { id: -1, name: "Koop & Couch", sortOrder: 0, gameCount: count(-1), coverGameId: null, coverPath: null },
    { id: -2, name: "Backlog 2026", sortOrder: 1, gameCount: count(-2), coverGameId: null, coverPath: null },
  ];
}

export function demoNotifications(): AppNotification[] {
  return [...demoGames()]
    .sort((a, b) => b.addedAt.localeCompare(a.addedAt))
    .slice(0, 4)
    .map((g, i) => ({
      id: -(i + 1),
      kind: "game_added",
      params: { gameId: g.id, title: g.title },
      isRead: i > 0,
      createdAt: g.addedAt,
    }));
}
