// Plays the vault door again (Settings → Animations & tips).

import { create } from "zustand";

export const useIntro = create<{ again: boolean }>(() => ({ again: false }));

export const playIntro = () => useIntro.setState({ again: true });
export const introPlayed = () => useIntro.setState({ again: false });
