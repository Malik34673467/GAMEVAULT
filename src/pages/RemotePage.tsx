// GAMEVAULT Remote (Phase 12): pairing with the Android app, trusted devices and
// their rights, the list of programs the phone may start, and the screen mirror.

import { useCallback, useEffect, useRef, useState } from "react";
import {
  AppWindow,
  Battery,
  BatteryCharging,
  Bell,
  BellRing,
  Cast,
  Clock,
  Pencil,
  Plus,
  QrCode,
  ShieldAlert,
  Send,
  Settings2,
  ShieldCheck,
  Smartphone,
  Trash2,
  Wifi,
  Unplug,
  WifiOff,
  FileUp,
  Globe,
} from "lucide-react";
import { useLanguage, useT, type TKey } from "../i18n";
import { api, hasBackend, onEvent, pickFile, pickPaths } from "../lib/api";
import { TransfersPanel } from "../components/remote/TransfersPanel";
import { UsbCard } from "../components/remote/UsbCard";
import { cn, formatRelative } from "../lib/format";
import { useNav } from "../stores/nav";
import { useSettings } from "../stores/settings";
import { toast } from "../stores/toast";
import { REMOTE_PERMISSIONS, type MirrorSession, type PairingView, type RemoteDevice, type RemoteDeviceSettings, type RemotePermission, type RemoteProgram, type RemoteStatus } from "../types/api";
import { Button, IconButton } from "../components/ui/Button";
import { Select, Toggle } from "../components/ui/Form";
import { ConfirmDialog, Modal, PromptDialog } from "../components/ui/Modal";

