import { describe, expect, it } from "vitest";
import { demoGames } from "../lib/demo";
import { labelIndex, localOverview, localQuery } from "../lib/localQuery";

const games = demoGames(Date.parse("2026-12-08T12:00:00Z"));
const now = Date.parse("2026-12-08T12:00:00Z");
const titles = (q: Parameters<typeof localQuery>[1]) => localQuery(games, q, now).map((g) => g.title);

describe("library filtering (demo / preview)", () => {
  it("sorts by title by default", () => {
    const t = titles({});
    expect(t).toEqual([...t].sort((a, b) => a.toLowerCase().localeCompare(b.toLowerCase())));
    expect(t).toHaveLength(12);
  });

  it("combines filters", () => {
    const racing = labelIndex(games, "genres").find((g) => g.name === "Racing")!;
    expect(titles({ genreIds: [racing.id], installed: true })).toEqual(["Midnight Garage", "Neon Drift", "Skyline Rally"]);
    expect(titles({ favoritesOnly: true, platforms: ["gog"] })).toEqual(["Ashen Crown"]);
    expect(titles({ maxPlaytimeMinutes: 0 })).toEqual(["Echoes of Vael", "Frostbound"]);
  });

  it("searches title, developer, genres", () => {
    expect(titles({ search: "lumen" })).toEqual(["Neon Drift"]);
    expect(titles({ search: "HORROR" })).toEqual(["Hollow Pines"]);
    expect(titles({ search: "does-not-exist" })).toEqual([]);
  });

  it("sorts by playtime descending and limits", () => {
    expect(titles({ sort: "playtime", sortDir: "desc", limit: 2 })).toEqual(["Ashen Crown", "Iron Tide"]);
  });

  it("puts never-played games last when sorting by last played", () => {
    const t = titles({ sort: "lastPlayed", sortDir: "desc" });
    expect(t[0]).toBe("Neon Drift");
    expect(t.slice(-2).sort()).toEqual(["Echoes of Vael", "Frostbound"]);
  });

  it("computes an overview from the same data", () => {
    const o = localOverview(games, now);
    expect(o.totalGames).toBe(12);
    expect(o.mostPlayed?.title).toBe("Ashen Crown");
    expect(o.installedGames).toBe(10);
  });
});
