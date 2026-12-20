import { useState } from "react";
import { CheckCircle2, ChevronDown, Download, Globe, ShieldCheck } from "lucide-react";
import { useT, type TKey } from "../../i18n";
import { api } from "../../lib/api";
import { cn } from "../../lib/format";
import { toast } from "../../stores/toast";
import { Button } from "../ui/Button";

/**
 * "On the go": with Tailscale the phone reaches the PC over mobile data from anywhere
 * (and at home without Wi-Fi). Tailscale builds an encrypted private network between the
 * two – no port in the router, the PC stays invisible on the internet.
 */
const STEPS = [1, 2, 3, 4, 5, 6, 7] as const;
const HELP = [1, 2, 3, 4, 5, 6] as const;

export function TailscaleCard({ running, ip }: { running: boolean; ip: string | null }) {
  const t = useT();
  const [busy, setBusy] = useState(false);
  const firewall = () => {
    setBusy(true);
    api
      .remoteTailscale("firewall")
      .then(() => toast.success(t("remote.tailscale.firewallDone")))
      .catch(() => toast.warning(t("remote.tailscale.firewallFailed")))
      .finally(() => setBusy(false));
  };
  return (
    <div className="rounded-xl border border-line bg-card p-5">
      <div className="flex items-center gap-3">
        <span className={cn("flex size-10 items-center justify-center rounded-xl", ip ? "bg-success/15 text-success" : "bg-elevated text-muted")}>
          <Globe className="size-5" />
        </span>
        <div className="min-w-0 flex-1">
          <p className="font-semibold">{t("remote.tailscale.title")}</p>
          <p className="text-xs text-muted">
            {!running ? t("remote.usb.needsRemote") : ip ? t("remote.tailscale.on", { ip }) : t("remote.tailscale.off")}
          </p>
        </div>
        {ip ? (
          <Button icon={<ShieldCheck className="size-4" />} disabled={busy} onClick={firewall}>
            {t("remote.tailscale.firewall")}
          </Button>
        ) : (
          <Button icon={<Download className="size-4" />} onClick={() => api.remoteTailscale("download").catch(toast.error)}>
            {t("remote.tailscale.download")}
          </Button>
        )}
      </div>
      <ol className="mt-4 space-y-2.5">
        {STEPS.map((n) => {
          const done = !!ip && (n === 1 || n === 2 || n === 4);
          return (
            <li key={n} className="flex gap-3">
              <span
                className={cn(
                  "mt-px flex size-5 shrink-0 items-center justify-center rounded-full text-[11px] font-semibold",
                  done ? "bg-success/15 text-success" : "bg-elevated text-fg-2",
                )}
              >
                {done ? <CheckCircle2 className="size-3.5" /> : n}
              </span>
              <div className="min-w-0">
                <p className="text-[12.5px] font-medium">{t(`remote.tailscale.s${n}t` as TKey)}</p>
                <p className="text-xs leading-relaxed text-fg-2">{t(`remote.tailscale.s${n}d` as TKey)}</p>
              </div>
            </li>
          );
        })}
      </ol>
      <details className="group mt-4 rounded-lg border border-line bg-elevated/40 px-3 py-2">
        <summary className="flex cursor-pointer list-none items-center gap-2 text-xs font-medium">
          <ChevronDown className="size-3.5 transition-transform group-open:rotate-180" />
          {t("remote.tailscale.helpTitle")}
        </summary>
        <ul className="mt-2 space-y-1.5 pb-1 text-xs leading-relaxed text-fg-2">
          {HELP.map((n) => (
            <li key={n}>
              <span className="font-medium text-fg">{t(`remote.tailscale.h${n}t` as TKey)}</span> {t(`remote.tailscale.h${n}d` as TKey)}
            </li>
          ))}
        </ul>
      </details>
      <p className="mt-3 text-[11px] text-muted">{t("remote.tailscale.note")}</p>
    </div>
  );
}