export function RemotePage() {
  const t = useT();
  const lang = useLanguage();
  const navigate = useNav((s) => s.navigate);
  const enabled = useSettings((s) => s.values.remoteEnabled);
  const [status, setStatus] = useState<RemoteStatus | null>(null);
  const [devices, setDevices] = useState<RemoteDevice[] | null>(null);
  const [programs, setPrograms] = useState<RemoteProgram[]>([]);
  const [mirror, setMirror] = useState<MirrorSession | null>(null);
  const [pairing, setPairing] = useState(false);
  const [busy, setBusy] = useState(false);
  const [renaming, setRenaming] = useState<RemoteDevice | null>(null);
  const [removing, setRemoving] = useState<RemoteDevice | null>(null);
  const [naming, setNaming] = useState<string | null>(null);
  const [sending, setSending] = useState<RemoteDevice | null>(null);

  const reload = useCallback(() => {
    api.remoteStatus().then(setStatus).catch(() => undefined);
    api.remoteDevices().then(setDevices).catch(() => setDevices([]));
    api.remotePrograms().then(setPrograms).catch(() => setPrograms([]));
    api.mirrorStatus().then(setMirror).catch(() => setMirror(null));
  }, []);

  useEffect(() => {
    reload();
    const stops = [
      onEvent<null>("gv://remote-devices-changed", () => reload()),
      onEvent<{ state: string }>("gv://mirror", () => reload()),
    ];
    return () => stops.forEach((s) => void s.then((f) => f()));
  }, [reload]);

  const setEnabled = async (on: boolean) => {
    setBusy(true);
    try {
      setStatus(await api.remoteSetEnabled(on));
      await useSettings.getState().load();
      reload();
    } catch (e) {
      toast.error(e);
    } finally {
      setBusy(false);
    }
  };

  const togglePerm = async (d: RemoteDevice, p: RemotePermission) => {
    if (p === "view") return;
    const next = d.permissions.includes(p) ? d.permissions.filter((x) => x !== p) : [...d.permissions, p];
    setDevices((list) => list?.map((x) => (x.id === d.id ? { ...x, permissions: next } : x)) ?? null);
    try {
      await api.remoteDevicePermissions(d.id, next);
    } catch (e) {
      toast.error(e);
      reload();
    }
  };

  const addProgram = async () => {
    const path = await pickFile(t("remote.programFilter"), ["exe"]);
    if (path) setNaming(path);
  };

  const running = status?.running ?? false;

  return (
    <div className="mx-auto max-w-5xl space-y-8 pb-12">
      <header className="flex flex-wrap items-end justify-between gap-4">
        <div>
          <h1 className="text-[26px] font-bold tracking-tight">{t("remote.title")}</h1>
          <p className="mt-1 max-w-2xl text-sm text-fg-2">{t("remote.subtitle")}</p>
        </div>
        <div className="flex items-center gap-3 rounded-xl border border-line bg-card px-4 py-2.5">
          <span className="text-sm font-medium">{t("remote.enable")}</span>
          <Toggle checked={enabled} disabled={busy} onChange={(v) => void setEnabled(v)} label={t("remote.enable")} />
        </div>
      </header>

      {mirror && (
        <button
          type="button"
          onClick={() => navigate("mirror")}
          className="flex w-full items-center gap-3 rounded-xl border border-accent/40 bg-accent/10 px-5 py-3 text-left text-sm transition-colors hover:bg-accent/15"
        >
          <Cast className="size-5 text-accent" />
          <span className="flex-1 font-medium">{t("remote.mirrorLive", { name: mirror.deviceName })}</span>
          <span className="text-accent-2">{t("remote.mirrorOpen")}</span>
        </button>
      )}

      <section className="grid grid-cols-1 gap-3 md:grid-cols-[1.4fr_1fr]">
        <div className="rounded-xl border border-line bg-card p-5">
          <div className="flex items-center gap-3">
            <span className={cn("flex size-10 items-center justify-center rounded-xl", running ? "bg-success/15 text-success" : "bg-elevated text-muted")}>
              {running ? <Wifi className="size-5" /> : <WifiOff className="size-5" />}
            </span>
            <div className="min-w-0 flex-1">
              <p className="font-semibold">{running ? t("remote.running") : enabled ? t("remote.starting") : t("remote.off")}</p>
              <p className="truncate text-xs text-muted">
                {running && status?.port
                  ? (status.addresses.length ? status.addresses : ["127.0.0.1"]).map((a) => `${a}:${status.port}`).join(" · ")
                  : t("remote.offHint")}
              </p>
            </div>
            <Button variant="primary" icon={<QrCode className="size-4" />} disabled={!running} onClick={() => setPairing(true)}>
              {t("remote.pair")}
            </Button>
          </div>
          {running && status?.fingerprint && (
            <p className="mt-4 text-[11px] break-all text-muted" data-selectable>
              {t("remote.fingerprint")}: <span className="font-mono">{status.fingerprint.match(/.{1,4}/g)?.join(" ")}</span>
            </p>
          )}
          {running && status && status.addresses.length === 0 && <p className="mt-3 text-xs text-warning">{t("remote.noLan")}</p>}
          {running && status && (
            <p className={cn("mt-3 flex items-start gap-2 text-xs", status.tailscale ? "text-success" : "text-muted")}>
              <Globe className="mt-px size-3.5 shrink-0" />
              {status.tailscale ? t("remote.tailscaleOn", { ip: status.tailscale }) : t("remote.tailscaleOff")}
            </p>
          )}
        </div>
        <div className="space-y-2 rounded-xl border border-line bg-card p-5 text-xs leading-relaxed text-fg-2">
          <p className="flex items-center gap-2 text-sm font-medium text-fg">
            <ShieldCheck className="size-4 text-accent" />
            {t("remote.securityTitle")}
          </p>
          <p>{t("remote.securityText")}</p>
          <p className="text-muted">{t("remote.firewall")}</p>
        </div>
      </section>

      <UsbCard running={running} />

      <section>
        <div className="mb-3 flex items-center justify-between">
          <h2 className="text-[17px] font-semibold">{t("remote.devices")}</h2>
          {devices && devices.length > 0 && (
            <Button size="sm" variant="ghost" icon={<Bell className="size-3.5" />} disabled={!status?.connected.length} onClick={() => api.remoteSendTest().then(() => toast.success(t("remote.testSent"))).catch(toast.error)}>
              {t("remote.test")}
            </Button>
          )}
        </div>
        {devices && devices.length === 0 ? (
          <div className="rounded-xl border border-dashed border-line bg-card/50 px-6 py-10 text-center">
            <Smartphone className="mx-auto mb-3 size-8 text-accent" />
            <p className="font-medium">{t("remote.emptyTitle")}</p>
            <p className="mx-auto mt-1 max-w-lg text-sm text-fg-2">{t("remote.emptyText")}</p>
          </div>
        ) : (
          <div className="space-y-3">
            {devices?.map((d) => (
              <DeviceCard
                key={d.id}
                d={d}
                lang={lang}
                onPerm={(p) => void togglePerm(d, p)}
                onRename={() => setRenaming(d)}
                onRemove={() => setRemoving(d)}
                onSendText={() => setSending(d)}
                onChanged={reload}
              />
            ))}
          </div>
        )}
      </section>

      {devices && devices.length > 0 && <TransfersPanel devices={devices} />}

      <section>
        <div className="mb-1 flex items-center justify-between">
          <h2 className="text-[17px] font-semibold">{t("remote.programs")}</h2>
          <Button size="sm" icon={<Plus className="size-3.5" />} disabled={!hasBackend} onClick={() => void addProgram()}>
            {t("remote.addProgram")}
          </Button>
        </div>
        <p className="mb-3 text-xs text-muted">{t("remote.programsHint")}</p>
        {programs.length === 0 ? (
          <p className="rounded-xl border border-dashed border-line px-4 py-5 text-center text-sm text-fg-2">{t("remote.noPrograms")}</p>
        ) : (
          <div className="grid grid-cols-1 gap-2 md:grid-cols-2">
            {programs.map((p) => (
              <div key={p.id} className="flex items-center gap-3 rounded-xl border border-line bg-card px-4 py-2.5">
                <AppWindow className="size-4 shrink-0 text-accent" />
                <div className="min-w-0 flex-1">
                  <p className="truncate text-sm font-medium">{p.name}</p>
                  <p className="truncate text-[11px] text-muted" title={p.path}>
                    {p.path}
                  </p>
                </div>
                <IconButton size="sm" label={t("common.remove")} onClick={() => api.remoteProgramRemove(p.id).then(reload).catch(toast.error)}>
                  <Trash2 className="size-3.5" />
                </IconButton>
              </div>
            ))}
          </div>
        )}
      </section>

      <PairingDialog open={pairing} onClose={() => setPairing(false)} />
      <PromptDialog
        open={renaming != null}
        title={t("remote.rename")}
        label={t("remote.deviceName")}
        initial={renaming?.name}
        confirmLabel={t("common.save")}
        onClose={() => setRenaming(null)}
        onConfirm={(v) => {
          if (!renaming || !v.trim()) return;
          api.remoteDeviceRename(renaming.id, v.trim()).then(reload).catch(toast.error);
          setRenaming(null);
        }}
      />
      <PromptDialog
        open={naming != null}
        title={t("remote.addProgram")}
        label={t("remote.programName")}
        initial={naming ? (naming.split(/[\\/]/).pop() ?? "").replace(/\.exe$/i, "") : ""}
        confirmLabel={t("common.save")}
        onClose={() => setNaming(null)}
        onConfirm={(v) => {
          if (!naming || !v.trim()) return;
          api.remoteProgramAdd(v.trim(), naming, []).then(reload).catch(toast.error);
          setNaming(null);
        }}
      />
      <PromptDialog
        open={sending != null}
        title={t("remote.sendTextTitle", { name: sending?.name ?? "" })}
        label={t("remote.sendTextLabel")}
        confirmLabel={t("remote.send")}
        onClose={() => setSending(null)}
        onConfirm={(v) => {
          if (!sending || !v.trim()) return;
          const name = sending.name;
          api.remoteDeviceSendText(sending.id, v).then(() => toast.success(t("remote.textSent", { name }))).catch(toast.error);
          setSending(null);
        }}
      />
      <ConfirmDialog
        open={removing != null}
        title={t("remote.removeTitle")}
        text={t("remote.removeText", { name: removing?.name ?? "" })}
        confirmLabel={t("remote.remove")}
        danger
        onClose={() => setRemoving(null)}
        onConfirm={() => {
          if (removing) api.remoteDeviceRemove(removing.id).then(reload).catch(toast.error);
          setRemoving(null);
        }}
      />
    </div>
  );
}

