// The introduction. It starts by itself only on a brand-new installation and can be
// started again any time (Settings → Animations & tips).

import { create } from "zustand";
import type { PageName } from "../types/api";
import { useSettings } from "./settings";

export interface TourStep {
  id: "welcome" | "library" | "import" | "search" | "mods" | "backups" | "remote" | "look" | "done";
  /** Page that is open during this step. */
  page?: PageName;
  /** `data-tour` of the highlighted element; without one the text stands in the middle. */
  target?: string;
}

export const TOUR: TourStep[] = [
  { id: "welcome", page: "home" },
  { id: "library", page: "library", target: "nav-library" },
  { id: "import", page: "library", target: "import" },
  { id: "search", target: "search" },
  { id: "mods", page: "mods", target: "nav-mods" },
  { id: "backups", page: "backups", target: "nav-backups" },
  { id: "remote", page: "remote", target: "nav-remote" },
  { id: "look", page: "settings", target: "nav-settings" },
  { id: "done", page: "home" },
];

export const useTour = create<{ step: number | null }>(() => ({ step: null }));

export const startTour = () => useTour.setState({ step: 0 });

export function endTour() {
  useTour.setState({ step: null });
  if (useSettings.getState().values.tourState !== "done") void useSettings.getState().set("tourState", "done").catch(() => undefined);
}

/** One step on or back; after the last one the tour is over. */
export function moveTour(delta: 1 | -1) {
  const { step } = useTour.getState();
  if (step == null) return;
  const next = step + delta;
  if (next >= TOUR.length) return endTour();
  useTour.setState({ step: Math.max(0, next) });
}
