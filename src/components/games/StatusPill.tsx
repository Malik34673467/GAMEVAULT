import type { MouseEvent } from "react";
import { createElement } from "react";
import { Check } from "lucide-react";
import { currentLanguage, translate, useT } from "../../i18n";
import { actions } from "../../lib/actions";
import { cn } from "../../lib/format";
import { STATUS_COLOR, STATUSES } from "../../lib/status";
import { toast } from "../../stores/toast";
import type { CompletionStatus } from "../../types/api";
import { useMenu, type MenuItem } from "../ui/Menu";

/** Coloured status label (library cards, details page). */
export function StatusPill({ status, className, onClick, title }: {
  status: CompletionStatus;
  className?: string;
  onClick?: (e: MouseEvent<HTMLButtonElement>) => void;
  title?: string;
}) {
  const t = useT();
  const color = STATUS_COLOR[status];
  const body = (
    <>
      <span className="size-1.5 shrink-0 rounded-full" style={{ background: color }} />
      <span className="truncate">{status === "none" ? t("completion.set") : t(`completion.${status}`)}</span>
    </>
  );
  const cls = cn(
    "inline-flex max-w-full items-center gap-1.5 rounded-full px-2 py-0.5 text-[11px] leading-4 font-medium",
    className,
  );
  if (!onClick) {
    return (
      <span className={cls} style={{ background: `${color}26`, color }}>
        {body}
      </span>
    );
  }
  return (
    <button type="button" onClick={onClick} title={title} className={cn(cls, "bg-black/65 text-white backdrop-blur-sm transition hover:bg-black/80")}>
      {body}
    </button>
  );
}

/** Menu to change a game's status (from the status label on a card). */
export function statusMenuItems(gameId: number, current: CompletionStatus): MenuItem[] {
  const dot = (s: CompletionStatus) =>
    s === current
      ? createElement(Check, { className: "size-4", style: { color: STATUS_COLOR[s] } })
      : createElement("span", { className: "mx-[5px] block size-1.5 rounded-full", style: { background: STATUS_COLOR[s] } });
  return [
    { type: "label", label: translate(currentLanguage(), "game.completionStatus") },
    ...STATUSES.map<MenuItem>((s) => ({
      label: translate(currentLanguage(), `completion.${s}`),
      icon: dot(s),
      disabled: s === current,
      onSelect: () => void actions.updatePersonal(gameId, { completionStatus: s }).catch(toast.error),
    })),
  ];
}

export function openStatusMenu(e: MouseEvent, gameId: number, current: CompletionStatus) {
  e.preventDefault();
  e.stopPropagation();
  const r = (e.currentTarget as HTMLElement).getBoundingClientRect();
  useMenu.getState().show(r.left, r.bottom + 4, statusMenuItems(gameId, current));
}
