// Can anybody see the window? Videos and falling snow rest while they cannot.

import { create } from "zustand";
import { hasBackend, onEvent } from "../lib/api";
import { useTracking } from "./tracking";

export const useWindowState = create<{ visible: boolean }>(() => ({ visible: !document.hidden }));

const set = (visible: boolean) => useWindowState.setState({ visible });

void onEvent<boolean>("gv://window-visible", set).catch(() => undefined);
// Started with Windows: the window may not be there yet.
if (hasBackend) {
  void import("@tauri-apps/api/window")
    .then((m) => m.getCurrentWindow().isVisible())
    .then(set)
    .catch(() => undefined);
}
document.addEventListener("visibilitychange", () => set(!document.hidden));

/** Moving decoration may run: the window is visible and no game needs the graphics card. */
export function useMayMove(): boolean {
  const visible = useWindowState((s) => s.visible);
  const playing = useTracking((s) => Object.keys(s.running).length > 0);
  return visible && !playing;
}
