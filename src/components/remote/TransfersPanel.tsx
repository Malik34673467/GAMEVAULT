import { useEffect, useState } from "react";
import { ArrowDownToLine, ArrowUpFromLine, FolderOpen, X } from "lucide-react";
import { useLanguage, useT } from "../../i18n";
import { api, onEvent } from "../../lib/api";
import { cn, formatBytes, formatRelative } from "../../lib/format";
import { toast } from "../../stores/toast";
import type { RemoteDevice, RemoteTransfer } from "../../types/api";
import { Button } from "../ui/Button";

/** Files between PC and phones: what came in, what went out, and the two folders. */
export function TransfersPanel({ devices }: { devices: RemoteDevice[] }) {
  const t = useT();
  const lang = useLanguage();
  const [list, setList] = useState<RemoteTransfer[]>([]);

  useEffect(() => {
    const load = () => api.remoteTransfers().then(setList).catch(() => setList([]));
    void load();
    const stop = onEvent("gv://transfers-changed", () => void load());
    // Chunks arrive without events – refresh while something runs.
    const id = setInterval(() => void load(), 2000);
    return () => {
      clearInterval(id);
      void stop.then((f) => f());
    };
  }, []);

  const name = (id: string) => devices.find((d) => d.id === id)?.name ?? t("remote.files.unknownDevice");
  const shown = list.filter((x) => x.state !== "cancelled").slice(0, 12);

  return (
    <section>
      <div className="mb-3 flex flex-wrap items-center justify-between gap-2">
        <h2 className="text-[17px] font-semibold">{t("remote.files.title")}</h2>
        <div className="flex gap-2">
          <Button size="sm" variant="ghost" icon={<FolderOpen className="size-3.5" />} onClick={() => api.remoteOpenFolder("inbox").catch(toast.error)}>
            {t("remote.files.inbox")}
          </Button>
          <Button size="sm" variant="ghost" icon={<FolderOpen className="size-3.5" />} onClick={() => api.remoteOpenFolder("share").catch(toast.error)}>
            {t("remote.files.share")}
          </Button>
        </div>
      </div>
      <p className="mb-3 text-xs text-muted">{t("remote.files.hint")}</p>
      {shown.length === 0 ? (
        <p className="rounded-xl border border-dashed border-line px-4 py-6 text-center text-sm text-muted">{t("remote.files.none")}</p>
      ) : (
        <ul className="divide-y divide-line/60 rounded-xl border border-line bg-card">
          {shown.map((x) => {
            const pct = x.size > 0 ? Math.min(100, Math.round((x.done / x.size) * 100)) : 0;
            const Icon = x.direction === "up" ? ArrowDownToLine : ArrowUpFromLine;
            return (
              <li key={x.id} className="flex items-center gap-3 px-4 py-2.5">
                <Icon className={cn("size-4 shrink-0", x.direction === "up" ? "text-success" : "text-accent")} />
                <div className="min-w-0 flex-1">
                  <p className="truncate text-[13px] font-medium">{x.name}</p>
                  <p className="truncate text-[11px] text-muted">
                    {x.direction === "up" ? t("remote.files.fromPhone", { name: name(x.deviceId) }) : t("remote.files.toPhone", { name: name(x.deviceId) })}
                    {" · "}
                    {formatBytes(x.size, lang)} · {formatRelative(x.updatedAt, lang)}
                  </p>
                  {x.state === "running" && (
                    <div className="mt-1.5 h-1 overflow-hidden rounded-full bg-elevated">
                      <div className="h-full rounded-full bg-accent" style={{ width: `${pct}%` }} />
                    </div>
                  )}
                </div>
                <span className={cn("shrink-0 text-[11px]", x.state === "complete" ? "text-success" : x.state === "failed" ? "text-danger" : "text-fg-2")}>
                  {x.state === "running" ? `${pct} %` : t(`remote.files.state.${x.state}`)}
                </span>
                {x.state === "running" && (
                  <button
                    type="button"
                    title={t("common.cancel")}
                    className="rounded p-1 text-muted hover:text-danger"
                    onClick={() => api.remoteTransferCancel(x.id).catch(toast.error)}
                  >
                    <X className="size-3.5" />
                  </button>
                )}
              </li>
            );
          })}
        </ul>
      )}
    </section>
  );
}
