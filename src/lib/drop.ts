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

/**
 * Like {@link useFileDrop}, but for several targets on the page: elements with
 * `data-drop="<id>"`. Returns whether files are held over the window and over which target.
 */
export function useDropTargets(onDrop: (id: string, paths: string[]) => void, enabled = true): { dragging: boolean; target: string | null } {
  const [state, setState] = useState<{ dragging: boolean; target: string | null }>({ dragging: false, target: null });
  const handler = useRef(onDrop);
  handler.current = onDrop;

  useEffect(() => {
    if (!enabled || !hasBackend) return;
    let unlisten: (() => void) | undefined;
    let gone = false;
    const none = { dragging: false, target: null };
    const show = (target: string | null) => setState((s) => (s.dragging && s.target === target ? s : { dragging: true, target }));
    void import("@tauri-apps/api/webview").then(({ getCurrentWebview }) =>
      getCurrentWebview()
        .onDragDropEvent((e) => {
          const p = e.payload;
          if (p.type === "leave") return setState(none);
          // Windows counts real pixels.
          const at = dropTarget(p.position.x / devicePixelRatio, p.position.y / devicePixelRatio);
          if (p.type !== "drop") return show(at);
          setState(none);
          if (at && p.paths.length) handler.current(at, p.paths);
        })
        .then((u) => {
          if (gone) u();
          else unlisten = u;
        }),
    );
    return () => {
      gone = true;
      unlisten?.();
      setState(none);
    };
  }, [enabled]);

  return state;
}

export function dropTarget(x: number, y: number): string | null {
  return document.elementFromPoint(x, y)?.closest<HTMLElement>("[data-drop]")?.dataset.drop ?? null;
}
