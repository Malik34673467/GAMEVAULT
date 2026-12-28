import { useEffect, useLayoutEffect, useRef, useState, type ReactNode } from "react";
import { createPortal } from "react-dom";
import { create } from "zustand";
import { cn } from "../../lib/format";
import { uiZoom } from "../../lib/zoom";

export type MenuItem =
  | { type?: "item"; label: string; icon?: ReactNode; onSelect: () => void; danger?: boolean; disabled?: boolean }
  | { type: "separator" }
  | { type: "label"; label: string };

interface MenuState {
  open: { x: number; y: number; items: MenuItem[] } | null;
  show: (x: number, y: number, items: MenuItem[]) => void;
  close: () => void;
}

/** One global menu host: used for context menus and "more" buttons. */
export const useMenu = create<MenuState>((set) => ({
  open: null,
  show: (x, y, items) => set({ open: { x, y, items } }),
  close: () => set({ open: null }),
}));

export function openMenuAt(el: HTMLElement, items: MenuItem[]) {
  const r = el.getBoundingClientRect();
  useMenu.getState().show(r.left, r.bottom + 6, items);
}

export function MenuHost() {
  const { open, close } = useMenu();
  const ref = useRef<HTMLDivElement>(null);
  const [pos, setPos] = useState<{ x: number; y: number }>({ x: 0, y: 0 });

  // Keep the menu inside the window.
  useLayoutEffect(() => {
    if (!open || !ref.current) return;
    const { width, height } = ref.current.getBoundingClientRect();
    const z = uiZoom();
    setPos({
      x: Math.max(8, Math.min(open.x, window.innerWidth - width - 8)) / z,
      y: (open.y + height > window.innerHeight - 8 ? Math.max(8, open.y - height - 12) : open.y) / z,
    });
    ref.current.querySelector<HTMLButtonElement>("button:not(:disabled)")?.focus();
  }, [open]);

  useEffect(() => {
    if (!open) return;
    const onDown = (e: MouseEvent) => {
      if (!ref.current?.contains(e.target as Node)) close();
    };
    const onKey = (e: KeyboardEvent) => {
      if (e.key === "Escape") close();
      if (e.key === "ArrowDown" || e.key === "ArrowUp") {
        e.preventDefault();
        const buttons = [...(ref.current?.querySelectorAll<HTMLButtonElement>("button:not(:disabled)") ?? [])];
        const i = buttons.indexOf(document.activeElement as HTMLButtonElement);
        const next = buttons[(i + (e.key === "ArrowDown" ? 1 : -1) + buttons.length) % buttons.length];
        next?.focus();
      }
    };
    window.addEventListener("mousedown", onDown, true);
    window.addEventListener("keydown", onKey);
    window.addEventListener("blur", close);
    window.addEventListener("resize", close);
    return () => {
      window.removeEventListener("mousedown", onDown, true);
      window.removeEventListener("keydown", onKey);
      window.removeEventListener("blur", close);
      window.removeEventListener("resize", close);
    };
  }, [open, close]);

  if (!open) return null;
  return createPortal(
    <div
      ref={ref}
      role="menu"
      style={{ left: pos.x, top: pos.y }}
      className="gv-pop-in fixed z-[88] min-w-56 rounded-xl border border-line bg-elevated p-1.5 shadow-gv"
      onContextMenu={(e) => e.preventDefault()}
    >
      {open.items.map((item, i) => {
        if (item.type === "separator") return <div key={i} className="my-1 h-px bg-line" />;
        if (item.type === "label")
          return (
            <div key={i} className="px-2.5 pt-1.5 pb-1 text-[11px] font-semibold tracking-wide text-muted uppercase">
              {item.label}
            </div>
          );
        return (
          <button
            key={i}
            role="menuitem"
            disabled={item.disabled}
            onClick={() => {
              close();
              item.onSelect();
            }}
            className={cn(
              "flex w-full items-center gap-2.5 rounded-lg px-2.5 py-2 text-left text-[13px] outline-none disabled:opacity-40",
              item.danger ? "text-danger hover:bg-danger/12 focus:bg-danger/12" : "text-fg hover:bg-card focus:bg-card",
            )}
          >
            <span className="flex size-4 items-center justify-center text-fg-2 [&>svg]:size-4">{item.icon}</span>
            {item.label}
          </button>
        );
      })}
    </div>,
    document.body,
  );
}
