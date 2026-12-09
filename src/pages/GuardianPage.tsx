// GAMEVAULT Guardian (Phase 11): registered applications, change detection,
// snapshots and safe recovery. Scans only read; every repair needs a confirmation.

import { useCallback, useEffect, useMemo, useState, type ReactNode } from "react";
import {
  AlertTriangle,
  Camera,
  CheckCircle2,
  CircleHelp,
  FileWarning,
  FolderOpen,
  FolderSearch,
  History,
  Loader2,
  Plus,
  RefreshCw,
  RotateCcw,
  ScanSearch,
  ShieldCheck,
  ShieldQuestion,
  Square,
  Trash2,
  Wrench,
} from "lucide-react";
import { useLanguage, useT, type TKey } from "../i18n";
import { api, onEvent, pickFolder } from "../lib/api";
import { cn, formatBytes, formatDate, formatRelative } from "../lib/format";
import { toast } from "../stores/toast";
import type { GuardianApp, GuardianDiff, GuardianEvent, GuardianPending, GuardianProgress, GuardianSnapshot, GuardianState, GuardianSuggestion } from "../types/api";
import { Button } from "../components/ui/Button";
import { Segmented, TextInput, Toggle } from "../components/ui/Form";
import { ConfirmDialog, Modal } from "../components/ui/Modal";

const STATE_STYLE: Record<GuardianState | "info", { tone: string; icon: ReactNode }> = {
  ok: { tone: "text-success bg-success/12 border-success/25", icon: <CheckCircle2 className="size-3.5" /> },
  update: { tone: "text-info bg-info/12 border-info/25", icon: <RefreshCw className="size-3.5" /> },
  changed: { tone: "text-fg-2 bg-elevated border-line", icon: <FileWarning className="size-3.5" /> },
  suspicious: { tone: "text-warning bg-warning/12 border-warning/30", icon: <AlertTriangle className="size-3.5" /> },
  missing: { tone: "text-danger bg-danger/12 border-danger/30", icon: <AlertTriangle className="size-3.5" /> },
  unknown: { tone: "text-muted bg-elevated border-line", icon: <ShieldQuestion className="size-3.5" /> },
  info: { tone: "text-muted bg-elevated border-line", icon: <CircleHelp className="size-3.5" /> },
};

export function StateBadge({ state }: { state: GuardianState | "info" }) {
  const t = useT();
  const s = STATE_STYLE[state] ?? STATE_STYLE.unknown;
  return (
    <span className={cn("inline-flex shrink-0 items-center gap-1 rounded-md border px-1.5 py-0.5 text-[11px] font-medium", s.tone)}>
      {s.icon}
      {t(`guardian.state.${state}` as TKey)}
    </span>
  );
}

