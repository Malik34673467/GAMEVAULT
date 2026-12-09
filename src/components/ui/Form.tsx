import { forwardRef, type InputHTMLAttributes, type ReactNode, type SelectHTMLAttributes, type TextareaHTMLAttributes } from "react";
import { ChevronDown } from "lucide-react";
import { cn } from "../../lib/format";

const control =
  "rounded-lg border border-line bg-bg-2 px-3 text-sm text-fg placeholder:text-muted transition-colors hover:border-line-strong focus:border-accent focus:outline-none disabled:opacity-50";

export function Field(props: { label: string; hint?: string; error?: string | null; optional?: string; children: ReactNode; className?: string }) {
  return (
    <label className={cn("block", props.className)}>
      <span className="mb-1.5 flex items-baseline gap-2 text-[13px] font-medium text-fg-2">
        {props.label}
        {props.optional && <span className="text-[11px] font-normal text-muted">{props.optional}</span>}
      </span>
      {props.children}
      {props.error ? (
        <span className="mt-1.5 block text-xs text-danger">{props.error}</span>
      ) : props.hint ? (
        <span className="mt-1.5 block text-xs text-muted">{props.hint}</span>
      ) : null}
    </label>
  );
}

export const TextInput = forwardRef<HTMLInputElement, InputHTMLAttributes<HTMLInputElement> & { invalid?: boolean }>(
  function TextInput({ className, invalid, ...rest }, ref) {
    // Full width unless the caller sets its own width (w-56, min-w-… keeps full width).
    const ownWidth = /(^|\s)w-/.test(className ?? "");
    return <input ref={ref} className={cn(control, "h-9", !ownWidth && "w-full", invalid && "border-danger", className)} {...rest} />;
  },
);

export const TextArea = forwardRef<HTMLTextAreaElement, TextareaHTMLAttributes<HTMLTextAreaElement>>(function TextArea(
  { className, ...rest },
  ref,
) {
  return <textarea ref={ref} className={cn(control, "w-full min-h-24 resize-y py-2 leading-relaxed", className)} {...rest} />;
});

export function Select({ className, children, ...rest }: SelectHTMLAttributes<HTMLSelectElement>) {
  return (
    <div className={cn("relative", className)}>
      <select className={cn(control, "h-9 w-full cursor-pointer appearance-none pr-8")} {...rest}>
        {children}
      </select>
      <ChevronDown className="pointer-events-none absolute top-1/2 right-2.5 size-4 -translate-y-1/2 text-muted" />
    </div>
  );
}

export function Toggle(props: { checked: boolean; onChange: (v: boolean) => void; label: string; disabled?: boolean }) {
  return (
    <button
      type="button"
      role="switch"
      aria-checked={props.checked}
      aria-label={props.label}
      disabled={props.disabled}
      onClick={() => props.onChange(!props.checked)}
      className={cn(
        "relative inline-flex h-6 w-11 shrink-0 items-center rounded-full border transition-colors duration-200 disabled:opacity-50",
        props.checked ? "border-accent bg-accent" : "border-line-strong bg-elevated",
      )}
    >
      <span
        className={cn(
          "inline-block size-4.5 rounded-full bg-white shadow transition-transform duration-200",
          props.checked ? "translate-x-[22px]" : "translate-x-[3px]",
        )}
      />
    </button>
  );
}

/** Small segmented control, e.g. grid/list or theme selection. */
export function Segmented<T extends string>(props: {
  value: T;
  onChange: (v: T) => void;
  options: Array<{ value: T; label: string; icon?: ReactNode }>;
  iconOnly?: boolean;
  label: string;
}) {
  return (
    <div role="radiogroup" aria-label={props.label} className="inline-flex rounded-lg border border-line bg-bg-2 p-0.5">
      {props.options.map((o) => (
        <button
          key={o.value}
          type="button"
          role="radio"
          aria-checked={props.value === o.value}
          title={o.label}
          aria-label={o.label}
          onClick={() => props.onChange(o.value)}
          className={cn(
            "inline-flex h-8 items-center gap-1.5 rounded-md px-2.5 text-[13px] font-medium transition-colors",
            props.value === o.value ? "bg-elevated text-fg shadow-sm" : "text-muted hover:text-fg",
          )}
        >
          {o.icon}
          {!props.iconOnly && o.label}
        </button>
      ))}
    </div>
  );
}
