import { useEffect, useState, type ReactNode } from "react";
import { Bell, Check, ClipboardCopy, Download, FolderOpen, FolderPlus, Keyboard, KeyRound, RefreshCw, RotateCcw, ShieldCheck, X } from "lucide-react";
import { useLanguage, useT, type TKey } from "../i18n";
import { api, hasBackend, pickFolder } from "../lib/api";
import { errorMessage } from "../lib/errors";
import { cn, formatRelative } from "../lib/format";
import { useSettings } from "../stores/settings";
import { toast } from "../stores/toast";
import type { AppInfo, CardSize, IntegrationsInfo, Language, LibraryView, PlatformId, SettingKey, Settings, Theme } from "../types/api";
import { PlatformBadge } from "../components/games/PlatformBadge";
import { BackupSettings } from "../components/insights/Backups";
import { openDialog } from "../stores/dialogs";
import { useUpdate } from "../stores/update";
import { Button } from "../components/ui/Button";
import { Segmented, Select, TextInput, Toggle } from "../components/ui/Form";

const ACCENTS = ["#8B6CFF", "#5B8CFF", "#2EC4B6", "#3ECF8E", "#F5B547", "#FF7A59", "#F2555A", "#E86BD0"];

function Section({ title, children }: { title: string; children: ReactNode }) {
  return (
    <section className="rounded-xl border border-line bg-card">
      <h2 className="border-b border-line px-6 py-4 text-[15px] font-semibold">{title}</h2>
      <div className="divide-y divide-line/70 px-6">{children}</div>
    </section>
  );
}

function Row({ label, hint, children }: { label: string; hint?: string; children: ReactNode }) {
  return (
    <div className="flex items-center justify-between gap-8 py-4">
      <div className="min-w-0">
        <p className="text-sm font-medium">{label}</p>
        {hint && <p className="mt-0.5 text-xs leading-relaxed text-muted">{hint}</p>}
      </div>
      <div className="shrink-0">{children}</div>
    </div>
  );
}