export function GuardianPage() {
  const t = useT();
  const lang = useLanguage();
  const [apps, setApps] = useState<GuardianApp[] | null>(null);
  const [events, setEvents] = useState<GuardianEvent[]>([]);
  const [progress, setProgress] = useState<GuardianProgress | null>(null);
  const [running, setRunning] = useState(false);
  const [adding, setAdding] = useState(false);
  const [open, setOpen] = useState<number | null>(null);

  const reload = useCallback(() => {
    api.guardianList().then(setApps).catch(() => setApps([]));
    api.guardianEvents(null).then(setEvents).catch(() => setEvents([]));
  }, []);

  useEffect(() => {
    reload();
    api.guardianRunning().then(setRunning).catch(() => undefined);
    const stops: Array<() => void> = [];
    void onEvent<GuardianProgress>("gv://guardian", (p) => {
      setRunning(true);
      setProgress(p);
    }).then((s) => stops.push(s));
    void onEvent<{ cancelled: boolean }>("gv://guardian-done", (d) => {
      setRunning(false);
      setProgress(null);
      if (d.cancelled) toast.info(t("guardian.cancelled"));
      reload();
    }).then((s) => stops.push(s));
    return () => stops.forEach((s) => s());
  }, [reload, t]);

  const scan = async (appId: number | null, kind: "quick" | "deep" | "full") => {
    try {
      await api.guardianScan(appId, kind);
      setRunning(true);
    } catch (e) {
      toast.error(e);
    }
  };

  const counts = useMemo(() => {
    const a = apps ?? [];
    return {
      ok: a.filter((x) => x.state === "ok" || x.state === "update" || x.state === "changed").length,
      bad: a.filter((x) => x.state === "suspicious" || x.state === "missing").length,
      last: a.map((x) => x.lastScanAt).filter(Boolean).sort().pop() ?? null,
    };
  }, [apps]);
  const current = apps?.find((a) => a.id === open) ?? null;

  return (
    <div className="mx-auto max-w-6xl space-y-8 pb-12">
      <header className="flex flex-wrap items-end justify-between gap-4">
        <div>
          <h1 className="text-[26px] font-bold tracking-tight">{t("guardian.title")}</h1>
          <p className="mt-1 max-w-2xl text-sm text-fg-2">{t("guardian.subtitle")}</p>
        </div>
        <div className="flex flex-wrap gap-2">
          <Button icon={<ScanSearch className="size-4" />} disabled={running || !apps?.length} onClick={() => void scan(null, "quick")} title={t("guardian.quickHint")}>
            {t("guardian.quick")}
          </Button>
          <Button icon={<ShieldCheck className="size-4" />} disabled={running || !apps?.length} onClick={() => void scan(null, "full")} title={t("guardian.fullHint")}>
            {t("guardian.full")}
          </Button>
          <Button variant="primary" icon={<Plus className="size-4" />} onClick={() => setAdding(true)}>
            {t("guardian.add")}
          </Button>
        </div>
      </header>

      {running && (
        <div className="flex flex-wrap items-center gap-4 rounded-xl border border-accent/30 bg-accent/8 px-5 py-3 text-sm">
          <Loader2 className="size-4 animate-spin text-accent" />
          <div className="min-w-60 flex-1">
            <p className="font-medium">
              {progress ? t("guardian.scanning", { name: progress.appName, i: progress.index + 1, n: progress.count }) : t("guardian.starting")}
            </p>
            {progress && progress.total > 0 && (
              <div className="mt-1.5 h-1.5 overflow-hidden rounded-full bg-bg-2">
                <div className="h-full rounded-full bg-accent transition-[width]" style={{ width: `${(progress.done / progress.total) * 100}%` }} />
              </div>
            )}
          </div>
          {progress && (
            <span className="text-xs text-fg-2 tabular-nums">
              {progress.done.toLocaleString(lang)} / {progress.total.toLocaleString(lang)} {t("guardian.files")}
            </span>
          )}
          <Button size="sm" variant="danger" icon={<Square className="size-3.5" />} onClick={() => api.guardianCancel().catch(toast.error)}>
            {t("common.cancel")}
          </Button>
        </div>
      )}

      <div className="grid grid-cols-1 gap-3 sm:grid-cols-3">
        <Tile icon={<ShieldCheck />} label={t("guardian.tiles.apps")} value={String(apps?.length ?? "…")} />
        <Tile icon={<CheckCircle2 />} label={t("guardian.tiles.ok")} value={String(counts.ok)} good={counts.ok > 0 && counts.bad === 0} />
        <Tile
          icon={<AlertTriangle />}
          label={t("guardian.tiles.issues")}
          value={String(counts.bad)}
          warn={counts.bad > 0}
          sub={counts.last ? t("guardian.tiles.lastScan", { when: formatRelative(counts.last, lang) }) : undefined}
        />
      </div>

      <section>
        <h2 className="mb-3 text-[17px] font-semibold">{t("guardian.apps")}</h2>
        {apps && apps.length === 0 ? (
          <div className="rounded-xl border border-dashed border-line bg-card/50 px-6 py-10 text-center">
            <ShieldCheck className="mx-auto mb-3 size-8 text-accent" />
            <p className="font-medium">{t("guardian.emptyTitle")}</p>
            <p className="mx-auto mt-1 max-w-lg text-sm text-fg-2">{t("guardian.emptyText")}</p>
            <Button className="mt-4" variant="primary" icon={<Plus className="size-4" />} onClick={() => setAdding(true)}>
              {t("guardian.add")}
            </Button>
          </div>
        ) : (
          <div className="grid grid-cols-1 gap-3 lg:grid-cols-2">
            {apps?.map((a) => (
              <button
                key={a.id}
                type="button"
                onClick={() => setOpen(a.id)}
                className="group flex flex-col gap-2 rounded-xl border border-line bg-card p-4 text-left transition-colors hover:border-line-strong"
              >
                <div className="flex items-start gap-3">
                  <div className="min-w-0 flex-1">
                    <p className="truncate text-[15px] font-semibold group-hover:text-accent-2">{a.name}</p>
                    <p className="truncate text-[11px] text-muted" title={a.path}>
                      {a.path}
                    </p>
                  </div>
                  <StateBadge state={a.state} />
                </div>
                <div className="flex flex-wrap gap-x-4 gap-y-1 text-xs text-fg-2">
                  <span>{t("guardian.filesN", { n: a.files.toLocaleString(lang) })}</span>
                  <span>{formatBytes(a.bytes, lang)}</span>
                  {a.version && <span>v{a.version}</span>}
                  <span className="text-muted">{a.lastScanAt ? t("guardian.checked", { when: formatRelative(a.lastScanAt, lang) }) : t("guardian.neverChecked")}</span>
                </div>
                {a.pending > 0 && <p className="text-xs text-warning">{t("guardian.pendingN", { n: a.pending })}</p>}
              </button>
            ))}
          </div>
        )}
      </section>

      <section className="rounded-xl border border-line bg-card p-5">
        <h2 className="mb-3 flex items-center gap-2 text-[15px] font-semibold">
          <History className="size-4 text-accent" />
          {t("guardian.history")}
        </h2>
        <EventList events={events.slice(0, 15)} showApp />
      </section>

      <AddDialog open={adding} onClose={() => setAdding(false)} onAdded={reload} />
      {current && <AppDetail app={current} running={running} onClose={() => setOpen(null)} onChanged={reload} onScan={(k) => void scan(current.id, k)} />}
    </div>
  );
}

