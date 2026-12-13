import { useEffect, useRef, type ReactNode } from "react";
import { createPortal } from "react-dom";
import { X } from "lucide-react";
import { useT } from "../../i18n";
import { cn } from "../../lib/format";
import { Button, IconButton } from "./Button";
import { useSlotImage } from "../../lib/look";

interface ModalProps {
  open: boolean;
  onClose: () => void;
  title: string;
  children: ReactNode;
  footer?: ReactNode;
  width?: "sm" | "md" | "lg";
}

export function Modal({ open, onClose, title, children, footer, width = "md" }: ModalProps) {
  const t = useT();
  const panel = useRef<HTMLDivElement>(null);
  const picture = useSlotImage("dialogs", 80);

  useEffect(() => {
    if (!open) return;
    const previouslyFocused = document.activeElement as HTMLElement | null;
    const onKey = (e: KeyboardEvent) => {
      if (e.key === "Escape") {
        e.stopPropagation();
        onClose();
      }
    };
    window.addEventListener("keydown", onKey, true);
    // Focus the first input (or the panel) for keyboard users.
    requestAnimationFrame(() => {
      const first = panel.current?.querySelector<HTMLElement>("input, textarea, select, button[data-autofocus]");
      (first ?? panel.current)?.focus();
    });
    return () => {
      window.removeEventListener("keydown", onKey, true);
      previouslyFocused?.focus?.();
    };
  }, [open, onClose]);

  if (!open) return null;
  return createPortal(
    <div className="gv-fade-in fixed inset-0 z-[85] flex items-center justify-center bg-[var(--gv-overlay)] p-6 backdrop-blur-[2px]" onMouseDown={onClose}>
      <div
        ref={panel}
        role="dialog"
        aria-modal="true"
        aria-label={title}
        tabIndex={-1}
        onMouseDown={(e) => e.stopPropagation()}
        style={picture}
        className={cn(
          "gv-pop-in flex max-h-full w-full flex-col rounded-2xl border border-line bg-card shadow-gv outline-none",
          width === "sm" && "max-w-md",
          width === "md" && "max-w-xl",
          width === "lg" && "max-w-3xl",
        )}
      >
        <div className="flex items-center justify-between border-b border-line px-6 py-4">
          <h2 className="text-[17px] font-semibold">{title}</h2>
          <IconButton label={t("common.close")} size="sm" onClick={onClose}>
            <X className="size-4" />
          </IconButton>
        </div>
        <div className="min-h-0 flex-1 overflow-y-auto px-6 py-5">{children}</div>
        {footer && <div className="flex items-center justify-end gap-2 border-t border-line px-6 py-4">{footer}</div>}
      </div>
    </div>,
    document.body,
  );
}

export function ConfirmDialog(props: {
  open: boolean;
  title: string;
  text: string;
  confirmLabel: string;
  danger?: boolean;
  busy?: boolean;
  onConfirm: () => void;
  onClose: () => void;
}) {
  const t = useT();
  return (
    <Modal
      open={props.open}
      onClose={props.onClose}
      title={props.title}
      width="sm"
      footer={
        <>
          <Button variant="ghost" onClick={props.onClose}>
            {t("common.cancel")}
          </Button>
          <Button variant={props.danger ? "danger" : "primary"} loading={props.busy} onClick={props.onConfirm} data-autofocus>
            {props.confirmLabel}
          </Button>
        </>
      }
    >
      <p className="text-sm leading-relaxed text-fg-2">{props.text}</p>
    </Modal>
  );
}

/** Single text input dialog (create / rename collection). */
export function PromptDialog(props: {
  open: boolean;
  title: string;
  label: string;
  initial?: string;
  confirmLabel: string;
  error?: string | null;
  busy?: boolean;
  onConfirm: (value: string) => void;
  onClose: () => void;
}) {
  const t = useT();
  const input = useRef<HTMLInputElement>(null);
  const submit = () => props.onConfirm(input.current?.value ?? "");
  return (
    <Modal
      open={props.open}
      onClose={props.onClose}
      title={props.title}
      width="sm"
      footer={
        <>
          <Button variant="ghost" onClick={props.onClose}>
            {t("common.cancel")}
          </Button>
          <Button variant="primary" loading={props.busy} onClick={submit}>
            {props.confirmLabel}
          </Button>
        </>
      }
    >
      <form onSubmit={(e) => { e.preventDefault(); submit(); }}>
        <span className="mb-1.5 block text-[13px] font-medium text-fg-2">{props.label}</span>
        <input
          ref={input}
          defaultValue={props.initial}
          maxLength={60}
          className={cn(
            "h-9 w-full rounded-lg border bg-bg-2 px-3 text-sm focus:border-accent focus:outline-none",
            props.error ? "border-danger" : "border-line",
          )}
        />
        {props.error && <span className="mt-1.5 block text-xs text-danger">{props.error}</span>}
      </form>
    </Modal>
  );
}