export function SettingsPage() {
  const t = useT();
  const values = useSettings((s) => s.values);
  const setSetting = useSettings((s) => s.set);
  const [info, setInfo] = useState<AppInfo | null>(null);
  const [name, setName] = useState(values.profileName);

  useEffect(() => {
    api.appInfo().then(setInfo).catch(toast.error);
  }, []);

  const set = <K extends SettingKey>(key: K, value: Settings[K]) => {
    setSetting(key, value).catch(toast.error);
  };

  const saveName = () => {
    const trimmed = name.trim();
    if (!trimmed || trimmed === values.profileName) {
      setName(values.profileName);
      return;
    }
    setSetting("profileName", trimmed)
      .then(() => toast.success(t("settings.saved")))
      .catch((e) => {
        setName(values.profileName);
        toast.error(e);
      });
  };

  const customAccent = !ACCENTS.includes(values.accentColor.toUpperCase());

  return (
    <div className="mx-auto max-w-3xl space-y-6 pb-12">
      <h1 className="text-[26px] font-bold tracking-tight">{t("settings.title")}</h1>

      <Section title={t("settings.appearance")}>
        <Row label={t("settings.theme")}>
          <Segmented<Theme>
            label={t("settings.theme")}
            value={values.theme}
            onChange={(v) => set("theme", v)}
            options={(["dark", "light", "system"] as Theme[]).map((v) => ({ value: v, label: t(`settings.themes.${v}`) }))}
          />
        </Row>
        <Row label={t("settings.accent")}>
          <div className="flex items-center gap-2">
            {ACCENTS.map((c) => (
              <button
                key={c}
                type="button"
                aria-label={c}
                title={c}
                onClick={() => set("accentColor", c)}
                className="flex size-7 items-center justify-center rounded-full ring-offset-2 ring-offset-card transition-transform hover:scale-110"
                style={{ background: c, boxShadow: values.accentColor.toUpperCase() === c ? `0 0 0 2px var(--gv-card), 0 0 0 4px ${c}` : undefined }}
              >
                {values.accentColor.toUpperCase() === c && <Check className="size-3.5 text-white" />}
              </button>
            ))}
            <label
              title={t("settings.customAccent")}
              className={cn("relative flex size-7 cursor-pointer items-center justify-center overflow-hidden rounded-full border border-line-strong", customAccent && "ring-2 ring-accent ring-offset-2 ring-offset-card")}
              style={{ background: "conic-gradient(red, yellow, lime, aqua, blue, magenta, red)" }}
            >
              <input
                type="color"
                aria-label={t("settings.customAccent")}
                value={values.accentColor}
                onChange={(e) => set("accentColor", e.target.value.toUpperCase())}
                className="absolute inset-0 cursor-pointer opacity-0"
              />
            </label>
          </div>
        </Row>
        <Row label={t("settings.reducedMotion")} hint={t("settings.reducedMotionHint")}>
          <Toggle label={t("settings.reducedMotion")} checked={values.reducedMotion} onChange={(v) => set("reducedMotion", v)} />
        </Row>
        <Row label={t("settings.density")} hint={t("settings.densityHint")}>
          <Segmented<"comfortable" | "compact">
            label={t("settings.density")}
            value={values.uiDensity}
            onChange={(v) => set("uiDensity", v)}
            options={[
              { value: "comfortable", label: t("settings.densities.comfortable") },
              { value: "compact", label: t("settings.densities.compact") },
            ]}
          />
        </Row>
        <Row label={t("settings.sidebarCollapsed")}>
          <Toggle label={t("settings.sidebarCollapsed")} checked={values.sidebarCollapsed} onChange={(v) => set("sidebarCollapsed", v)} />
        </Row>
      </Section>

      <Section title={t("settings.language")}>
        <Row label={t("settings.language")} hint={t("settings.languageHint")}>
          <Select value={values.language ?? "de"} onChange={(e) => set("language", e.target.value as Language)} className="w-44">
            <option value="de">Deutsch</option>
            <option value="en">English</option>
          </Select>
        </Row>
      </Section>

      <Section title={t("settings.library")}>
        <Row label={t("settings.defaultView")}>
          <Segmented<LibraryView>
            label={t("settings.defaultView")}
            value={values.libraryView}
            onChange={(v) => set("libraryView", v)}
            options={[
              { value: "grid", label: t("library.gridView") },
              { value: "list", label: t("library.listView") },
            ]}
          />
        </Row>
        <Row label={t("settings.cardSize")}>
          <Segmented<CardSize>
            label={t("settings.cardSize")}
            value={values.cardSize}
            onChange={(v) => set("cardSize", v)}
            options={(["small", "medium", "large"] as CardSize[]).map((v) => ({ value: v, label: t(`library.sizes.${v}`) }))}
          />
        </Row>
        <Row label={t("settings.showPlaytime")}>
          <Toggle label={t("settings.showPlaytime")} checked={values.showPlaytimeOnCards} onChange={(v) => set("showPlaytimeOnCards", v)} />
        </Row>
        <Row label={t("settings.showPlatform")}>
          <Toggle label={t("settings.showPlatform")} checked={values.showPlatformOnCards} onChange={(v) => set("showPlatformOnCards", v)} />
        </Row>
      </Section>

      <Section title={t("settings.profile")}>
        <Row label={t("settings.profileName")} hint={t("settings.profileHint")}>
          <TextInput
            value={name}
            maxLength={32}
            onChange={(e) => setName(e.target.value)}
            onBlur={saveName}
            onKeyDown={(e) => e.key === "Enter" && (e.target as HTMLInputElement).blur()}
            className="w-56"
          />
        </Row>
        <Row label={t("settings.demo")} hint={t("settings.demoHint")}>
          <Toggle label={t("settings.demo")} checked={values.demoMode} onChange={(v) => set("demoMode", v)} />
        </Row>
      </Section>

      <IntegrationsSection />
      <SteamAccountSection />
      <TrackingSection />
      <DesktopSection />
      <NotificationsSection />
      <BackupSection />
      <UpdatesSection version={info?.version ?? null} />

      <Section title={t("settings.data")}>
        <div className="flex items-start gap-3 py-4 text-[13px] text-fg-2">
          <ShieldCheck className="mt-0.5 size-4 shrink-0 text-success" />
          {t("settings.privacy")}
        </div>
        <Row label={t("settings.dataDir")} hint={info?.dataDir}>
          <Button size="sm" icon={<FolderOpen className="size-4" />} disabled={!hasBackend} onClick={() => api.openAppFolder("data").catch(toast.error)}>
            {t("settings.openFolder")}
          </Button>
        </Row>
        <Row label={t("settings.logDir")} hint={info?.logDir}>
          <Button size="sm" icon={<FolderOpen className="size-4" />} disabled={!hasBackend} onClick={() => api.openAppFolder("logs").catch(toast.error)}>
            {t("settings.openFolder")}
          </Button>
        </Row>
        <Row label={t("settings.rerunSetup")}>
          <Button size="sm" icon={<RotateCcw className="size-4" />} onClick={() => set("setupCompleted", false)}>
            {t("settings.rerunSetup")}
          </Button>
        </Row>
        <Row label={t("settings.version")}>
          <span className="font-mono text-[13px] text-fg-2">
            {info ? `${info.version} · ${t("settings.schema")} v${info.schemaVersion ?? "?"}` : "…"}
          </span>
        </Row>
        <Row label={t("settings.epicCheck")} hint={t("settings.epicCheckHint")}>
          <EpicCheck />
        </Row>
        <Row label={t("settings.diagnostics")} hint={t("settings.diagnosticsHint")}>
          <Button size="sm" icon={<ClipboardCopy className="size-4" />} onClick={() => void copyDiagnostics(info, values).then(() => toast.success(t("settings.diagnosticsCopied")))}>
            {t("settings.diagnosticsCopy")}
          </Button>
        </Row>
      </Section>
    </div>
  );
}