function Tile({ icon, label, value, good, warn, sub }: { icon: ReactNode; label: string; value: string; good?: boolean; warn?: boolean; sub?: string }) {
  return (
    <div className="flex items-center gap-3 rounded-xl border border-line bg-card px-4 py-3">
      <div className={cn("grid size-9 place-items-center rounded-lg [&>svg]:size-4.5", warn ? "bg-warning/12 text-warning" : good ? "bg-success/12 text-success" : "bg-elevated text-fg-2")}>{icon}</div>
      <div className="min-w-0">
        <p className="text-[11px] text-muted">{label}</p>
        <p className="truncate text-[15px] font-semibold">{value}</p>
        {sub && <p className="truncate text-[11px] text-muted">{sub}</p>}
      </div>
    </div>
  );
}

function EventList({ events, showApp }: { events: GuardianEvent[]; showApp?: boolean }) {
  const t = useT();
  const lang = useLanguage();
  if (events.length === 0) return <p className="py-4 text-center text-sm text-muted">{t("guardian.noEvents")}</p>;
  return (
    <ul className="divide-y divide-line/70 text-sm">
      {events.map((e) => (
        <li key={e.id} className="flex flex-wrap items-center gap-3 py-2">
          <StateBadge state={e.verdict} />
          <span className="font-medium">{t(`guardian.kind.${e.kind}` as TKey)}</span>
          {showApp && <span className="text-fg-2">{e.appName}</span>}
          {(e.added > 0 || e.removed > 0 || e.changed > 0) && (
            <span className="text-xs text-muted tabular-nums">{t("guardian.counts", { a: e.added, r: e.removed, c: e.changed })}</span>
          )}
          <span className="ml-auto text-xs text-muted">{new Date(e.at).toLocaleString(lang, { dateStyle: "short", timeStyle: "short" })}</span>
        </li>
      ))}
    </ul>
  );
}

