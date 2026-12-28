import { create } from "zustand";
import { currentLanguage, translate } from "../i18n";
import { api, onEvent } from "../lib/api";
import { formatPlaytime } from "../lib/format";
import type { RunningGame, TrackingEvent } from "../types/api";
import { useLibrary } from "./library";
import { beginCredits, checkMilestones, launchPhase, showsLaunch } from "./moments";
import { toast } from "./toast";

const WAIT_FOR_PROCESS_MS = 120_000;

interface TrackingState {
  running: Record<number, RunningGame>;
  /** Games started through a launcher link that GAMEVAULT is waiting for. */
  waiting: Record<number, { title: string; since: number }>;
  init: () => Promise<void>;
  expectStart: (gameId: number, title: string) => void;
}

let started = false;

export const useTracking = create<TrackingState>((set, get) => ({
  running: {},
  waiting: {},
  init: async () => {
    if (started) return;
    started = true;
    try {
      const list = await api.trackingRunning();
      set({ running: Object.fromEntries(list.map((r) => [r.gameId, r])) });
    } catch {
      /* no tracking available (e.g. database problem) – UI simply shows nothing running */
    }
    await onEvent<TrackingEvent>("gv://tracking", (e) => {
      const lang = currentLanguage();
      const title = get().waiting[e.gameId]?.title;
      if (e.running) {
        set((s) => {
          const waiting = { ...s.waiting };
          delete waiting[e.gameId];
          return {
            running: { ...s.running, [e.gameId]: { gameId: e.gameId, sessionId: e.sessionId, startedAtUnix: Math.floor(Date.now() / 1000) } },
            waiting,
          };
        });
        if (showsLaunch(e.gameId)) launchPhase(e.gameId, "running");
        else if (title) toast.success(translate(lang, "game.nowRunning", { title }));
      } else {
        set((s) => {
          const running = { ...s.running };
          delete running[e.gameId];
          return { running };
        });
        const secs = e.durationSecs;
        if (secs != null) {
          void api
            .getGame(e.gameId)
            .then((g) => {
              if (beginCredits(e.sessionId, e.gameId, g.title, secs)) return;
              toast.info(translate(lang, "game.sessionSaved", { title: g.title, duration: formatPlaytime(secs, lang) }));
            })
            .catch(() => undefined);
          checkMilestones(3000);
        }
      }
      useLibrary.getState().bump();
    });
    await onEvent("gv://library-changed", () => useLibrary.getState().bump());
  },
  expectStart: (gameId, title) => {
    set((s) => ({ waiting: { ...s.waiting, [gameId]: { title, since: Date.now() } } }));
    setTimeout(() => {
      set((s) => {
        if (!s.waiting[gameId]) return s;
        const waiting = { ...s.waiting };
        delete waiting[gameId];
        return { waiting };
      });
    }, WAIT_FOR_PROCESS_MS);
  },
}));

export const useIsRunning = (gameId: number) => useTracking((s) => gameId in s.running);
