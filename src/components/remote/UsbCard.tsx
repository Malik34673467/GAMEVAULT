import { useEffect, useState } from "react";
import { Cable } from "lucide-react";
import { useT } from "../../i18n";
import { api } from "../../lib/api";
import { cn } from "../../lib/format";
import { useSettings } from "../../stores/settings";
import { toast } from "../../stores/toast";
import type { UsbStatus } from "../../types/api";
import { Toggle } from "../ui/Form";

/** Phones on the USB cable: GAMEVAULT runs "adb reverse" so the phone reaches the PC without Wi-Fi. */
export function UsbCard({ running }: { running: boolean }) {
  const t = useT();
  const on = useSettings((s) => s.values.remoteUsb);
  const [st, setSt] = useState<UsbStatus | null>(null);

  useEffect(() => {
    if (!running) return;
    let alive = true;
    const load = () =>
      api
        .remoteUsbStatus()
        .then((s) => alive && setSt(s))
        .catch(() => {});
    load();
    const id = window.setInterval(load, 4000);
    return () => {
      alive = false;
      window.clearInterval(id);
    };
  }, [running]);

  const ready = st?.devices.filter((d) => d.reversed) ?? [];
  return (
    <div className="rounded-xl border border-line bg-card p-5">
      <div className="flex items-center gap-3">
        <span
          className={cn(
            "flex size-10 items-center justify-center rounded-xl",
            ready.length
              ? "bg-success/15 text-success"
              : "bg-elevated text-muted",
          )}
        >
          <Cable className="size-5" />
        </span>
        <div className="min-w-0 flex-1">
          <p className="font-semibold">{t("remote.usb.title")}</p>
          <p className="text-xs text-muted">
            {!on
              ? t("remote.usb.off")
              : !running
                ? t("remote.usb.needsRemote")
                : ready.length
                  ? t("remote.usb.ready", {
                      names: ready.map((d) => d.model ?? d.serial).join(", "),
                    })
                  : st?.problem === "unauthorized"
                    ? t("remote.usb.unauthorized")
                    : st && !st.adb
                      ? t("remote.usb.noAdb")
                      : t("remote.usb.waiting")}
          </p>
        </div>
        <Toggle
          label={t("remote.usb.title")}
          checked={on}
          onChange={(v) =>
            useSettings
              .getState()
              .set("remoteUsb", v)
              .then(() => toast.success(t("remote.usb.restart")))
              .catch(toast.error)
          }
        />
      </div>
      <p className="mt-3 text-xs leading-relaxed text-fg-2">
        {t("remote.usb.hint")}
      </p>
      {st?.adb && (
        <p
          className="mt-2 truncate font-mono text-[11px] text-muted"
          data-selectable
        >
          adb: {st.adb}
        </p>
      )}
    </div>
  );
}