function ChipList(props: { items: string[]; onRemove: (v: string) => void; mono?: boolean }) {
  const t = useT();
  return (
    <>
      {props.items.map((p) => (
        <span key={p} className={cn("inline-flex max-w-full items-center gap-1 rounded-lg border border-line bg-elevated py-0.5 pr-1 pl-2.5 text-xs", props.mono && "font-mono")}>
          <span className="truncate">{p}</span>
          <button type="button" aria-label={`${t("common.remove")}: ${p}`} onClick={() => props.onRemove(p)} className="rounded p-0.5 text-muted hover:text-fg">
            <X className="size-3" />
          </button>
        </span>
      ))}
    </>
  );
}

const SCANNABLE: PlatformId[] = ["steam", "epic", "ubisoft", "ea", "gog", "xbox", "battlenet"];

function IntegrationsSection() {
  const t = useT();
  const lang = useLanguage();
  const values = useSettings((s) => s.values);
  const setSetting = useSettings((s) => s.set);
  const [info, setInfo] = useState<IntegrationsInfo | null>(null);

  useEffect(() => {
    api.integrationsInfo().then(setInfo).catch(() => setInfo(null));
  }, []);

  const enabled = (p: PlatformId) => !values.disabledPlatforms.includes(p) && (p !== "steam" || values.steamEnabled);
  const toggle = (p: PlatformId, on: boolean) => {
    if (p === "steam" && on && !values.steamEnabled) void setSetting("steamEnabled", true).catch(toast.error);
    const next = on ? values.disabledPlatforms.filter((x) => x !== p) : [...values.disabledPlatforms.filter((x) => x !== p), p];
    setSetting("disabledPlatforms", next).catch(toast.error);
  };

  return (
    <Section title={t("settings.integrations")}>
      <div className="flex items-center justify-between gap-6 py-4">
        <p className="text-xs leading-relaxed text-muted">{t("settings.integrationsHint")}</p>
        <Button size="sm" icon={<RefreshCw className="size-4" />} onClick={() => openDialog({ kind: "import" })}>
          {t("settings.scanNow")}
        </Button>
      </div>
      {SCANNABLE.map((p) => {
        const state = info?.states.find((s) => s.platformId === p);
        const caps = info?.adapters.find((a) => a.platformId === p)?.capabilities;
        const status = state?.status;
        return (
          <div key={p} className="py-3.5">
            <div className="flex items-center justify-between gap-6">
              <div className="flex min-w-0 items-center gap-3">
                <PlatformBadge platform={p} />
                <div className="min-w-0">
                  <p className="text-sm font-semibold">{t(`platforms.${p}` as TKey)}</p>
                  <p className="mt-0.5 truncate text-xs text-muted">
                    {status ? t(`settings.platformStatus.${status}` as TKey) : t("settings.notScanned")}
                    {state?.lastScanAt ? ` · ${t("settings.lastScan")}: ${formatRelative(state.lastScanAt, lang)}` : ""} ·{" "}
                    {t("settings.gamesInLibrary", { n: state?.gameCount ?? 0 })}
                  </p>
                </div>
              </div>
              <Toggle label={t(`platforms.${p}` as TKey)} checked={enabled(p)} onChange={(v) => toggle(p, v)} />
            </div>
            {caps && (
              <div className="mt-2 ml-15 flex flex-wrap gap-1">
                {(Object.keys(caps) as Array<keyof typeof caps>).map((k) => (
                  <span
                    key={k}
                    className={cn("rounded-md border px-1.5 py-px text-[10.5px]", caps[k] ? "border-success/30 bg-success/10 text-success" : "border-line text-muted line-through")}
                  >
                    {t(`settings.cap.${k}` as TKey)}
                  </span>
                ))}
              </div>
            )}
          </div>
        );
      })}
      <div className="py-4">
        <p className="text-sm font-medium">{t("settings.extraLibraries")}</p>
        <p className="mt-0.5 text-xs text-muted">{t("settings.extraLibrariesHint")}</p>
        <div className="mt-3 flex flex-wrap items-center gap-1.5">
          <ChipList
            mono
            items={values.steamExtraLibraries}
            onRemove={(p) => setSetting("steamExtraLibraries", values.steamExtraLibraries.filter((x) => x !== p)).catch(toast.error)}
          />
          <Button
            size="sm"
            variant="ghost"
            icon={<FolderPlus className="size-4" />}
            onClick={async () => {
              const dir = await pickFolder();
              if (dir && !values.steamExtraLibraries.includes(dir)) {
                setSetting("steamExtraLibraries", [...values.steamExtraLibraries, dir]).catch(toast.error);
              }
            }}
          >
            {t("settings.addFolder")}
          </Button>
        </div>
      </div>
      <p className="py-4 text-xs leading-relaxed text-muted">{t("settings.platformLimits")}</p>
    </Section>
  );
}

