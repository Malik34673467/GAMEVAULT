import { create } from "zustand";
import { currentLanguage } from "../i18n";
import { errorMessage } from "../lib/errors";

export type ToastKind = "success" | "error" | "info" | "warning";

export interface Toast {
  id: number;
  kind: ToastKind;
  text: string;
}

interface ToastState {
  toasts: Toast[];
  push: (kind: ToastKind, text: string) => void;
  dismiss: (id: number) => void;
}

let seq = 0;

export const useToasts = create<ToastState>((set, get) => ({
  toasts: [],
  push: (kind, text) => {
    // Do not stack identical messages.
    if (get().toasts.some((t) => t.text === text)) return;
    const id = ++seq;
    set((s) => ({ toasts: [...s.toasts.slice(-3), { id, kind, text }] }));
    setTimeout(() => get().dismiss(id), kind === "warning" ? 12000 : kind === "error" ? 6500 : 3500);
  },
  dismiss: (id) => set((s) => ({ toasts: s.toasts.filter((t) => t.id !== id) })),
}));

export const toast = {
  success: (text: string) => useToasts.getState().push("success", text),
  info: (text: string) => useToasts.getState().push("info", text),
  warning: (text: string) => useToasts.getState().push("warning", text),
  error: (e: unknown) => useToasts.getState().push("error", errorMessage(e, currentLanguage())),
};
