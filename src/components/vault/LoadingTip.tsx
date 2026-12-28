import { useEffect, useMemo, useState } from "react";
import { Lightbulb } from "lucide-react";
import { useT } from "../../i18n";
import { cn } from "../../lib/format";
import { nextTip, TIPS } from "../../lib/tips";
import { useSettings } from "../../stores/settings";

/** A short tip under loading animations; changes every few seconds. */
export function LoadingTip({ className }: { className?: string }) {
  const t = useT();
  const on = useSettings((s) => s.values.loadingTips);
  const own = useSettings((s) => s.values.ownTips);
  // Own tips come first in the draw: with a few of them about every second tip is one.
  const list = useMemo(() => {
    const mine = own.map((text) => ({ text, own: true }));
    const built = TIPS.map((k) => ({ text: t(k), own: false }));
    const times = mine.length ? Math.max(1, Math.round(built.length / mine.length)) : 0;
    return [...built, ...Array.from({ length: times }, () => mine).flat()];
  }, [own, t]);
  const [i, setI] = useState(() => Math.floor(Math.random() * 1000));
  useEffect(() => {
    if (!on) return;
    const timer = setInterval(() => setI((cur) => nextTip(list.length, cur % list.length)), 6000);
    return () => clearInterval(timer);
  }, [on, list.length]);
  if (!on || list.length === 0) return null;
  const tip = list[i % list.length]!;
  return (
    <p key={tip.text} className={cn("gv-fade-in px-8 text-[13.5px]", className)}>
      <Lightbulb className="mr-1.5 inline size-4 -translate-y-px text-warning" />
      {tip.text}
    </p>
  );
}