function AddDialog({ open, onClose, onAdded }: { open: boolean; onClose: () => void; onAdded: () => void }) {
  const t = useT();
  const [tab, setTab] = useState<"games" | "folder">("games");
  const [suggestions, setSuggestions] = useState<GuardianSuggestion[]>([]);
  const [name, setName] = useState("");
  const [path, setPath] = useState("");
  const [busy, setBusy] = useState(false);

  useEffect(() => {
    if (open) api.guardianSuggestions().then(setSuggestions).catch(() => setSuggestions([]));
  }, [open]);

  const register = async (n: string, p: string, gameId: number | null) => {
    setBusy(true);
    try {
      await api.guardianRegister(n, p, gameId);
      toast.success(t("guardian.added", { name: n }));
      onAdded();
      onClose();
      setName("");
      setPath("");
    } catch (e) {
      toast.error(e);
    } finally {
      setBusy(false);
    }
  };

  return (
    <Modal open={open} onClose={onClose} title={t("guardian.add")} width="lg">
      <p className="mb-4 text-sm text-fg-2">{t("guardian.addText")}</p>
      <Segmented<"games" | "folder">
        label={t("guardian.add")}
        value={tab}
        onChange={setTab}
        options={[
          { value: "games", label: t("guardian.fromGames") },
          { value: "folder", label: t("guardian.fromFolder") },
        ]}
      />
      {tab === "games" ? (
        <ul className="mt-4 max-h-80 divide-y divide-line/70 overflow-y-auto rounded-lg border border-line">
          {suggestions.map((s) => (
            <li key={s.gameId} className="flex items-center gap-3 px-3 py-2">
              <div className="min-w-0 flex-1">
                <p className="truncate text-sm font-medium">{s.title}</p>
                <p className="truncate text-[11px] text-muted">{s.path}</p>
              </div>
              <Button size="sm" disabled={busy} onClick={() => void register(s.title, s.path, s.gameId)}>
                {t("guardian.protect")}
              </Button>
            </li>
          ))}
          {suggestions.length === 0 && <li className="px-3 py-6 text-center text-sm text-muted">{t("guardian.noSuggestions")}</li>}
        </ul>
      ) : (
        <div className="mt-4 space-y-3">
          <div className="flex gap-2">
            <TextInput value={path} readOnly placeholder={t("guardian.noFolder")} className="flex-1 font-mono text-xs" />
            <Button
              icon={<FolderOpen className="size-4" />}
              onClick={async () => {
                const p = await pickFolder();
                if (p) {
                  setPath(p);
                  if (!name) setName(p.split(/[\\/]/).filter(Boolean).pop() ?? "");
                }
              }}
            >
              {t("guardian.chooseFolder")}
            </Button>
          </div>
          <TextInput value={name} onChange={(e) => setName(e.target.value)} placeholder={t("guardian.namePlaceholder")} maxLength={80} />
          <p className="text-xs text-muted">{t("guardian.folderHint")}</p>
          <div className="flex justify-end">
            <Button variant="primary" loading={busy} disabled={!name.trim() || !path} onClick={() => void register(name.trim(), path, null)}>
              {t("guardian.protect")}
            </Button>
          </div>
        </div>
      )}
    </Modal>
  );
}

type DetailTab = "changes" | "snapshots" | "history";

