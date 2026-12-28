// Special moments: the start animation of a game, the credits after playing and
// milestones. Only the state – the pictures are in components/moments.

import { create } from "zustand";
import { data, isDemo } from "../lib/data";
import { api } from "../lib/api";
import { motionReduced } from "../lib/vault";
import type { GameDetails, GameSummary, Milestone } from "../types/api";
import { useSettings } from "./settings";

export type LaunchPhase = "starting" | "waiting" | "running";

export interface Launch {
  id: number;
  title: string;
  since: number;
  phase: LaunchPhase;
  /** Cover and background; there a moment later. */
  game: GameDetails | null;
  leaving: boolean;
}

export interface Credits {
  sessionId: number;
  gameId: number;
  title: string;
}

/** Shorter rounds only get the small message. */
export const CREDITS_MIN_SECS = 120;
/** The overlay never flashes up only for a blink … */
const LAUNCH_MIN_MS = 2400;
/** … and does not block GAMEVAULT if a launcher takes its time. */
const LAUNCH_MAX_MS = 12_000;
/** "Have fun!" stays readable for a moment. */
const RUNNING_MS = 1100;
export const LAUNCH_OUT_MS = 480;

interface MomentsState {
  launch: Launch | null;
  credits: Credits | null;
  milestones: Milestone[];
}

export const useMoments = create<MomentsState>(() => ({ launch: null, credits: null, milestones: [] }));

// ----- Start animation -----------------------------------------------------------------------

let timer: ReturnType<typeof setTimeout> | undefined;
let waiters: Array<() => void> = [];

const patchLaunch = (id: number, patch: Partial<Launch>) =>
  useMoments.setState((s) => (s.launch?.id === id ? { launch: { ...s.launch, ...patch } } : s));

/** Shows the big cover. False: switched off – the caller shows its messages instead. */
export function beginLaunch(game: Pick<GameSummary, "id" | "title">): boolean {
  if (!useSettings.getState().values.launchAnimation || motionReduced()) return false;
  clearTimeout(timer);
  useMoments.setState({ credits: null, launch: { id: game.id, title: game.title, since: Date.now(), phase: "starting", game: null, leaving: false } });
  void data
    .getGame(game.id)
    .then((g) => patchLaunch(g.id, { game: g }))
    .catch(() => undefined);
  timer = setTimeout(() => endLaunch(game.id), LAUNCH_MAX_MS);
  return true;
}

export function launchPhase(id: number, phase: LaunchPhase) {
  const l = useMoments.getState().launch;
  if (l?.id !== id || l.leaving || l.phase === "running") return;
  patchLaunch(id, { phase });
  if (phase !== "running") return;
  clearTimeout(timer);
  timer = setTimeout(() => endLaunch(id), Math.max(RUNNING_MS, l.since + LAUNCH_MIN_MS - Date.now()));
}

export function endLaunch(id: number, now = false) {
  const l = useMoments.getState().launch;
  if (l?.id !== id) return;
  clearTimeout(timer);
  const finish = () => {
    useMoments.setState((s) => (s.launch?.id === id ? { launch: null } : s));
    const list = waiters;
    waiters = [];
    list.forEach((f) => f());
  };
  if (now) return finish();
  if (l.leaving) return;
  patchLaunch(id, { leaving: true });
  timer = setTimeout(finish, LAUNCH_OUT_MS);
}

/** Resolves as soon as the start animation is gone. */
export const launchGone = () => (useMoments.getState().launch ? new Promise<void>((r) => waiters.push(r)) : Promise.resolve());

/** True while the start animation of this game is on screen. */
export const showsLaunch = (id: number) => useMoments.getState().launch?.id === id;

// ----- After playing ----------------------------------------------------------------------------

/** False: too short or switched off – the caller shows a small message. */
export function beginCredits(sessionId: number, gameId: number, title: string, seconds: number): boolean {
  if (!useSettings.getState().values.sessionCredits || isDemo() || seconds < CREDITS_MIN_SECS) return false;
  useMoments.setState({ credits: { sessionId, gameId, title } });
  return true;
}

export const closeCredits = () => useMoments.setState({ credits: null });

// ----- Milestones ---------------------------------------------------------------------------------

let checking: ReturnType<typeof setTimeout> | undefined;

/** Looks for new milestones; several calls in a row count as one. */
export function checkMilestones(delay = 1500) {
  clearTimeout(checking);
  checking = setTimeout(() => {
    if (isDemo()) return;
    void api
      .milestones()
      .then((list) => {
        if (useSettings.getState().values.milestones) return useMoments.setState({ milestones: list });
        // Switched off: they are noted, but do not all come up later.
        list.forEach((m) => void api.milestoneSeen(m.game.id, m.kind).catch(() => undefined));
      })
      .catch(() => undefined);
  }, delay);
}

export function milestoneDone(m: Milestone) {
  useMoments.setState((s) => ({ milestones: s.milestones.filter((x) => !(x.game.id === m.game.id && x.kind === m.kind)) }));
  void api.milestoneSeen(m.game.id, m.kind).catch(() => undefined);
}
