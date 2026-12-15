import { useState } from "react";
import { Globe, ShieldCheck, Download } from "lucide-react";
import { useT } from "../../i18n";
import { api } from "../../lib/api";
import { cn } from "../../lib/format";
import { toast } from "../../stores/toast";
import { Button } from "../ui/Button";

/**
 * "On the go": with Tailscale the phone reaches the PC over mobile data from anywhere
 * (and at home without Wi-Fi). Tailscale builds an encrypted private network between the
 * two – no port in the router, the PC stays invisible on the internet.
 */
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
      <ol className="mt-3 list-decimal space-y-1 pl-5 text-xs leading-relaxed text-fg-2">
        <li>{t("remote.tailscale.step1")}</li>
        <li>{t("remote.tailscale.step2")}</li>
        <li>{t("remote.tailscale.step3")}</li>
        <li>{t("remote.tailscale.step4")}</li>
      </ol>
      <p className="mt-2 text-[11px] text-muted">{t("remote.tailscale.note")}</p>
    </div>
  );
}