function SteamAccountSection() {
  const t = useT();
  const values = useSettings((s) => s.values);
  const setSetting = useSettings((s) => s.set);
  const [info, setInfo] = useState<IntegrationsInfo | null>(null);
  const [key, setKey] = useState("");
  const [saving, setSaving] = useState(false);

  const reload = () => api.integrationsInfo().then(setInfo).catch(() => setInfo(null));
  useEffect(() => {
    void reload();
  }, []);

  const saveKey = async (value: string | null) => {
    setSaving(true);
    try {
      await api.steamSetApiKey(value);
      setKey("");
      toast.success(value ? t("settings.keySaved") : t("settings.keyRemoved"));
      await reload();
      if (value) void api.enrichStart();
    } catch (e) {
      toast.error(e);
    } finally {
      setSaving(false);
    }
  };

  return (
    <Section title={t("settings.steamAccount")}>
      <Row label={t("settings.onlineMetadata")} hint={t("settings.onlineMetadataHint")}>
        <Toggle
          label={t("settings.onlineMetadata")}
          checked={values.onlineMetadata}
          onChange={(v) =>
            setSetting("onlineMetadata", v)
              .then(() => {
                if (v) void api.enrichStart();
              })
              .catch(toast.error)
          }
        />
      </Row>
      <Row label={t("settings.steamUser")} hint={info?.steamUsers.length ? t("settings.steamUserHint") : t("settings.noSteamUser")}>
        {info && info.steamUsers.length > 1 ? (
          <Select
            value={values.steamUserId ?? info.steamUser?.steamId64 ?? ""}
            onChange={(e) => setSetting("steamUserId", e.target.value || null).catch(toast.error)}
            className="w-56"
          >
            {info.steamUsers.map((u) => (
              <option key={u.steamId64} value={u.steamId64}>
                {u.personaName || u.steamId64}
              </option>
            ))}
          </Select>
        ) : (
          <span className="text-sm text-fg-2">{info?.steamUser?.personaName ?? "—"}</span>
        )}
      </Row>
      <div className="py-4">
        <div className="flex items-center justify-between gap-6">
          <div className="min-w-0">
            <p className="text-sm font-medium">{t("settings.apiKey")}</p>
            <p className="mt-0.5 text-xs leading-relaxed text-muted">{t("settings.apiKeyHint")}</p>
          </div>
          {info?.steamApiKeySet && (
            <span className="inline-flex shrink-0 items-center gap-1.5 text-xs text-success">
              <KeyRound className="size-3.5" /> {t("settings.keyStored")}
            </span>
          )}
        </div>
        <div className="mt-3 flex items-center gap-2">
          <TextInput
            type="password"
            autoComplete="off"
            spellCheck={false}
            value={key}
            onChange={(e) => setKey(e.target.value)}
            placeholder={info?.steamApiKeySet ? t("settings.apiKeyReplace") : t("settings.apiKeyPlaceholder")}
            className="flex-1 font-mono"
          />
          <Button size="sm" variant="primary" loading={saving} disabled={!key.trim()} onClick={() => void saveKey(key.trim())}>
            {t("common.save")}
          </Button>
          {info?.steamApiKeySet && (
            <Button size="sm" variant="ghost" disabled={saving} onClick={() => void saveKey(null)}>
              {t("common.remove")}
            </Button>
          )}
        </div>
        <p className="mt-2 text-[11.5px] leading-relaxed text-muted">{t("settings.apiKeySteps")}</p>
      </div>
      <Row label={t("settings.achievementsAutoSync")} hint={t("settings.achievementsAutoSyncHint")}>
        <Toggle label={t("settings.achievementsAutoSync")} checked={values.achievementsAutoSync} onChange={(v) => setSetting("achievementsAutoSync", v).catch(toast.error)} />
      </Row>
    </Section>
  );
}