function PairingDialog({ open, onClose }: { open: boolean; onClose: () => void }) {
  const t = useT();
  // The parent re-renders often (device events); keep the latest callback without
  // restarting the pairing – a restart would change the QR code while scanning.
  const closeRef = useRef(onClose);
  closeRef.current = onClose;
  const [info, setInfo] = useState<PairingView | null>(null);
  const [left, setLeft] = useState(0);
  const [error, setError] = useState<string | null>(null);

  const start = useCallback(() => {
    setError(null);
    api
      .remotePairingStart()
      .then((p) => {
        setInfo(p);
        setLeft(p.expiresIn);
      })
      .catch((e) => {
        setInfo(null);
        setError(String((e as { message?: string }).message ?? e));
      });
  }, []);

  useEffect(() => {
    if (!open) return;
    start();
    // A new device closes the dialog by itself.
    const stop = onEvent<null>("gv://remote-devices-changed", () => {
      api.remoteDevices().then((d) => {
        if (d.some((x) => Date.now() - new Date(x.createdAt).getTime() < 15_000)) closeRef.current();
      }).catch(() => undefined);
    });
    return () => {
      void stop.then((f) => f());
      api.remotePairingCancel().catch(() => undefined);
      setInfo(null);
    };
  }, [open, start]);

  useEffect(() => {
    if (!open || left <= 0) return;
    const id = setTimeout(() => setLeft((l) => l - 1), 1000);
    return () => clearTimeout(id);
  }, [open, left]);

  const expired = info != null && left <= 0;
  return (
    <Modal open={open} onClose={onClose} title={t("remote.pairTitle")} width="md">
      <div className="flex flex-col items-center gap-5 sm:flex-row sm:items-start">
        <div className="relative shrink-0 rounded-2xl bg-white p-3">
          {info ? (
            // The SVG is generated locally by GAMEVAULT's own QR encoder.
            <div className={cn("size-52 [&>svg]:size-full", expired && "opacity-15")} dangerouslySetInnerHTML={{ __html: info.svg }} />
          ) : (
            <div className="size-52 animate-pulse rounded-lg bg-neutral-200" />
          )}
          {expired && (
            <div className="absolute inset-0 flex items-center justify-center">
              <Button variant="primary" onClick={start}>
                {t("remote.newCode")}
              </Button>
            </div>
          )}
        </div>
        <div className="min-w-0 flex-1 space-y-3 text-sm">
          <ol className="list-decimal space-y-1.5 pl-4 text-fg-2">
            <li>{t("remote.step1")}</li>
            <li>{t("remote.step2")}</li>
            <li>{t("remote.step3")}</li>
          </ol>
          {info && (
            <div className="rounded-lg border border-line bg-bg-2 p-3 text-xs">
              <p className="text-muted">{t("remote.manual")}</p>
              <p className="mt-1 font-mono text-[15px] tracking-wider text-fg" data-selectable>
                {info.code.match(/.{1,4}/g)?.join(" ")}
              </p>
              <p className="mt-1 text-muted" data-selectable>
                {info.addresses.map((a) => `${a}:${info.port}`).join(" · ")}
              </p>
            </div>
          )}
          {info && !expired && (
            <p className="flex items-center gap-1.5 text-xs text-muted">
              <Clock className="size-3.5" />
              {t("remote.validFor", { s: left })}
            </p>
          )}
          {error && (
            <p className="flex items-center gap-1.5 text-xs text-danger">
              <ShieldAlert className="size-3.5" />
              {error}
            </p>
          )}
        </div>
      </div>
    </Modal>
  );
}

function DeviceCard(props: {
  d: RemoteDevice;
  lang: ReturnType<typeof useLanguage>;
  onPerm: (p: RemotePermission) => void;
  onRename: () => void;
  onRemove: () => void;
  onSendText: () => void;
  onChanged: () => void;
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

  return (
    <div className="rounded-xl border border-line bg-card p-4">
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
