import { useCallback, useEffect, useMemo, useState } from "react";
import {
  AlertTriangle,
  AppWindow,
  Box,
  ChevronRight,
  Download,
  FolderOpen,
  FolderPlus,
  Pickaxe,
  Play,
  RefreshCw,
  Search,
  Trash2,
  X,
} from "lucide-react";
import { useLanguage, useT } from "../i18n";
import { api, pickFiles, pickFolder } from "../lib/api";
import { useFileDrop } from "../lib/drop";
import { modErrorText } from "../lib/mods";
import { cn, formatBytes, formatRelative } from "../lib/format";
import { toast } from "../stores/toast";
import type { Language, MinecraftMod, MinecraftOverview, MinecraftProfile } from "../types/api";
import { Badge } from "../components/ui/Feedback";
import { Button } from "../components/ui/Button";
import { Toggle } from "../components/ui/Form";
import { ConfirmDialog, Modal } from "../components/ui/Modal";

type Filter = "all" | "on" | "off" | "issues";

export function MinecraftPage() {
  const t = useT();
  const lang = useLanguage();
  const [o, setO] = useState<MinecraftOverview | null>(null);
  const [loading, setLoading] = useState(false);
  const [selected, setSelected] = useState<string | null>(null);
  const [dirs, setDirs] = useState<string[]>([]);
  const [dropped, setDropped] = useState<string[] | null>(null);

  const load = useCallback(async () => {
    setLoading(true);
    try {
      const r = await api.minecraftOverview();
      setO(r);
      setSelected((cur) => (cur && r.profiles.some((p) => p.id === cur) ? cur : (r.profiles[0]?.id ?? null)));
      setDirs(await api.minecraftDirs());
    } catch (e) {
      toast.error(e);
    } finally {
      setLoading(false);
    }
  }, []);
  useEffect(() => void load(), [load]);

  const profile = o?.profiles.find((p) => p.id === selected) ?? null;
  const [collapsed, setCollapsed] = useState<Set<string>>(new Set());
  /** Profiles per launcher, inside a launcher per section (NoRisk: own, server, mod packs …). */
  const groups = useMemo(() => {
    if (!o) return [];
    return o.clients
      .map((c) => {
        const profiles = o.profiles.filter((p) => p.client === c.key);
        const sections = new Map<string, MinecraftProfile[]>();
        for (const p of profiles) {
          const k = p.group ?? "";
          sections.set(k, [...(sections.get(k) ?? []), p]);
        }
        // Own profiles first, then the launcher's sections.
        const ordered = [...sections.entries()].sort((a, b) => (a[0] === "" ? -1 : b[0] === "" ? 1 : a[0].localeCompare(b[0])));
        return { key: c.key, name: c.name, exe: c.exe, profiles, sections: ordered };
      })
      .filter((g) => g.profiles.length > 0);
  }, [o]);
  const dragging = useFileDrop((paths) => setDropped(paths), dropped == null && profile?.modsDir != null);

  const addDir = async () => {
    const d = await pickFolder();
    if (!d) return;
    try {
      await api.minecraftDirAdd(d);
      await load();
    } catch (e) {
      toast.error(e);
    }
  };

  return (
    <div className="mx-auto max-w-6xl pb-12">
      <header className="mb-6 flex flex-wrap items-end justify-between gap-4">
        <div>
          <h1 className="flex items-center gap-2.5 text-[26px] font-bold tracking-tight">
            <Pickaxe className="size-6 text-accent" /> {t("minecraft.title")}
          </h1>
          <p className="mt-1 text-sm text-fg-2">{t("minecraft.subtitle")}</p>
        </div>
        <div className="flex gap-2">
          <Button icon={<FolderPlus className="size-4" />} onClick={() => void addDir()}>
            {t("minecraft.addDir")}
          </Button>
          <Button variant="primary" icon={<RefreshCw className="size-4" />} loading={loading} onClick={() => void load()}>
            {t("minecraft.rescan")}
          </Button>
        </div>
      </header>

      {o && o.profiles.length === 0 ? (
        <div className="rounded-xl border border-dashed border-line px-6 py-14 text-center">
          <Box className="mx-auto size-8 text-muted" />
          <p className="mt-3 text-sm text-fg-2">{t("minecraft.none")}</p>
          <p className="mx-auto mt-2 max-w-lg text-xs text-muted">{t("minecraft.noneHint")}</p>
        </div>
      ) : (
        <div className="grid grid-cols-1 gap-6 lg:grid-cols-[300px_1fr]">
          <aside className="space-y-3">
            {groups.map((g) => {
              const open = !collapsed.has(g.key);
              return (
                <div key={g.key} className="rounded-xl border border-line bg-card/60">
                  <button
                    type="button"
                    onClick={() => {
                      const next = new Set(collapsed);
                      if (open) next.add(g.key);
                      else next.delete(g.key);
                      setCollapsed(next);
                    }}
                    className="flex w-full items-center gap-2 px-3 py-2.5 text-left"
                  >
                    <ChevronRight className={cn("size-4 text-muted transition-transform", open && "rotate-90")} />
                    <span className={cn("size-1.5 rounded-full", g.exe ? "bg-success" : "bg-muted")} title={g.exe ?? t("minecraft.noExe")} />
                    <span className="min-w-0 flex-1 truncate text-[13px] font-semibold">{g.name}</span>
                    <span className="rounded-full bg-elevated px-2 py-0.5 text-[11px] text-fg-2 tabular-nums">{g.profiles.length}</span>
                  </button>
                  {open && (
                    <div className="space-y-0.5 px-1.5 pb-1.5">
                      {g.sections.map(([section, list]) => (
                        <div key={section || "-"}>
                          {section && <p className="px-2 pt-2 pb-1 text-[10px] font-semibold tracking-wider text-muted uppercase">{section}</p>}
                          {list.map((p) => (
                            <button
                              key={p.id}
                              type="button"
                              onClick={() => setSelected(p.id)}
                              className={cn(
                                "flex w-full items-start gap-2.5 rounded-lg px-2.5 py-2 text-left",
                                selected === p.id ? "bg-accent/12" : "hover:bg-elevated/60",
                              )}
                            >
                              <Box className={cn("mt-0.5 size-4 shrink-0", selected === p.id ? "text-accent" : "text-muted")} />
                              <span className="min-w-0 flex-1">
                                <span className="block truncate text-[13px] font-medium">{p.name}</span>
                                <span className="block truncate text-[11px] text-muted">
                                  {[p.version, p.loader, p.modsDir || p.managedMods ? t("minecraft.modsN", { n: p.mods + p.managedMods }) : null].filter(Boolean).join(" · ") || "–"}
                                </span>
                              </span>
                            </button>
                          ))}
                        </div>
                      ))}
                    </div>
                  )}
                </div>
              );
            })}
          </aside>
          {profile && <ProfileView key={profile.id} p={profile} lang={lang} onChanged={() => void load()} />}
        </div>
      )}

      {dirs.length > 0 && (
        <section className="mt-8">
          <p className="mb-2 text-[11px] font-semibold tracking-wider text-muted uppercase">{t("minecraft.extraDirs")}</p>
          <ul className="space-y-1">
            {dirs.map((d) => (
              <li key={d} className="flex items-center gap-2 rounded-lg border border-line bg-card px-3 py-1.5 font-mono text-[12px]">
                <span className="min-w-0 flex-1 truncate">{d}</span>
                <button
                  type="button"
                  title={t("common.remove")}
                  className="rounded p-1 text-muted hover:text-danger"
                  onClick={() => api.minecraftDirRemove(d).then(load).catch(toast.error)}
                >
                  <X className="size-3.5" />
                </button>
              </li>
            ))}
          </ul>
        </section>
      )}
      <p className="mt-6 text-[11px] leading-relaxed text-muted">{t("minecraft.safety")}</p>

      {dragging && profile && (
        <div className="pointer-events-none fixed inset-0 z-[80] flex items-center justify-center bg-[var(--gv-overlay)] backdrop-blur-[2px]">
          <div className="gv-pop-in rounded-2xl border-2 border-dashed border-accent bg-card/90 px-10 py-8 text-center shadow-gv">
            <Download className="mx-auto size-9 text-accent" />
            <p className="mt-3 text-lg font-semibold">{t("minecraft.dropTitle", { name: profile.name })}</p>
            <p className="mt-1 text-xs text-fg-2">{t("minecraft.dropText")}</p>
          </div>
        </div>
      )}
      {dropped && profile && (
        <InstallConfirm
          profile={profile}
          paths={dropped}
          onClose={() => setDropped(null)}
          onDone={() => {
            setDropped(null);
            void load();
          }}
        />
      )}
    </div>
  );
}

