import { useEffect, useState } from "react";
import {
  Battery,
  BatteryCharging,
  BellRing,
  Cable,
  Eye,
  FileUp,
  Globe,
  Pencil,
  Send,
  Settings2,
  ShieldCheck,
  Smartphone,
  Trash2,
  Unplug,
  UserRound,
  Wifi,
} from "lucide-react";
import { useT, type TKey, type useLanguage } from "../../i18n";
import { api, pickPaths } from "../../lib/api";
import { cn, formatBytes, formatRelative } from "../../lib/format";
import type { LinkState } from "../../lib/remoteLinks";
import { toast } from "../../stores/toast";
import { REMOTE_PERMISSIONS, type RemoteDevice, type RemoteDeviceSettings, type RemotePermission, type RemotePreset } from "../../types/api";
import { Button } from "../ui/Button";
import { Select, Toggle } from "../ui/Form";

const ROUTES = { wlan: Wifi, usb: Cable, tailscale: Globe } as const;
const PRESETS: Array<{ id: RemotePreset; icon: typeof Eye }> = [
  { id: "view", icon: Eye },
  { id: "guest", icon: UserRound },
  { id: "all", icon: ShieldCheck },
];

/** Which preset the rights match right now. */
export function presetOf(d: Pick<RemoteDevice, "permissions" | "guestUntil">): RemotePreset | null {
  if (d.guestUntil) return "guest";
  if (d.permissions.length === REMOTE_PERMISSIONS.length) return "all";
  return d.permissions.length === 1 ? "view" : null;
}

/** Way, delay and speed of the connection. */
function LinkInfo({ link, lang }: { link: LinkState; lang: ReturnType<typeof useLanguage> }) {
  const t = useT();
  const Icon = ROUTES[link.route];
  const slow = link.delayMs != null && link.delayMs >= 150;
  const ms = link.delayMs == null ? "…" : link.delayMs < 10 ? link.delayMs.toFixed(1).replace(".", lang === "de" ? "," : ".") : String(Math.round(link.delayMs));
  return (
    <p className="mt-3 flex flex-wrap items-center gap-x-4 gap-y-1 rounded-lg bg-bg-2 px-3 py-2 text-xs text-fg-2 tabular-nums">
      <span className="flex items-center gap-1.5 font-medium text-fg">
        <Icon className="size-3.5 text-accent" />
        {t(`remote.link.${link.route}` as TKey)}
      </span>
      <span className={cn(slow && "text-warning")} title={t("remote.link.delayHint")}>
        {t("remote.link.delay", { ms })}
        {slow && ` · ${t("remote.link.slow")}`}
      </span>
      <span>{t("remote.link.down", { speed: formatBytes(link.down, lang) })}</span>
      <span>{t("remote.link.up", { speed: formatBytes(link.up, lang) })}</span>
    </p>
  );
}

