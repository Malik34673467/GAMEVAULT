import { useT, type TKey } from "../../i18n";
import { cn } from "../../lib/format";
import type { PlatformId } from "../../types/api";

/** Short platform labels and colors (neutral tones, readable in both themes). */
const STYLE: Record<PlatformId, { short: string; color: string }> = {
  steam: { short: "STEAM", color: "#66c0f4" },
  epic: { short: "EPIC", color: "#c8c8c8" },
  ubisoft: { short: "UBI", color: "#4f8bff" },
  ea: { short: "EA", color: "#ff5d5d" },
  gog: { short: "GOG", color: "#b46cff" },
  xbox: { short: "XBOX", color: "#3fb950" },
  battlenet: { short: "B.NET", color: "#38b6ff" },
  roblox: { short: "RBX", color: "#e2231a" },
  emulator: { short: "EMU", color: "#e3b341" },
  manual: { short: "EXE", color: "#9aa0aa" },
};

export function platformColor(p: PlatformId): string {
  return STYLE[p]?.color ?? "#9aa0aa";
}

export function PlatformBadge({ platform, className }: { platform: PlatformId; className?: string }) {
  const t = useT();
  const s = STYLE[platform] ?? STYLE.manual;
  return (
    <span
      title={t(`platforms.${platform}` as TKey)}
      className={cn("inline-flex h-5 w-12 shrink-0 items-center justify-center rounded border text-[9.5px] font-bold tracking-wide", className)}
      style={{ color: s.color, borderColor: `${s.color}55`, background: `${s.color}14` }}
    >
      {s.short}
    </span>
  );
}
