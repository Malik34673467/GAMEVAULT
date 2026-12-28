import { create } from "zustand";
import { useNav } from "./nav";

/** Which game the Mods page shows (set when it is opened from a game). */
export const useModsPage = create<{ gameId: number | null }>(() => ({ gameId: null }));

export function openMods(gameId: number) {
  useModsPage.setState({ gameId });
  useNav.getState().navigate("mods");
}
