// Files dragged in from Windows Explorer. Tauri delivers real paths (the browser
// drop event does not), so this listens to the webview's drag & drop events.

import { useEffect, useRef, useState } from "react";
import { hasBackend } from "./api";

/** Calls `onDrop(paths)` when files are dropped on the window; `dragging` is true while hovering. */
export function useFileDrop(onDrop: (paths: string[]) => void, enabled = true): boolean {
  const [dragging, setDragging] = useState(false);
  const handler = useRef(onDrop);
  handler.current = onDrop;

  useEffect(() => {
    if (!enabled || !hasBackend) return;
    let unlisten: (() => void) | undefined;
    let gone = false;
    void import("@tauri-apps/api/webview").then(({ getCurrentWebview }) =>
      getCurrentWebview()
        .onDragDropEvent((e) => {
          const p = e.payload;
          if (p.type === "enter" || p.type === "over") setDragging(true);
          else if (p.type === "leave") setDragging(false);
          else if (p.type === "drop") {
            setDragging(false);
            if (p.paths.length) handler.current(p.paths);
          }
        })
        .then((u) => {
          if (gone) u();
          else unlisten = u;
        }),
    );
    return () => {
      gone = true;
      unlisten?.();
      setDragging(false);
    };
  }, [enabled]);

  return dragging;
}