function InstallConfirm({ profile, paths, onClose, onDone }: { profile: MinecraftProfile; paths: string[]; onClose: () => void; onDone: () => void }) {
  const t = useT();
  const [busy, setBusy] = useState(false);
  const run = async () => {
    setBusy(true);
    try {
      const names = await api.minecraftInstallMods(profile.id, paths);
      toast.success(t("minecraft.installed", { n: names.length, name: profile.name }));
      onDone();
    } catch (e) {
      const text = modErrorText(e, t);
      if (text) toast.error(text);
      else toast.error(e);
      setBusy(false);
    }
  };
  return (
    <Modal
      open
      onClose={onClose}
      title={t("minecraft.installTitle", { name: profile.name })}
      footer={
        <>
          <Button onClick={onClose}>{t("common.cancel")}</Button>
          <Button variant="primary" loading={busy} onClick={() => void run()}>
            {t("minecraft.install")}
          </Button>
        </>
      }
    >
      <ul className="mb-3 space-y-1 text-[12.5px]">
        {paths.map((p) => (
          <li key={p} className="truncate font-mono text-fg-2" title={p}>
            {p.split(/[\\/]/).pop()}
          </li>
        ))}
      </ul>
      {profile.sharedWith.length > 0 && (
        <p className="mb-2 flex items-start gap-1.5 text-[12px] text-warning">
          <AlertTriangle className="mt-px size-3.5 shrink-0" />
          {t("minecraft.sharedWarn", { list: profile.sharedWith.join(", ") })}
        </p>
      )}
      <p className="text-xs text-muted">{t("minecraft.installHint")}</p>
    </Modal>
  );
}