/** One paired phone: state, connection, rights and everything that can be sent to it. */
export function DeviceCard(props: {
  d: RemoteDevice;
  lang: ReturnType<typeof useLanguage>;
  onPerm: (p: RemotePermission) => void;
  onRename: () => void;
  onRemove: () => void;
  onSendText: () => void;
  onChanged: () => void;
  link: LinkState | undefined;
  /** Files are being dragged over the window: "here" = over this card. */
  drop: "off" | "ready" | "here";
}) {
  const t = useT();
  const { d, lang } = props;
  const [open, setOpen] = useState(false);
  const [settings, setSettings] = useState(d.settings);
  useEffect(() => setSettings(d.settings), [d.settings]);

  const save = (next: RemoteDeviceSettings) => {
    setSettings(next);
    api.remoteDeviceSettings(d.id, next).then(props.onChanged).catch((e) => {
      toast.error(e);
      setSettings(d.settings);
    });
  };
  const act = (p: Promise<unknown>, ok: string) => p.then(() => toast.success(ok)).catch(toast.error);
  const info = d.info;
  const status = d.online ? t("remote.online") : d.lastSeen ? t("remote.lastSeen", { when: formatRelative(d.lastSeen, lang) }) : t("remote.neverSeen");

  const canDrop = d.online && d.permissions.includes("files");
  const preset = presetOf(d);
  const setPreset = (p: RemotePreset) =>
    api
      .remoteDevicePreset(d.id, p)
      .then(() => {
        toast.success(t(`remote.preset.done.${p}` as TKey, { name: d.name }));
        props.onChanged();
      })
      .catch(toast.error);

  return (
    <div
      data-drop={canDrop ? d.id : undefined}
      className={cn(
        "relative rounded-xl border bg-card p-4 transition-colors duration-150",
        props.drop === "here" && canDrop ? "border-accent" : props.drop !== "off" && canDrop ? "border-accent/40" : "border-line",
      )}
    >
      {props.drop !== "off" && (
        <div
          className={cn(
            "pointer-events-none absolute inset-0 z-10 flex items-center justify-center gap-3 rounded-xl border-2 border-dashed bg-card/90 px-4 text-center text-sm font-medium",
            canDrop ? (props.drop === "here" ? "border-accent text-fg" : "border-accent/40 text-fg-2") : "border-line text-muted",
          )}
        >
          <FileUp className={cn("size-5 shrink-0", canDrop && "text-accent")} />
          {canDrop ? t("remote.drop.here", { name: d.name }) : t(d.online ? "remote.files.needRight" : "remote.needsOnline")}
        </div>
      )}
      <div className="flex items-center gap-3">
        <span className="relative flex size-10 items-center justify-center rounded-xl bg-elevated text-fg-2">
          <Smartphone className="size-5" />
          <span className={cn("absolute -right-0.5 -bottom-0.5 size-3 rounded-full border-2 border-card", d.online ? "bg-success" : "bg-muted")} />
        </span>
        <div className="min-w-0 flex-1">
          <p className="truncate font-medium">{d.name}</p>
          <p className="truncate text-xs text-muted">{[d.model, status, d.lastIp].filter(Boolean).join(" · ")}</p>
        </div>
        {info.battery != null && (
          <span
            className={cn(
              "flex shrink-0 items-center gap-1 rounded-md border px-2 py-0.5 text-xs font-medium tabular-nums",
              info.battery <= 15 && !info.charging ? "border-danger/30 bg-danger/10 text-danger" : "border-line bg-bg-2 text-fg-2",
            )}
            title={t("remote.battery")}
          >
            {info.charging ? <BatteryCharging className="size-3.5" /> : <Battery className="size-3.5" />}
            {info.battery} %
          </span>
        )}
        <Button size="sm" variant="ghost" icon={<Settings2 className="size-4" />} onClick={() => setOpen((o) => !o)} aria-expanded={open}>
          {t("remote.deviceSettings")}
        </Button>
      </div>
      {props.link && <LinkInfo link={props.link} lang={lang} />}
      <div className="mt-3 flex flex-wrap items-center gap-2">
        <span className="text-xs text-muted">{t("remote.preset.title")}</span>
        <div className="inline-flex rounded-lg border border-line bg-bg-2 p-0.5" role="group" aria-label={t("remote.preset.title")}>
          {PRESETS.map(({ id, icon: Icon }) => (
            <button
              key={id}
              type="button"
              aria-pressed={preset === id}
              title={t(`remote.preset.hint.${id}` as TKey)}
              onClick={() => void setPreset(id)}
              className={cn(
                "inline-flex h-7 items-center gap-1.5 rounded-md px-2.5 text-xs font-medium transition-colors",
                preset === id ? "bg-elevated text-fg shadow-sm" : "text-muted hover:text-fg",
              )}
            >
              <Icon className={cn("size-3.5", preset === id && "text-accent")} />
              {t(`remote.preset.${id}` as TKey)}
            </button>
          ))}
        </div>
        {d.guestUntil != null && <GuestTime until={d.guestUntil} />}
      </div>
      <div className="mt-3 flex flex-wrap gap-1.5">
        {REMOTE_PERMISSIONS.map((p) => {
          const on = d.permissions.includes(p);
          return (
            <button
              key={p}
              type="button"
              disabled={p === "view"}
              onClick={() => props.onPerm(p)}
              title={t(`remote.permHint.${p}` as TKey)}
              aria-pressed={on}
              className={cn(
                "rounded-lg border px-2.5 py-1 text-xs font-medium transition-colors",
                on ? "border-accent/40 bg-accent/14 text-fg" : "border-line bg-bg-2 text-muted hover:text-fg",
                p === "view" && "cursor-default",
                on && (p === "power" || p === "mirror") && "border-warning/40 bg-warning/12",
              )}
            >
              {t(`remote.perm.${p}` as TKey)}
            </button>
          );
        })}
      </div>
      {open && (
        <div className="mt-4 grid grid-cols-1 gap-4 border-t border-line pt-4 lg:grid-cols-2">
          <div className="space-y-3">
            <SettingRow label={t("remote.set.notify")} hint={t("remote.set.notifyHint")}>
              <Toggle label={t("remote.set.notify")} checked={settings.notify} onChange={(v) => save({ ...settings, notify: v })} />
            </SettingRow>
            <SettingRow label={t("remote.set.audio")} hint={t("remote.set.audioHint")}>
              <Toggle label={t("remote.set.audio")} checked={settings.audio} onChange={(v) => save({ ...settings, audio: v })} />
            </SettingRow>
            <SettingRow label={t("remote.set.maxHeight")}>
              <Select value={settings.maxHeight} onChange={(e) => save({ ...settings, maxHeight: Number(e.target.value) })} className="w-32">
                <option value={0}>{t("remote.set.any")}</option>
                <option value={1080}>1080p</option>
                <option value={720}>720p</option>
                <option value={480}>480p</option>
              </Select>
            </SettingRow>
            <SettingRow label={t("remote.set.maxFps")}>
              <Select value={settings.maxFps} onChange={(e) => save({ ...settings, maxFps: Number(e.target.value) })} className="w-32">
                <option value={0}>{t("remote.set.any")}</option>
                <option value={120}>120 fps</option>
                <option value={90}>90 fps</option>
                <option value={60}>60 fps</option>
                <option value={30}>30 fps</option>
              </Select>
            </SettingRow>
          </div>
          <div className="space-y-3">
            <div className="rounded-lg border border-line bg-bg-2 p-3 text-xs leading-relaxed text-fg-2">
              <p>
                {t("remote.info.android")}: <span className="text-fg">{info.android ?? "–"}</span>
              </p>
              <p>
                {t("remote.info.app")}: <span className="text-fg">{info.app ?? "–"}</span>
              </p>
              <p>
                {t("remote.battery")}: <span className="text-fg">{info.battery != null ? `${info.battery} %${info.charging ? ` · ${t("remote.info.charging")}` : ""}` : "–"}</span>
              </p>
              <p>
                {t("remote.info.paired")}: <span className="text-fg">{formatRelative(d.createdAt, lang)}</span>
              </p>
            </div>
            <div className="flex flex-wrap gap-2">
              <Button size="sm" icon={<BellRing className="size-4" />} disabled={!d.online} title={d.online ? undefined : t("remote.needsOnline")} onClick={() => act(api.remoteDeviceRing(d.id), t("remote.ringing", { name: d.name }))}>
                {t("remote.ring")}
              </Button>
              <Button size="sm" icon={<Send className="size-4" />} disabled={!d.online} title={d.online ? undefined : t("remote.needsOnline")} onClick={props.onSendText}>
                {t("remote.sendText")}
              </Button>
              <Button
                size="sm"
                icon={<FileUp className="size-4" />}
                disabled={!d.online || !d.permissions.includes("files")}
                title={!d.permissions.includes("files") ? t("remote.files.needRight") : d.online ? undefined : t("remote.needsOnline")}
                onClick={async () => {
                  const paths = await pickPaths(false);
                  if (paths.length) act(api.remoteSendFiles(d.id, paths), t("remote.files.sent", { n: paths.length, name: d.name }));
                }}
              >
                {t("remote.files.send")}
              </Button>
              <Button size="sm" icon={<Unplug className="size-4" />} disabled={!d.online} title={d.online ? undefined : t("remote.needsOnline")} onClick={() => act(api.remoteDeviceDisconnect(d.id), t("remote.disconnected", { name: d.name }))}>
                {t("remote.disconnect")}
              </Button>
              <Button size="sm" variant="ghost" icon={<Pencil className="size-4" />} onClick={props.onRename}>
                {t("remote.rename")}
              </Button>
              <Button size="sm" variant="danger" icon={<Trash2 className="size-4" />} onClick={props.onRemove}>
                {t("remote.remove")}
              </Button>
            </div>
          </div>
        </div>
      )}
    </div>
  );
}

function GuestTime({ until }: { until: number }) {
  const t = useT();
  const [now, setNow] = useState(Date.now());
  useEffect(() => {
    const id = setInterval(() => setNow(Date.now()), 10_000);
    return () => clearInterval(id);
  }, []);
  const min = Math.max(0, Math.ceil((until * 1000 - now) / 60_000));
  return <span className="rounded-md bg-warning/12 px-2 py-0.5 text-xs font-medium text-warning tabular-nums">{t("remote.preset.left", { n: min })}</span>;
}

function SettingRow({ label, hint, children }: { label: string; hint?: string; children: React.ReactNode }) {
  return (
    <div className="flex items-center gap-3">
      <div className="min-w-0 flex-1">
        <p className="text-sm">{label}</p>
        {hint && <p className="text-xs text-muted">{hint}</p>}
      </div>
      {children}
    </div>
  );
}
