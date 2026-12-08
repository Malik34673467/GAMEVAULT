import type { ReactNode } from "react";
import { AlertTriangle, CheckCircle2, Info, X, XCircle } from "lucide-react";
import { useToasts } from "../../stores/toast";
import { cn } from "../../lib/format";

export function EmptyState(props: { icon: ReactNode; title: string; text?: string; action?: ReactNode; compact?: boolean }) {
  return (
    <div className={cn("flex flex-col items-center justify-center text-center", props.compact ? "py-8" : "py-20")}>
      <div className="mb-4 flex size-14 items-center justify-center rounded-2xl border border-line bg-card text-accent [&>svg]:size-6">
        {props.icon}
      </div>
      <h3 className="text-[15px] font-semibold">{props.title}</h3>
      {props.text && <p className="mt-1.5 max-w-md text-sm leading-relaxed text-fg-2">{props.text}</p>}
      {props.action && <div className="mt-5">{props.action}</div>}
    </div>
  );
}

export function Skeleton({ className }: { className?: string }) {
  return <div className={cn("gv-skeleton rounded-lg", className)} />;
}

export function Badge(props: { children: ReactNode; tone?: "neutral" | "accent" | "success" | "warning"; className?: string }) {
  const tones = {
    neutral: "border-line bg-elevated text-fg-2",
    accent: "border-accent/30 bg-accent/12 text-accent-2",
    success: "border-success/30 bg-success/10 text-success",
    warning: "border-warning/30 bg-warning/10 text-warning",
  };
  return (
    <span
      className={cn(
        "inline-flex items-center gap-1 rounded-md border px-2 py-0.5 text-[11px] font-medium whitespace-nowrap",
        tones[props.tone ?? "neutral"],
        props.className,
      )}
    >
      {props.children}
    </span>
  );
}

export function Toasts() {
  const { toasts, dismiss } = useToasts();
  return (
    <div className="pointer-events-none fixed right-5 bottom-5 z-[90] flex w-96 flex-col gap-2" aria-live="polite">
      {toasts.map((t) => (
        <div
          key={t.id}
          role={t.kind === "error" || t.kind === "warning" ? "alert" : "status"}
          className="gv-toast-in pointer-events-auto flex items-start gap-3 rounded-xl border border-line bg-elevated px-4 py-3 shadow-gv"
        >
          {t.kind === "success" && <CheckCircle2 className="mt-0.5 size-4.5 shrink-0 text-success" />}
          {t.kind === "error" && <XCircle className="mt-0.5 size-4.5 shrink-0 text-danger" />}
          {t.kind === "info" && <Info className="mt-0.5 size-4.5 shrink-0 text-info" />}
          {t.kind === "warning" && <AlertTriangle className="mt-0.5 size-4.5 shrink-0 text-warning" />}
          <p className="flex-1 text-[13px] leading-snug">{t.text}</p>
          <button onClick={() => dismiss(t.id)} className="text-muted hover:text-fg" aria-label="×">
            <X className="size-4" />
          </button>
        </div>
      ))}
    </div>
  );
}

export function SectionHeader(props: { title: string; action?: ReactNode }) {
  return (
    <div className="mb-3.5 flex items-center justify-between">
      <h2 className="text-[17px] font-semibold tracking-tight">{props.title}</h2>
      {props.action}
    </div>
  );
}
