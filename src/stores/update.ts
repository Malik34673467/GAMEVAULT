import { create } from "zustand";
import { api, onEvent } from "../lib/api";
import type { UpdateInfo, UpdateProgress, UpdateStatus } from "../types/api";
import { toast } from "./toast";

interface UpdateState {
  status: UpdateStatus | null;
  available: UpdateInfo | null;
  checking: boolean;
  /** Last check result: "upToDate" | "available" | error */
  lastResult: "upToDate" | "available" | null;
  error: unknown;
  progress: UpdateProgress | null;
  installing: boolean;
  /** Version of an update GAMEVAULT installs by itself. */
  installingVersion: string | null;
  dismissed: boolean;
  loadStatus: () => Promise<void>;
  check: (silent?: boolean) => Promise<void>;
  install: () => Promise<void>;
  dismiss: () => void;
}

export const useUpdate = create<UpdateState>((set, get) => ({
  status: null,
  available: null,
  checking: false,
  lastResult: null,
  error: null,
  progress: null,
  installing: false,
  installingVersion: null,
  dismissed: false,
  loadStatus: async () => {
    try {
      set({ status: await api.updateStatus() });
    } catch {
      set({ status: null });
    }
  },
  check: async (silent = false) => {
    if (get().checking) return;
    set({ checking: true, error: null });
    try {
      const info = await api.updateCheck();
      set({ available: info, lastResult: info ? "available" : "upToDate", dismissed: false });
    } catch (error) {
      // Silent startup checks never bother the user (e.g. offline).
      if (!silent) set({ error });
    } finally {
      set({ checking: false });
    }
  },
  install: async () => {
    set({ installing: true, error: null, progress: { downloaded: 0, total: null } });
    const stop = await onEvent<UpdateProgress>("gv://update-progress", (p) => set({ progress: p }));
    try {
      await api.updateInstall(); // GAMEVAULT restarts when this succeeds
    } catch (error) {
      set({ error, installing: false, progress: null });
      toast.error(error);
    } finally {
      stop();
    }
  },
  dismiss: () => set({ dismissed: true }),
}));
