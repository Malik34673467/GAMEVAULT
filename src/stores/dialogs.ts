import { create } from "zustand";

type Dialog =
  | { kind: "addGame" }
  | { kind: "editGame"; gameId: number }
  | { kind: "removeGame"; gameId: number; title: string }
  | { kind: "pickCollection"; gameIds: number[] }
  | { kind: "createCollection"; addGameIds?: number[] }
  | { kind: "renameCollection"; id: number; name: string }
  | { kind: "deleteCollection"; id: number; name: string }
  | { kind: "featuredGame" }
  | { kind: "import" }
  | { kind: "pickGame" }
  | { kind: "series"; gameId: number }
  | { kind: "challenge"; gameId?: number | null; challengeId?: number };

interface DialogState {
  dialog: Dialog | null;
  open: (d: Dialog) => void;
  close: () => void;
}

/** Global dialogs, so menus anywhere can open them. Rendered by <DialogHost/>. */
export const useDialogs = create<DialogState>((set) => ({
  dialog: null,
  open: (dialog) => set({ dialog }),
  close: () => set({ dialog: null }),
}));

export const openDialog = (d: Dialog) => useDialogs.getState().open(d);
export type { Dialog };
