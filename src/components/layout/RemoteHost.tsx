// Global Remote layer: asks the user to confirm new phones, shows the shutdown
// countdown with "cancel", opens the mirror page when a phone starts sharing, and
// tells the user what a phone did.

import { useEffect, useState } from "react";
import { MonitorUp, Power, Smartphone } from "lucide-react";
import { useT } from "../../i18n";
import { api, onEvent } from "../../lib/api";
import { useNav } from "../../stores/nav";
import { useSettings } from "../../stores/settings";
import { toast } from "../../stores/toast";
import type { PairRequest } from "../../types/api";
import { Button } from "../ui/Button";
import { Modal } from "../ui/Modal";

interface PowerPending {
  action: "shutdown" | "restart" | "cancel";
  seconds?: number;
  device?: string;
}

export function RemoteHost() {
  const t = useT();
  const navigate = useNav((s) => s.navigate);
  const [requests, setRequests] = useState<PairRequest[]>([]);
  const [power, setPower] = useState<{ action: "shutdown" | "restart"; device: string; until: number } | null>(null);
  const [now, setNow] = useState(Date.now());
  const [viewer, setViewer] = useState<string | null>(null);

  useEffect(() => {
    const stops = [
      onEvent<PairRequest>("gv://remote-pair-request", (r) => setRequests((l) => [...l, r])),
      onEvent<PowerPending>("gv://power-pending", (p) => {
        if (p.action === "cancel") setPower(null);
        else setPower({ action: p.action, device: p.device ?? "", until: Date.now() + (p.seconds ?? 30) * 1000 });
      }),
      onEvent<{ state: string }>("gv://mirror", (e) => {
        if (e.state === "live" && useSettings.getState().values.mirrorAutoOpen && useNav.getState().current.page !== "mirror") navigate("mirror");
      }),
      onEvent("gv://mirror-back", () => navigate("mirror")),
      onEvent<{ kind: string; device: string; name?: string }>("gv://remote-action", (a) => {
        if (a.kind === "launchProgram") toast.info(t("remoteHost.launchedProgram", { device: a.device, name: a.name ?? "" }));
        else if (a.kind === "launchGame") toast.info(t("remoteHost.launchedGame", { device: a.device }));
      }),
      onEvent<{ device: string; chars: number }>("gv://remote-clipboard", (c) => toast.info(t("remoteHost.clipboard", { device: c.device, n: c.chars }))),
      onEvent<string>("gv://remote-error", () => toast.warning(t("remoteHost.startFailed"))),
      onEvent<{ state: string; deviceName?: string }>("gv://screen-share", (e) => setViewer(e.state === "live" ? (e.deviceName ?? "?") : null)),
      onEvent<{ kind: string; device: string; force?: boolean }>("gv://remote-action", (a) => {
        if (a.kind === "closeGame") toast.info(t("remoteHost.closedGame", { device: a.device }));
      }),
    ];
    // A phone may already be watching (GAMEVAULT window reopened).
    api.remoteScreenStatus().then((s) => setViewer(s?.deviceName ?? null)).catch(() => undefined);
    return () => stops.forEach((s) => void s.then((f) => f()));
  }, [navigate, t]);

  useEffect(() => {
    if (!power) return;
    const id = setInterval(() => {
      setNow(Date.now());
      if (Date.now() > power.until + 5000) setPower(null);
    }, 500);
    return () => clearInterval(id);
  }, [power]);

  const current = requests[0] ?? null;
  const answer = (allow: boolean) => {
    if (!current) return;
    api.remotePairAnswer(current.requestId, allow).then((ok) => {
      if (!ok) toast.warning(t("remoteHost.requestGone"));
      else if (allow) toast.success(t("remoteHost.paired", { name: current.name }));
    }).catch(toast.error);
    setRequests((l) => l.slice(1));
  };

  const left = power ? Math.max(0, Math.ceil((power.until - now) / 1000)) : 0;

  return (
    <>
      {viewer && (
        <div className="pointer-events-none fixed inset-x-0 bottom-0 z-[190] flex justify-center p-3">
          <div className="pointer-events-auto flex items-center gap-3 rounded-xl border border-accent/50 bg-card px-4 py-2.5 shadow-2xl">
            <span className="size-2 animate-pulse rounded-full bg-danger" />
            <MonitorUp className="size-4 text-accent" />
            <p className="text-sm">{t("remoteHost.screenViewer", { name: viewer })}</p>
            <Button variant="danger" size="sm" onClick={() => api.remoteScreenStop().then(() => setViewer(null)).catch(toast.error)}>
              {t("remoteHost.screenStop")}
            </Button>
          </div>
        </div>
      )}
      {power && (
        <div className="pointer-events-none fixed inset-x-0 top-0 z-[200] flex justify-center p-3">
          <div className="pointer-events-auto flex items-center gap-4 rounded-xl border border-danger/40 bg-card px-5 py-3 shadow-2xl">
            <Power className="size-5 text-danger" />
            <p className="text-sm">
              <span className="font-semibold">{t(power.action === "shutdown" ? "remoteHost.shutdownIn" : "remoteHost.restartIn", { s: left })}</span>
              {power.device && <span className="text-fg-2"> · {t("remoteHost.by", { device: power.device })}</span>}
            </p>
            <Button variant="primary" size="sm" onClick={() => api.remotePowerCancel().then(() => setPower(null)).catch(toast.error)}>
              {t("remoteHost.cancelPower")}
            </Button>
          </div>
        </div>
      )}
      <Modal
        open={current != null}
        onClose={() => answer(false)}
        title={t("remoteHost.pairTitle")}
        width="sm"
        footer={
          <>
            <Button variant="ghost" onClick={() => answer(false)}>
              {t("remoteHost.deny")}
            </Button>
            <Button variant="primary" onClick={() => answer(true)}>
              {t("remoteHost.allow")}
            </Button>
          </>
        }
      >
        {current && (
          <div className="flex items-start gap-3">
            <span className="flex size-10 shrink-0 items-center justify-center rounded-xl bg-accent/15 text-accent">
              <Smartphone className="size-5" />
            </span>
            <div className="text-sm">
              <p className="font-semibold">{current.name}</p>
              <p className="text-xs text-muted">{[current.model, current.ip].filter(Boolean).join(" · ")}</p>
              {current.replaces && (
                <p className="mt-3 rounded-lg border border-accent/30 bg-accent/10 px-3 py-2 text-xs leading-relaxed text-fg">
                  {t("remoteHost.knownPhone", { name: current.replaces })}
                </p>
              )}
              <p className="mt-3 leading-relaxed text-fg-2">{current.replaces ? t("remoteHost.pairTextKnown") : t("remoteHost.pairText")}</p>
            </div>
          </div>
        )}
      </Modal>
    </>
  );
}
