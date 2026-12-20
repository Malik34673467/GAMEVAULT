// Game statuses: order, colours and labels in one place (library cards, filter,
// details page, context menu).
import type { CompletionStatus } from "../types/api";

/** Display order (from "not started" to "done"). */
export const STATUSES: CompletionStatus[] = ["none", "backlog", "playing", "unfinished", "completed", "endless", "abandoned"];

/** Dot / text colour per status (kept readable on light, dark and AMOLED). */
export const STATUS_COLOR: Record<CompletionStatus, string> = {
  none: "#8a8f98",
  backlog: "#4ea8ff",
  playing: "#3ddc97",
  unfinished: "#ffb547",
  completed: "#a78bfa",
  endless: "#2dd4bf",
  abandoned: "#ff6b6b",
};