function BackupSection() {
  const t = useT();
  const values = useSettings((s) => s.values);
  const setSetting = useSettings((s) => s.set);
  return (
    <Section title={t("backups.title")}>
      <Row label={t("backups.auto")} hint={t("backups.autoHint")}>
        <Toggle label={t("backups.auto")} checked={values.backupAuto} onChange={(v) => setSetting("backupAuto", v).catch(toast.error)} />
      </Row>
      <Row label={t("backups.keep")} hint={t("backups.keepHint")}>
        <Select value={values.backupKeep} onChange={(e) => setSetting("backupKeep", Number(e.target.value)).catch(toast.error)} className="w-28">
          {[5, 10, 20, 30].map((n) => (
            <option key={n} value={n}>
              {n}
            </option>
          ))}
        </Select>
      </Row>
      <Row label={t("backups.folder")} hint={values.backupDir ?? t("backups.defaultFolder")}>
        <div className="flex gap-2">
          <Button
            size="sm"
            icon={<FolderPlus className="size-4" />}
            onClick={async () => {
              const dir = await pickFolder();
              if (dir) setSetting("backupDir", dir).catch(toast.error);
            }}
          >
            {t("backups.chooseFolder")}
          </Button>
          {values.backupDir && (
            <Button size="sm" variant="ghost" onClick={() => setSetting("backupDir", null).catch(toast.error)}>
              {t("common.reset")}
            </Button>
          )}
        </div>
      </Row>
      <BackupSettings />
    </Section>
  );
}

