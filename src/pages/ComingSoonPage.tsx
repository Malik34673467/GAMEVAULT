import { Construction } from "lucide-react";
import { useT, type TKey } from "../i18n";
import type { PageName } from "../types/api";

const PLAN: Partial<Record<PageName, { phase: number; text: TKey }>> = {
  statistics: { phase: 5, text: "comingSoon.statistics" },
  achievements: { phase: 6, text: "comingSoon.achievements" },
  gallery: { phase: 6, text: "comingSoon.gallery" },
  mods: { phase: 7, text: "comingSoon.mods" },
  backups: { phase: 7, text: "comingSoon.backups" },
};

/** Honest placeholder for areas of later phases – no fake data, no dead buttons. */
export function ComingSoonPage({ page }: { page: PageName }) {
  const t = useT();
  const plan = PLAN[page];
  return (
    <div className="flex h-full items-center justify-center">
      <div className="max-w-md text-center">
        <div className="mx-auto mb-5 flex size-14 items-center justify-center rounded-2xl border border-line bg-card text-accent">
          <Construction className="size-6" />
        </div>
        <p className="text-xs font-semibold tracking-[0.16em] text-muted uppercase">{t(`nav.${page}` as TKey)}</p>
        <h1 className="mt-2 text-2xl font-bold tracking-tight">{t("comingSoon.title", { phase: plan?.phase ?? "?" })}</h1>
        {plan && <p className="mt-3 text-sm leading-relaxed text-fg-2">{t(plan.text)}</p>}
        <p className="mt-3 text-xs leading-relaxed text-muted">{t("comingSoon.text")}</p>
      </div>
    </div>
  );
}
