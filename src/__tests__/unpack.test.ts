import { describe, expect, it } from "vitest";
import { newGames } from "../stores/unpack";
import type { GameSummary } from "../types/api";

const g = (id: number, platformId = "steam", isRobloxApp = false) => ({ id, platformId, isRobloxApp }) as GameSummary;

describe("card pack", () => {
  it("holds only games that were not there before, oldest first", () => {
    expect(newGames([g(9), g(3), g(7)], 3)).toMatchObject({ games: [{ id: 7 }, { id: 9 }], upTo: 9 });
    expect(newGames([g(1), g(2)], 2)).toBeNull();
  });
  it("does not count Roblox experiences, but remembers them", () => {
    expect(newGames([g(5, "roblox"), g(4, "roblox", true)], 3)).toMatchObject({ games: [{ id: 4 }], upTo: 5 });
    expect(newGames([g(5, "roblox")], 3)).toEqual({ games: [], upTo: 5 });
  });
});