function TrackingSection() {
  const t = useT();
  const values = useSettings((s) => s.values);
  const setSetting = useSettings((s) => s.set);
  const [input, setInput] = useState("");
  const add = () => {
    const v = input.trim();
    setInput("");
    if (!v || values.processExclusions.some((x) => x.toLowerCase() === v.toLowerCase())) return;
    setSetting("processExclusions", [...values.processExclusions, v]).catch(toast.error);
  };
  return (
    <Section title={t("settings.tracking")}>
      <Row label={t("settings.trackingEnabled")} hint={t("settings.trackingHint")}>
        <Toggle label={t("settings.trackingEnabled")} checked={values.trackingEnabled} onChange={(v) => setSetting("trackingEnabled", v).catch(toast.error)} />
      </Row>
      <div className="py-4">
        <p className="text-sm font-medium">{t("settings.exclusions")}</p>
        <p className="mt-0.5 text-xs leading-relaxed text-muted">{t("settings.exclusionsHint")}</p>
        <div className="mt-3 flex flex-wrap items-center gap-1.5">
          <ChipList
            mono
            items={values.processExclusions}
            onRemove={(p) => setSetting("processExclusions", values.processExclusions.filter((x) => x !== p)).catch(toast.error)}
          />
          <input
            value={input}
            onChange={(e) => setInput(e.target.value)}
            onKeyDown={(e) => e.key === "Enter" && add()}
            onBlur={add}
            maxLength={100}
            spellCheck={false}
            placeholder={t("settings.addExclusion")}
            className="h-7 w-40 rounded-lg border border-dashed border-line bg-transparent px-2.5 font-mono text-xs placeholder:font-sans placeholder:text-muted focus:border-accent focus:outline-none"
          />
        </div>
      </div>
    </Section>
  );
}

function UpdatesSection({ version }: { version: string | null }) {
  const t = useT();
  const lang = useLanguage();
  const values = useSettings((s) => s.values);
  const setSetting = useSettings((s) => s.set);
  const { status, available, checking, lastResult, error, installing, progress, check, install } = useUpdate();
  const configured = status?.configured ?? false;
  const percent = progress?.total ? Math.round((progress.downloaded / progress.total) * 100) : 0;
  return (
    <Section title={t("settings.updates")}>
      <Row label={t("settings.currentVersion")}>
        <span className="font-mono text-[13px] text-fg-2">{status?.currentVersion ?? version ?? "…"}</span>
      </Row>
      {!configured && <p className="py-4 text-xs leading-relaxed text-warning">{t("settings.notConfigured")}</p>}
      <Row label={t("settings.autoUpdate")} hint={t("settings.autoUpdateHint")}>
        <Toggle label={t("settings.autoUpdate")} checked={values.autoUpdateCheck} onChange={(v) => setSetting("autoUpdateCheck", v).catch(toast.error)} />
      </Row>
      <Row label={t("settings.autoInstall")} hint={t("settings.autoInstallHint")}>
        <Toggle
          label={t("settings.autoInstall")}
          checked={values.autoInstallUpdates}
          disabled={!values.autoUpdateCheck}
          onChange={(v) => setSetting("autoInstallUpdates", v).catch(toast.error)}
        />
      </Row>
      <div className="flex items-center justify-between gap-6 py-4">
        <p className="text-sm">
          {error ? (
            <span className="text-danger">{errorMessage(error, lang)}</span>
          ) : installing ? (
            percent > 0 && percent < 100 ? t("update.downloading", { percent }) : t("update.installing")
          ) : lastResult === "available" && available ? (
            <span className="text-accent-2">{t("settings.updateAvailable", { version: available.version })}</span>
          ) : lastResult === "upToDate" ? (
            <span className="text-success">{t("settings.upToDate")}</span>
          ) : null}
        </p>
        {available && lastResult === "available" ? (
          <Button size="sm" variant="primary" icon={<Download className="size-4" />} loading={installing} onClick={() => void install()}>
            {t("update.install")}
          </Button>
        ) : (
          <Button size="sm" icon={<RefreshCw className="size-4" />} loading={checking} disabled={!configured} onClick={() => void check(false)}>
            {t("settings.checkNow")}
          </Button>
        )}
      </div>
    </Section>
  );
}