function AppDetail({ app, running, onClose, onChanged, onScan }: { app: GuardianApp; running: boolean; onClose: () => void; onChanged: () => void; onScan: (k: "quick" | "deep") => void }) {
  const t = useT();
  const lang = useLanguage();
  const [tab, setTab] = useState<DetailTab>("changes");
  const [pending, setPending] = useState<GuardianPending[]>([]);
  const [events, setEvents] = useState<GuardianEvent[]>([]);
  const [confirm, setConfirm] = useState<null | "accept" | "repair" | "remove" | "rebuild">(null);
  const [busy, setBusy] = useState(false);

  const load = useCallback(() => {
    api.guardianPending(app.id).then(setPending).catch(() => setPending([]));
    api.guardianEvents(app.id).then(setEvents).catch(() => setEvents([]));
  }, [app.id]);
  useEffect(load, [load, app.lastScanAt, app.state]);

  const repairable = app.platformId === "steam" || app.platformId === "epic";
  const reasons = (events.find((e) => e.kind === "quick" || e.kind === "deep")?.details?.reasons as string[] | undefined) ?? [];

  const doConfirm = async () => {
    setBusy(true);
    try {
      if (confirm === "accept") {
        const n = await api.guardianAccept(app.id);
        toast.success(t("guardian.accepted", { n }));
      } else if (confirm === "repair") {
        const m = await api.guardianRepair(app.id);
        toast.info(t(`guardian.repairStarted.${m}` as TKey));
      } else if (confirm === "remove") {
        await api.guardianUnregister(app.id);
        onClose();
      } else if (confirm === "rebuild") {
        await api.guardianRebuild(app.id);
      }
      onChanged();
      load();
    } catch (e) {
      toast.error(e);
    } finally {
      setBusy(false);
      setConfirm(null);
    }
  };

  return (
    <Modal open onClose={onClose} title={app.name} width="lg">
      <div className="mb-4 flex flex-wrap items-center gap-3 text-xs text-fg-2">
        <StateBadge state={app.state} />
        <span className="max-w-md truncate font-mono" title={app.path}>
          {app.path}
        </span>
        {app.version && <span>v{app.version}</span>}
        <span>{t("guardian.filesN", { n: app.files.toLocaleString(lang) })} · {formatBytes(app.bytes, lang)}</span>
      </div>
      <p className="mb-4 text-sm leading-relaxed text-fg-2">{t(`guardian.explain.${app.state}` as TKey)}</p>
      {reasons.length > 0 && app.state === "suspicious" && (
        <ul className="mb-4 list-disc space-y-0.5 pl-5 text-xs text-warning">
          {reasons.map((r) => (
            <li key={r}>{t(`guardian.reason.${r}` as TKey)}</li>
          ))}
        </ul>
      )}

      <div className="mb-4 flex flex-wrap gap-2">
        <Button size="sm" icon={<ScanSearch className="size-4" />} disabled={running} onClick={() => onScan("quick")}>
          {t("guardian.quickOne")}
        </Button>
        <Button size="sm" icon={<FolderSearch className="size-4" />} disabled={running} onClick={() => onScan("deep")} title={t("guardian.deepHint")}>
          {t("guardian.deep")}
        </Button>
        {repairable && (
          <Button size="sm" icon={<Wrench className="size-4" />} onClick={() => setConfirm("repair")}>
            {t("guardian.repair")}
          </Button>
        )}
        <Button size="sm" variant="ghost" icon={<RefreshCw className="size-4" />} disabled={running} onClick={() => setConfirm("rebuild")}>
          {t("guardian.rebuild")}
        </Button>
        <Button size="sm" variant="ghost" icon={<Trash2 className="size-4" />} onClick={() => setConfirm("remove")} className="ml-auto">
          {t("guardian.remove")}
        </Button>
      </div>

      <Segmented<DetailTab>
        label={app.name}
        value={tab}
        onChange={setTab}
        options={[
          { value: "changes", label: t("guardian.tabs.changes", { n: pending.length }) },
          { value: "snapshots", label: t("guardian.tabs.snapshots", { n: app.snapshots }) },
          { value: "history", label: t("guardian.tabs.history") },
        ]}
      />
      <div className="mt-4">
        {tab === "changes" &&
          (pending.length === 0 ? (
            <p className="py-6 text-center text-sm text-muted">{t("guardian.noChanges")}</p>
          ) : (
            <>
              <ul className="max-h-72 divide-y divide-line/60 overflow-y-auto rounded-lg border border-line text-xs">
                {pending.map((p) => (
                  <li key={p.op + p.relPath} className="flex items-center gap-3 px-3 py-1.5">
                    <span className={cn("w-20 shrink-0 font-medium", p.op === "removed" ? "text-danger" : p.op === "added" ? "text-success" : "text-warning")}>{t(`guardian.op.${p.op}` as TKey)}</span>
                    <span className="min-w-0 flex-1 truncate font-mono" title={p.relPath}>
                      {p.relPath}
                    </span>
                    {p.kind === "program" && <span className="shrink-0 rounded border border-warning/30 px-1 text-[10px] text-warning">{t("guardian.programFile")}</span>}
                    {p.size != null && <span className="shrink-0 text-muted tabular-nums">{formatBytes(p.size, lang)}</span>}
                  </li>
                ))}
              </ul>
              <div className="mt-3 flex flex-wrap items-center justify-between gap-3">
                <p className="max-w-md text-xs text-muted">{t("guardian.acceptHint")}</p>
                <Button size="sm" variant="primary" icon={<CheckCircle2 className="size-4" />} onClick={() => setConfirm("accept")}>
                  {t("guardian.accept")}
                </Button>
              </div>
            </>
          ))}
        {tab === "snapshots" && <Snapshots app={app} onChanged={onChanged} />}
        {tab === "history" && <EventList events={events} />}
      </div>

      <ConfirmDialog
        open={confirm != null}
        title={confirm ? t(`guardian.confirm.${confirm}.title` as TKey) : ""}
        text={confirm ? t(`guardian.confirm.${confirm}.text` as TKey, { name: app.name }) : ""}
        confirmLabel={confirm ? t(`guardian.confirm.${confirm}.button` as TKey) : ""}
        danger={confirm === "remove"}
        busy={busy}
        onConfirm={() => void doConfirm()}
        onClose={() => setConfirm(null)}
      />
    </Modal>
  );
}

