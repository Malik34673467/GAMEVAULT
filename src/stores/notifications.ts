import { create } from "zustand";
import { api } from "../lib/api";
import { data, isDemo } from "../lib/data";
import type { AppNotification } from "../types/api";

interface NotificationState {
  items: AppNotification[];
  reload: () => Promise<void>;
  markAllRead: () => Promise<void>;
  remove: (id: number) => Promise<void>;
  clearAll: () => Promise<void>;
}

export const useNotifications = create<NotificationState>((set) => ({
  items: [],
  reload: async () => {
    try {
      set({ items: await data.notifications() });
    } catch {
      /* the bell simply stays empty; the error is logged by the backend */
    }
  },
  markAllRead: async () => {
    set((s) => ({ items: s.items.map((n) => ({ ...n, isRead: true })) }));
    if (!isDemo()) await api.markNotificationsRead(null);
  },
  remove: async (id) => {
    set((s) => ({ items: s.items.filter((n) => n.id !== id) }));
    if (!isDemo()) await api.clearNotifications(id);
  },
  clearAll: async () => {
    set({ items: [] });
    if (!isDemo()) await api.clearNotifications(null);
  },
}));