/** Copies versions and non-personal settings – no keys, paths or game names. */
async function copyDiagnostics(info: AppInfo | null, values: Settings) {
  const safe = {
    version: info?.version,
    schema: info?.schemaVersion,
    language: values.language,
    theme: values.theme,
    tracking: values.trackingEnabled,
    onlineMetadata: values.onlineMetadata,
    disabledPlatforms: values.disabledPlatforms,
    closeToTray: values.closeToTray,
    startWithWindows: values.startWithWindows,
    autoUpdateCheck: values.autoUpdateCheck,
    autoInstallUpdates: values.autoInstallUpdates,
    userAgent: navigator.userAgent,
  };
  const integrations = await api.integrationsInfo().catch(() => null);
  const states = integrations?.states.map((s) => `${s.platformId}: ${s.status ?? "-"}`).join(", ");
  const text = `GAMEVAULT diagnostics\n${JSON.stringify(safe, null, 2)}\nplatforms: ${states ?? "?"}\n`;
  await navigator.clipboard.writeText(text);
}

/** Captures a key combination like Ctrl+Shift+G. */
function ShortcutInput({ value, onChange }: { value: string | null; onChange: (v: string | null) => void }) {
  const t = useT();
  const [recording, setRecording] = useState(false);
  return (
    <div className="flex items-center gap-2">
      <button
        type="button"
        onClick={() => setRecording(true)}
        onBlur={() => setRecording(false)}
        onKeyDown={(e) => {
          if (!recording) return;
          e.preventDefault();
          if (e.key === "Escape") return setRecording(false);
          const key = /^[a-z0-9]$/i.test(e.key) ? e.key.toUpperCase() : /^F([1-9]|1[0-2])$/.test(e.key) ? e.key : null;
          if (!key) return;
          const mods = [e.ctrlKey && "Ctrl", e.altKey && "Alt", e.shiftKey && "Shift", e.metaKey && "Super"].filter(Boolean) as string[];
          if (!mods.some((m) => m !== "Shift")) return;
          setRecording(false);
          onChange([...mods, key].join("+"));
        }}
        className={cn(
          "inline-flex h-8 min-w-36 items-center justify-center gap-2 rounded-lg border px-3 font-mono text-[12.5px]",
          recording ? "border-accent bg-accent/10 text-accent-2" : "border-line bg-bg-2",
        )}
      >
        <Keyboard className="size-3.5" />
        {recording ? t("settings.shortcutPress") : value ?? t("settings.shortcutOff")}
      </button>
      {value && (
        <Button size="sm" variant="ghost" onClick={() => onChange(null)}>
          {t("settings.shortcutDisable")}
        </Button>
      )}
    </div>
  );
}