function Snapshots({ app, onChanged }: { app: GuardianApp; onChanged: () => void }) {
  const t = useT();
  const lang = useLanguage();
  const [list, setList] = useState<GuardianSnapshot[]>([]);
  const [label, setLabel] = useState("");
  const [backup, setBackup] = useState(true);
  const [busy, setBusy] = useState(false);
  const [diff, setDiff] = useState<{ snap: GuardianSnapshot; diff: GuardianDiff; files: string[] } | null>(null);
  const [restore, setRestore] = useState<{ snap: GuardianSnapshot; file: string } | null>(null);
  const [del, setDel] = useState<GuardianSnapshot | null>(null);

  const load = useCallback(() => {
    api.guardianSnapshots(app.id).then(setList).catch(() => setList([]));
  }, [app.id]);
  useEffect(load, [load]);

  const create = async () => {
    setBusy(true);
    try {
      const s = await api.guardianSnapshotCreate(app.id, label.trim() || null, backup);
      toast.success(t("guardian.snapshotCreated", { n: s.backedUp }));
      setLabel("");
      load();
      onChanged();
    } catch (e) {
      toast.error(e);
    } finally {
      setBusy(false);
    }
  };

  const compare = async (snap: GuardianSnapshot) => {
    try {
      const [d, files] = await Promise.all([api.guardianCompare(app.id, snap.id, null), api.guardianBackedUp(snap.id)]);
      setDiff({ snap, diff: d, files });
    } catch (e) {
      toast.error(e);
    }
  };

  return (
    <div className="space-y-4">
      <div className="rounded-lg border border-line p-3">
        <p className="mb-2 text-xs text-muted">{t("guardian.snapshotHint")}</p>
        <div className="flex flex-wrap items-center gap-3">
          <TextInput value={label} onChange={(e) => setLabel(e.target.value)} placeholder={t("guardian.snapshotLabel")} maxLength={80} className="min-w-52 flex-1" />
          <label className="flex items-center gap-2 text-xs text-fg-2">
            <Toggle label={t("guardian.backupConfigs")} checked={backup} onChange={setBackup} />
            {t("guardian.backupConfigs")}
          </label>
          <Button size="sm" variant="primary" icon={<Camera className="size-4" />} loading={busy} disabled={app.files === 0} onClick={() => void create()}>
            {t("guardian.snapshotCreate")}
          </Button>
        </div>
      </div>
      {list.length === 0 ? (
        <p className="py-4 text-center text-sm text-muted">{t("guardian.noSnapshots")}</p>
      ) : (
        <ul className="divide-y divide-line/70 rounded-lg border border-line text-sm">
          {list.map((s) => (
            <li key={s.id} className="flex flex-wrap items-center gap-3 px-3 py-2">
              <div className="min-w-0 flex-1">
                <p className="truncate font-medium">{s.label ?? t("guardian.snapshotUnnamed")}</p>
                <p className="text-[11px] text-muted">
                  {formatDate(s.createdAt, lang)} · {t("guardian.filesN", { n: s.files.toLocaleString(lang) })}
                  {s.backedUp > 0 && ` · ${t("guardian.backedUpN", { n: s.backedUp })}`}
                </p>
              </div>
              <Button size="sm" variant="ghost" onClick={() => void compare(s)}>
                {t("guardian.compare")}
              </Button>
              <button type="button" className="text-muted hover:text-danger" aria-label={t("common.remove")} onClick={() => setDel(s)}>
                <Trash2 className="size-4" />
              </button>
            </li>
          ))}
        </ul>
      )}

      {diff && (
        <div className="rounded-lg border border-line p-3 text-xs">
          <p className="mb-2 font-medium">{t("guardian.compareTitle", { name: diff.snap.label ?? formatDate(diff.snap.createdAt, lang) })}</p>
          <p className="mb-2 text-fg-2">{t("guardian.counts", { a: diff.diff.added.length, r: diff.diff.removed.length, c: diff.diff.changed.length })}</p>
          <ul className="max-h-48 space-y-0.5 overflow-y-auto font-mono">
            {diff.diff.removed.slice(0, 100).map((f) => (
              <li key={"r" + f} className="text-danger">− {f}</li>
            ))}
            {diff.diff.changed.slice(0, 100).map((f) => (
              <li key={"c" + f} className="flex items-center gap-2 text-warning">
                <span className="min-w-0 flex-1 truncate">~ {f}</span>
                {diff.files.includes(f) && (
                  <button type="button" className="shrink-0 font-sans text-accent hover:underline" onClick={() => setRestore({ snap: diff.snap, file: f })}>
                    <RotateCcw className="mr-1 inline size-3" />
                    {t("guardian.restore")}
                  </button>
                )}
              </li>
            ))}
            {diff.diff.added.slice(0, 100).map((f) => (
              <li key={"a" + f} className="text-success">+ {f}</li>
            ))}
          </ul>
          {diff.files.length === 0 && <p className="mt-2 text-muted">{t("guardian.noBackups")}</p>}
        </div>
      )}

      <ConfirmDialog
        open={restore != null}
        title={t("guardian.restoreTitle")}
        text={restore ? t("guardian.restoreText", { file: restore.file }) : ""}
        confirmLabel={t("guardian.restore")}
        onConfirm={async () => {
          if (!restore) return;
          try {
            await api.guardianRestore(restore.snap.id, restore.file);
            toast.success(t("guardian.restored"));
            onChanged();
          } catch (e) {
            toast.error(e);
          } finally {
            setRestore(null);
          }
        }}
        onClose={() => setRestore(null)}
      />
      <ConfirmDialog
        open={del != null}
        title={t("guardian.snapshotDelete")}
        text={t("guardian.snapshotDeleteText")}
        confirmLabel={t("common.remove")}
        danger
        onConfirm={async () => {
          if (!del) return;
          await api.guardianSnapshotDelete(del.id).catch(toast.error);
          setDel(null);
          setDiff(null);
          load();
          onChanged();
        }}
        onClose={() => setDel(null)}
      />
    </div>
  );
}
