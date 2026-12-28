import { useEffect, useState } from "react";
import {
  Archive,
  Cast,
  ClipboardCopy,
  Clock,
  Download,
  FileDown,
  FileUp,
  Gamepad2,
  Lock,
  MonitorUp,
  Power,
  Rocket,
  Settings2,
  ShieldCheck,
  Trash2,
  Wifi,
  X,
  Zap,
  type LucideIcon,
} from "lucide-react";
import { useLanguage, useT, type TKey } from "../../i18n";
import { api, onEvent } from "../../lib/api";
import { cn, formatRelative } from "../../lib/format";
import { toast } from "../../stores/toast";
import type { RemoteDevice, RemoteLogEntry } from "../../types/api";
import { Button } from "../ui/Button";
import { Select } from "../ui/Form";
import { ConfirmDialog } from "../ui/Modal";

const ICONS: Record<string, LucideIcon> = {
  connect: Wifi,
  guestOver: Clock,
  launchGame: Gamepad2,
  launchProgram: Rocket,
  closeGame: X,
  power: Power,
  lockPc: Lock,
  downloadAdd: Download,
  downloadCancel: Download,
  clipboardGet: ClipboardCopy,
  clipboardSet: ClipboardCopy,
  mirrorStart: Cast,
  screenStart: MonitorUp,
  fileOpen: FileUp,
  uploadFinish: FileDown,
  settingsSet: Settings2,
  ruleRun: Zap,
  saveBackup: Archive,
  guardianScan: ShieldCheck,
};
const FIRST = 8;

/** Text key and words for one entry, e.g. "hat {what} gestartet". */
export function logText(e: Pick<RemoteLogEntry, "action" | "detail">): { key: TKey; what: string | null } {
  if (e.action === "connect") return { key: `remote.log.via.${e.detail === "usb" || e.detail === "tailscale" ? e.detail : "wlan"}` as TKey, what: null };
  if (e.action === "power") return { key: `remote.log.power.${e.detail === "restart" || e.detail === "cancel" ? e.detail : "shutdown"}` as TKey, what: null };
  return { key: `remote.log.do.${e.action in ICONS ? e.action : "other"}` as TKey, what: e.detail ?? (e.action in ICONS ? null : e.action) };
}

/** Which phone did what and when. */
export function RemoteLog({ devices }: { devices: RemoteDevice[] }) {
  const t = useT();
  const lang = useLanguage();
  const [list, setList] = useState<RemoteLogEntry[] | null>(null);
  const [device, setDevice] = useState("");
  const [all, setAll] = useState(false);
  const [asking, setAsking] = useState(false);

  useEffect(() => {
    const load = () => api.remoteLog(device || null).then(setList).catch(() => setList([]));
    void load();
    const stop = onEvent("gv://remote-log", () => void load());
    return () => void stop.then((f) => f());
  }, [device]);

  const shown = all ? list : list?.slice(0, FIRST);
  return (
    <section>
      <div className="mb-1 flex flex-wrap items-center justify-between gap-2">
        <h2 className="text-[17px] font-semibold">{t("remote.log.title")}</h2>
        <div className="flex items-center gap-2">
          {devices.length > 1 && (
            <Select value={device} onChange={(e) => setDevice(e.target.value)} className="w-44" aria-label={t("remote.log.filter")}>
              <option value="">{t("remote.log.all")}</option>
              {devices.map((d) => (
                <option key={d.id} value={d.id}>
                  {d.name}
                </option>
              ))}
            </Select>
          )}
          <Button size="sm" variant="ghost" icon={<Trash2 className="size-3.5" />} disabled={!list?.length} onClick={() => setAsking(true)}>
            {t("remote.log.clear")}
          </Button>
        </div>
      </div>
      <p className="mb-3 text-xs text-muted">{t("remote.log.hint")}</p>
      {!list || list.length === 0 ? (
        <p className="rounded-xl border border-dashed border-line px-4 py-6 text-center text-sm text-muted">{list ? t("remote.log.none") : "…"}</p>
      ) : (
        <>
          <ul className="divide-y divide-line/60 rounded-xl border border-line bg-card">
            {shown?.map((e) => {
              const Icon = ICONS[e.action] ?? Zap;
              const { key, what } = logText(e);
              return (
                <li key={e.id} className="flex items-center gap-3 px-4 py-2.5">
                  <Icon className={cn("size-4 shrink-0", e.ok ? "text-accent" : "text-danger")} />
                  <p className="min-w-0 flex-1 truncate text-[13px]">
                    <span className="font-medium">{e.deviceName}</span>
                    <span className="text-fg-2">
                      {" · "}
                      {e.action === "connect" ? t("remote.log.connected", { route: t(key) }) : t(key)}
                    </span>
                    {what && <span className="text-fg">: {what}</span>}
                  </p>
                  {!e.ok && <span className="shrink-0 rounded-md bg-danger/12 px-2 py-0.5 text-[11px] font-medium text-danger">{t("remote.log.refused")}</span>}
                  <span className="shrink-0 text-[11px] text-muted" title={new Date(e.at).toLocaleString(lang)}>
                    {formatRelative(e.at, lang)}
                  </span>
                </li>
              );
            })}
          </ul>
          {list.length > FIRST && (
            <Button className="mt-2" size="sm" variant="ghost" onClick={() => setAll((a) => !a)}>
              {all ? t("remote.log.less") : t("remote.log.more", { n: list.length })}
            </Button>
          )}
        </>
      )}
      <ConfirmDialog
        open={asking}
        title={t("remote.log.clearTitle")}
        text={t("remote.log.clearText")}
        confirmLabel={t("remote.log.clear")}
        danger
        onClose={() => setAsking(false)}
        onConfirm={() => {
          setAsking(false);
          api.remoteLogClear().then(() => setList([])).catch(toast.error);
        }}
      />
    </section>
  );
}
