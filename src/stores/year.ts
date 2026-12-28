import { create } from "zustand";

/** The year in review: which year is open (full screen). */
export const useYear = create<{ year: number | null }>(() => ({ year: null }));

/** In January people look back at the year that just ended. */
export function reviewYear(now = new Date()): number {
  return now.getMonth() === 0 ? now.getFullYear() - 1 : now.getFullYear();
}

/** The home page points to it around New Year. */
export function isReviewSeason(now = new Date()): boolean {
  const m = now.getMonth();
  const d = now.getDate();
  return (m === 11 && d >= 20) || (m === 0 && d <= 10);
}

export const openYear = (year = reviewYear()) => useYear.setState({ year });
export const closeYear = () => useYear.setState({ year: null });