function ProfileView({ p, lang, onChanged }: { p: MinecraftProfile; lang: Language; onChanged: () => void }) {
  const t = useT();
  const [mods, setMods] = useState<MinecraftMod[] | null>(null);
  const [query, setQuery] = useState("");
  const [filter, setFilter] = useState<Filter>("all");
  const [picked, setPicked] = useState<Set<string>>(new Set());
  const [busy, setBusy] = useState(false);
  const [sharedOk, setSharedOk] = useState(p.sharedWith.length === 0);
  const [askShared, setAskShared] = useState<(() => void) | null>(null);
  const [remove, setRemove] = useState<MinecraftMod | null>(null);
  const [adding, setAdding] = useState<string[] | null>(null);

  const reload = useCallback(() => {
    if (!p.modsDir) return setMods([]);
    api.minecraftMods(p.id).then(setMods).catch((e) => {
      toast.error(e);
      setMods([]);
    });
  }, [p.id, p.modsDir]);
  useEffect(reload, [reload]);

  const visible = useMemo(() => {
    const q = query.trim().toLowerCase();
    return (mods ?? []).filter(
      (m) =>
        (filter === "all" || (filter === "on" ? m.enabled : filter === "off" ? !m.enabled : m.issues.length > 0)) &&
        (!q || m.file.toLowerCase().includes(q) || m.meta?.name?.toLowerCase().includes(q) || m.meta?.id?.toLowerCase().includes(q)),
    );
  }, [mods, query, filter]);

  /** Runs a change – after one confirmation if other profiles share this mods folder. */
  const guarded = (fn: () => void) => {
    if (sharedOk) fn();
    else setAskShared(() => fn);
  };

  const setEnabled = (files: string[], enabled: boolean) =>
    guarded(async () => {
      setBusy(true);
      try {
        await api.minecraftSetModsEnabled(p.id, files, enabled);
        setPicked(new Set());
      } catch (e) {
        toast.error(e);
      } finally {
        setBusy(false);
        reload();
        onChanged();
      }
    });

  const launch = async (launcherOnly = false) => {
    try {
      const mode = await api.minecraftLaunch(p.id, launcherOnly);
      toast.success(
        launcherOnly
          ? t("minecraft.launcherOpenedOnly", { launcher: p.launcher })
          : mode === "direct"
          ? t("minecraft.started", { name: p.name })
          : mode === "preselected"
            ? t("minecraft.preselected", { name: p.name })
            : t("minecraft.launcherOpened", { name: p.name }),
      );
    } catch (e) {
      const reason = (e as { reason?: string })?.reason;
      toast.error(reason === "no_launcher" ? t("minecraft.noLauncher") : e);
    }
  };

  const issuesN = (mods ?? []).filter((m) => m.issues.length > 0).length;

  return (
    <section className="min-w-0 overflow-hidden rounded-xl border border-line bg-card">
      <div className="flex flex-wrap items-start justify-between gap-3 border-b border-line px-5 py-4">
        <div className="min-w-0">
          <h2 className="truncate text-xl font-bold tracking-tight">{p.name}</h2>
          <div className="mt-1.5 flex flex-wrap gap-1.5">
            <Badge>{p.launcher}</Badge>
            {p.version && <Badge tone="accent">Minecraft {p.version}</Badge>}
            {p.loader && (
              <Badge tone="accent">
                {p.loader}
                {p.loaderVersion ? ` ${p.loaderVersion}` : ""}
              </Badge>
            )}
            {p.lastPlayed && <Badge>{t("minecraft.lastPlayed", { when: formatRelative(p.lastPlayed, lang) })}</Badge>}
          </div>
        </div>
        <div className="flex gap-2">
          <Button size="sm" icon={<FolderOpen className="size-4" />} onClick={() => api.minecraftOpenFolder(p.id).catch(toast.error)}>
            {t("minecraft.openFolder")}
          </Button>
          {p.launchDirect || p.preselect ? (
            <>
              <Button size="sm" icon={<AppWindow className="size-4" />} disabled={!p.launchable} onClick={() => void launch(true)}>
                {t("minecraft.onlyLauncher")}
              </Button>
              <Button size="sm" variant="primary" icon={<Play className="size-4" />} disabled={!p.launchable} onClick={() => void launch()}>
                {t("minecraft.start")}
              </Button>
            </>
          ) : (
            <Button size="sm" variant="primary" icon={<AppWindow className="size-4" />} disabled={!p.launchable} onClick={() => void launch(true)}>
              {t("minecraft.openLauncher")}
            </Button>
          )}
        </div>
      </div>

      <div className="space-y-4 p-5">
        {p.launchDirect && (p.client === "norisk" || p.client === "modrinth") && (
          <p className="text-[11.5px] text-muted">{t(p.client === "norisk" ? "minecraft.noriskDirect" : "minecraft.modrinthDirect")}</p>
        )}
        {!p.launchDirect && p.preselect && <p className="text-[11.5px] text-muted">{t("minecraft.preselectHint", { name: p.name })}</p>}
        {!p.launchDirect && !p.preselect && p.launchable && <p className="text-[11.5px] text-muted">{t("minecraft.launcherOnly", { launcher: p.launcher, name: p.name })}</p>}
        {!p.launchable && <p className="text-[11.5px] text-muted">{t("minecraft.noLauncher")}</p>}
        <p className="truncate font-mono text-[11px] text-muted" title={p.gameDir}>
          {p.gameDir}
        </p>
        {p.sharedWith.length > 0 && (
          <p className="flex items-start gap-1.5 rounded-lg border border-warning/40 bg-warning/6 px-3 py-2 text-[12px] text-warning">
            <AlertTriangle className="mt-px size-3.5 shrink-0" />
            {t("minecraft.sharedWarn", { list: p.sharedWith.join(", ") })}
          </p>
        )}

        {!p.modsDir ? (
          <p className="py-8 text-center text-sm text-muted">{t("minecraft.noModsDir")}</p>
        ) : (
          <>
            <div className="flex flex-wrap items-center gap-2">
              <div className="relative min-w-48 flex-1">
                <Search className="pointer-events-none absolute top-1/2 left-2.5 size-3.5 -translate-y-1/2 text-muted" />
                <input
                  value={query}
                  onChange={(e) => setQuery(e.target.value)}
                  placeholder={t("minecraft.search")}
                  className="h-8 w-full rounded-lg border border-line bg-bg-2 pr-2 pl-8 text-[12.5px] outline-none focus:border-accent"
                />
              </div>
              <div className="flex gap-0.5 rounded-lg border border-line bg-bg-2 p-0.5">
                {(["all", "on", "off", "issues"] as Filter[]).map((f) => (
                  <button
                    key={f}
                    type="button"
                    onClick={() => setFilter(f)}
                    className={cn("rounded-md px-3 py-1 text-xs", filter === f ? "bg-elevated text-fg" : "text-muted hover:text-fg")}
                  >
                    {t(`minecraft.filter.${f}`)}
                    {f === "issues" && issuesN > 0 && ` (${issuesN})`}
                  </button>
                ))}
              </div>
              <Button
                size="sm"
                icon={<Download className="size-4" />}
                onClick={async () => {
                  const files = await pickFiles(t("minecraft.modFiles"), ["jar", "zip", "7z", "rar"]);
                  if (files.length) setAdding(files);
                }}
              >
                {t("minecraft.addMods")}
              </Button>
            </div>

            {picked.size > 0 && (
              <div className="flex items-center gap-2 rounded-lg border border-accent/30 bg-accent/6 px-3 py-2 text-[12.5px]">
                <span className="flex-1">{t("minecraft.picked", { n: picked.size })}</span>
                <Button size="sm" disabled={busy} onClick={() => setEnabled([...picked], true)}>
                  {t("minecraft.enable")}
                </Button>
                <Button size="sm" disabled={busy} onClick={() => setEnabled([...picked], false)}>
                  {t("minecraft.disable")}
                </Button>
                <Button size="sm" variant="ghost" onClick={() => setPicked(new Set())}>
                  {t("common.cancel")}
                </Button>
              </div>
            )}

            {mods == null ? null : visible.length === 0 ? (
              <p className="py-10 text-center text-sm text-muted">{mods.length ? t("minecraft.noMatch") : t("minecraft.noMods")}</p>
            ) : (
              <ul className="divide-y divide-line/60 rounded-lg border border-line">
                <li className="flex items-center gap-3 bg-bg-2/40 px-3 py-1.5 text-[11px] text-muted">
                  <input
                    type="checkbox"
                    className="accent-[var(--gv-accent)]"
                    aria-label={t("minecraft.pickAll")}
                    checked={visible.length > 0 && visible.every((m) => picked.has(m.file))}
                    onChange={(e) => setPicked(e.target.checked ? new Set(visible.map((m) => m.file)) : new Set())}
                  />
                  <span className="flex-1">{t("minecraft.count", { on: mods.filter((m) => m.enabled).length, total: mods.length })}</span>
                </li>
                {visible.map((m) => (
                  <li key={m.file} className="flex items-center gap-3 px-3 py-2">
                    <input
                      type="checkbox"
                      className="accent-[var(--gv-accent)]"
                      aria-label={m.file}
                      checked={picked.has(m.file)}
                      disabled={m.managed}
                      onChange={(e) => {
                        const next = new Set(picked);
                        if (e.target.checked) next.add(m.file);
                        else next.delete(m.file);
                        setPicked(next);
                      }}
                    />
                    <Toggle label={m.file} checked={m.enabled} disabled={busy || m.managed} onChange={(v) => setEnabled([m.file], v)} />
                    <div className="min-w-0 flex-1">
                      <p className={cn("truncate text-[13px] font-medium", !m.enabled && "text-muted")}>
                        {m.meta?.name ?? m.file.replace(/\.disabled$/i, "")}
                        {m.meta?.version && <span className="ml-2 text-[11px] font-normal text-fg-2">v{m.meta.version}</span>}
                      </p>
                      <p className="truncate text-[11px] text-muted">
                        {m.meta ? `${m.meta.loader}${m.meta.minecraft ? ` · MC ${m.meta.minecraft}` : ""} · ` : `${t("minecraft.noMeta")} · `}
                        {m.file}
                      </p>
                      {m.managed && <p className="text-[11px] text-fg-2">{t("minecraft.managed", { launcher: p.launcher })}</p>}
                      {m.issues.map((i) => (
                        <p key={i} className="flex items-center gap-1 text-[11px] text-warning">
                          <AlertTriangle className="size-3" /> {t(`minecraft.issue.${i}`, { loader: m.meta?.loader ?? "", profile: p.loader ?? "" })}
                        </p>
                      ))}
                    </div>
                    <span className="w-16 shrink-0 text-right text-[11px] text-muted tabular-nums">{formatBytes(m.sizeBytes, lang)}</span>
                    <button type="button" title={t("minecraft.remove")} disabled={m.managed} className="rounded p-1.5 text-muted hover:bg-elevated hover:text-danger disabled:opacity-30" onClick={() => setRemove(m)}>
                      <Trash2 className="size-4" />
                    </button>
                  </li>
                ))}
              </ul>
            )}
          </>
        )}
      </div>

      <ConfirmDialog
        open={askShared != null}
        title={t("minecraft.sharedTitle")}
        text={t("minecraft.sharedText", { list: p.sharedWith.join(", ") })}
        confirmLabel={t("minecraft.sharedOk")}
        onConfirm={() => {
          setSharedOk(true);
          const fn = askShared;
          setAskShared(null);
          fn?.();
        }}
        onClose={() => setAskShared(null)}
      />
      <ConfirmDialog
        open={remove != null}
        title={t("minecraft.removeTitle")}
        text={t("minecraft.removeText", { name: remove?.meta?.name ?? remove?.file ?? "" })}
        confirmLabel={t("minecraft.remove")}
        danger
        onConfirm={async () => {
          if (!remove) return;
          try {
            await api.minecraftRemoveMod(p.id, remove.file);
            toast.success(t("minecraft.removed"));
          } catch (e) {
            toast.error(e);
          }
          setRemove(null);
          reload();
          onChanged();
        }}
        onClose={() => setRemove(null)}
      />
      {adding && (
        <InstallConfirm
          profile={p}
          paths={adding}
          onClose={() => setAdding(null)}
          onDone={() => {
            setAdding(null);
            reload();
            onChanged();
          }}
        />
      )}
    </section>
  );
}