function DesktopSection() {
  const t = useT();
  const values = useSettings((s) => s.values);
  const setSetting = useSettings((s) => s.set);
  const set = <K extends SettingKey>(key: K, value: Settings[K]) => {
    setSetting(key, value).catch(toast.error);
  };
  return (
    <Section title={t("settings.desktop")}>
      <Row label={t("settings.closeToTray")} hint={t("settings.closeToTrayHint")}>
        <Toggle label={t("settings.closeToTray")} checked={values.closeToTray} onChange={(v) => set("closeToTray", v)} />
      </Row>
      <Row label={t("settings.startWithWindows")} hint={t("settings.startWithWindowsHint")}>
        <Toggle label={t("settings.startWithWindows")} checked={values.startWithWindows} onChange={(v) => set("startWithWindows", v)} />
      </Row>
      <Row label={t("settings.startMinimized")} hint={t("settings.startMinimizedHint")}>
        <Toggle label={t("settings.startMinimized")} checked={values.startMinimized} disabled={!values.startWithWindows} onChange={(v) => set("startMinimized", v)} />
      </Row>
      <Row label={t("settings.shortcut")} hint={t("settings.shortcutHint")}>
        <ShortcutInput value={values.globalShortcut} onChange={(v) => set("globalShortcut", v)} />
      </Row>
      <Row label={t("settings.quitNow")} hint={t("settings.quitNowHint")}>
        <Button size="sm" disabled={!hasBackend} onClick={() => api.appQuit().catch(toast.error)}>
          {t("settings.quitNow")}
        </Button>
      </Row>
    </Section>
  );
}

function NotificationsSection() {
  const t = useT();
  const values = useSettings((s) => s.values);
  const setSetting = useSettings((s) => s.set);
  const items: { key: "notifyAchievements" | "notifySessionEnd" | "notifyUpdates" | "notifyBackups"; label: TKey }[] = [
    { key: "notifyAchievements", label: "settings.notify.achievements" },
    { key: "notifySessionEnd", label: "settings.notify.sessionEnd" },
    { key: "notifyUpdates", label: "settings.notify.updates" },
    { key: "notifyBackups", label: "settings.notify.backups" },
  ];
  return (
    <Section title={t("settings.notifications")}>
      {items.map((i) => (
        <Row key={i.key} label={t(i.label)}>
          <Toggle label={t(i.label)} checked={values[i.key]} onChange={(v) => setSetting(i.key, v).catch(toast.error)} />
        </Row>
      ))}
      <Row label={t("settings.notify.test")} hint={t("settings.notify.testHint")}>
        <Button size="sm" icon={<Bell className="size-4" />} disabled={!hasBackend} onClick={() => api.shellTestNotification().catch(toast.error)}>
          {t("settings.notify.testButton")}
        </Button>
      </Row>
    </Section>
  );
}

/** Shows whether the Epic launcher's catalog cache was found and which games it covers. */
function EpicCheck() {
  const t = useT();
  const [r, setR] = useState<Awaited<ReturnType<typeof api.epicCatalogStatus>> | null>(null);
  if (!r) {
    return (
      <Button size="sm" disabled={!hasBackend} onClick={() => api.epicCatalogStatus().then(setR).catch(toast.error)}>
        {t("settings.epicCheckButton")}
      </Button>
    );
  }
  const found = r.caches.filter((c) => c.exists);
  return (
    <div className="max-w-md text-right text-[12px] text-fg-2">
      <p>{found.length ? t("settings.epicCacheFound", { items: found.reduce((s, c) => s + c.items, 0) }) : t("settings.epicCacheMissing")}</p>
      <p>{t("settings.epicMatched", { matched: r.matched, total: r.epicGames })}</p>
      {r.unmatched.length > 0 && <p className="text-muted">{t("settings.epicUnmatched", { titles: r.unmatched.join(", ") })}</p>}
    </div>
  );
}
