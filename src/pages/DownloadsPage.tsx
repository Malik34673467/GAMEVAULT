// GAMEVAULT Downloads (Phase 12): its own download manager with queue, pause/resume
// (HTTP Range), speed limit and parallel downloads. Files are only saved, never run.

import { useCallback, useEffect, useMemo, useState } from "react";
import { AlertTriangle, CheckCircle2, Download, FolderOpen, Gauge, Link2, Pause, Play, Plus, Trash2, X } from "lucide-react";
import { useLanguage, useT, type TKey } from "../i18n";
import { api, onEvent } from "../lib/api";
import { cn, formatBytes, formatRelative } from "../lib/format";
import { useNav } from "../stores/nav";
import { useSettings } from "../stores/settings";
import { toast } from "../stores/toast";
import type { DownloadItem, DownloadProgress, DownloadStatus } from "../types/api";
import { Button, IconButton } from "../components/ui/Button";
import { Field, TextInput } from "../components/ui/Form";
import { Modal } from "../components/ui/Modal";

const ACTIVE: DownloadStatus[] = ["queued", "downloading", "paused"];

const TONE: Record<DownloadStatus, string> = {
  queued: "text-fg-2 bg-elevated border-line",
  downloading: "text-accent-2 bg-accent/12 border-accent/30",
  paused: "text-warning bg-warning/12 border-warning/30",
  done: "text-success bg-success/12 border-success/25",
  failed: "text-danger bg-danger/12 border-danger/30",
  cancelled: "text-muted bg-elevated border-line",
};

export function formatSpeed(bps: number, lang: string): string {
  return `${formatBytes(bps, lang as never)}/s`;
}

function eta(left: number, speed: number, t: ReturnType<typeof useT>): string | null {
  if (speed <= 0 || left <= 0) return null;
  const s = Math.round(left / speed);
  if (s < 60) return t("downloads.etaSec", { n: s });
  if (s < 3600) return t("downloads.etaMin", { n: Math.round(s / 60) });
  return t("downloads.etaHour", { h: Math.floor(s / 3600), m: Math.round((s % 3600) / 60) });
}

export function DownloadsPage() {
  const t = useT();
  const lang = useLanguage();
  const navigate = useNav((s) => s.navigate);
  const limit = useSettings((s) => s.values.downloadLimitKbps);
  const parallel = useSettings((s) => s.values.downloadParallel);
  const [items, setItems] = useState<DownloadItem[] | null>(null);
  const [live, setLive] = useState<Record<number, DownloadProgress>>({});
  const [folder, setFolder] = useState("");
  const [adding, setAdding] = useState(false);

  const reload = useCallback(() => {
    api.downloadsList().then(setItems).catch(() => setItems([]));
  }, []);

  useEffect(() => {
    reload();
    api.downloadsFolder().then(setFolder).catch(() => undefined);
    const stops = [
      onEvent<null>("gv://downloads-changed", () => reload()),
      onEvent<DownloadProgress>("gv://download-progress", (p) => setLive((l) => ({ ...l, [p.id]: p }))),
    ];
    return () => {
      stops.forEach((s) => void s.then((f) => f()));
    };
  }, [reload]);

  const view = useMemo(
    () =>
      (items ?? []).map((d) => {
        const p = live[d.id];
        const running = d.status === "downloading";
        return {
          ...d,
          done: running && p ? p.done : d.liveDone ?? d.doneBytes,
          total: running && p?.total != null ? p.total : d.totalBytes,
          speed: running ? p?.speed ?? d.speed : 0,
        };
      }),
    [items, live],
  );
  const active = view.filter((d) => ACTIVE.includes(d.status));
  const finished = view.filter((d) => !ACTIVE.includes(d.status));
  const totalSpeed = active.reduce((s, d) => s + d.speed, 0);
  const anyRunning = active.some((d) => d.status === "downloading" || d.status === "queued");
  const anyPaused = active.some((d) => d.status === "paused");

  const act = (p: Promise<unknown>) => p.then(reload).catch(toast.error);

  return (
    <div className="mx-auto max-w-5xl space-y-8 pb-12">
      <header className="flex flex-wrap items-end justify-between gap-4">
        <div>
          <h1 className="text-[26px] font-bold tracking-tight">{t("downloads.title")}</h1>
          <p className="mt-1 max-w-2xl text-sm text-fg-2">{t("downloads.subtitle")}</p>
        </div>
        <div className="flex flex-wrap gap-2">
          {anyRunning && (
            <Button icon={<Pause className="size-4" />} onClick={() => act(api.downloadsPauseAll())}>
              {t("downloads.pauseAll")}
            </Button>
          )}
          {anyPaused && (
            <Button icon={<Play className="size-4" />} onClick={() => act(api.downloadsResumeAll())}>
              {t("downloads.resumeAll")}
            </Button>
          )}
          <Button variant="primary" icon={<Plus className="size-4" />} onClick={() => setAdding(true)}>
            {t("downloads.add")}
          </Button>
        </div>
      </header>

      <div className="grid grid-cols-1 gap-3 sm:grid-cols-3">
        <Stat icon={<Download />} label={t("downloads.active")} value={String(active.length)} />
        <Stat icon={<Gauge />} label={t("downloads.speed")} value={formatSpeed(totalSpeed, lang)} sub={limit > 0 ? t("downloads.limited", { v: formatSpeed(limit * 1024, lang) }) : t("downloads.unlimited")} />
        <button
          type="button"
          onClick={() => navigate("settings")}
          className="flex items-center gap-3 rounded-xl border border-line bg-card px-4 py-3 text-left transition-colors hover:border-line-strong"
          title={t("downloads.changeInSettings")}
        >
          <FolderOpen className="size-5 shrink-0 text-accent" />
          <div className="min-w-0">
            <p className="text-xs text-muted">{t("downloads.folder")}</p>
            <p className="truncate text-sm font-medium" title={folder}>
              {folder || "…"}
            </p>
            <p className="text-[11px] text-muted">{t("downloads.parallel", { n: parallel })}</p>
          </div>
        </button>
      </div>

      <section>
        <h2 className="mb-3 text-[17px] font-semibold">{t("downloads.queue")}</h2>
        {items && active.length === 0 ? (
          <div className="rounded-xl border border-dashed border-line bg-card/50 px-6 py-10 text-center">
            <Download className="mx-auto mb-3 size-8 text-accent" />
            <p className="font-medium">{t("downloads.emptyTitle")}</p>
            <p className="mx-auto mt-1 max-w-lg text-sm text-fg-2">{t("downloads.emptyText")}</p>
          </div>
        ) : (
          <div className="space-y-2">
            {active.map((d) => (
              <Row key={d.id} d={d} onAct={act} />
            ))}
          </div>
        )}
      </section>

      {finished.length > 0 && (
        <section>
          <div className="mb-3 flex items-center justify-between">
            <h2 className="text-[17px] font-semibold">{t("downloads.history")}</h2>
            <Button size="sm" variant="ghost" icon={<Trash2 className="size-3.5" />} onClick={() => act(api.downloadsClear())}>
              {t("downloads.clear")}
            </Button>
          </div>
          <div className="space-y-2">
            {finished.map((d) => (
              <Row key={d.id} d={d} onAct={act} />
            ))}
          </div>
        </section>
      )}

      <p className="text-xs text-muted">{t("downloads.note")}</p>

      <AddDialog open={adding} onClose={() => setAdding(false)} onAdded={reload} />
    </div>
  );
}

type RowItem = DownloadItem & { done: number; total: number | null; speed: number };

function Row({ d, onAct }: { d: RowItem; onAct: (p: Promise<unknown>) => void }) {
  const t = useT();
  const lang = useLanguage();
  const pct = d.total ? Math.min(100, (d.done / d.total) * 100) : null;
  const left = d.total ? d.total - d.done : 0;
  const remaining = d.status === "downloading" ? eta(left, d.speed, t) : null;
  return (
    <div className="rounded-xl border border-line bg-card px-4 py-3">
      <div className="flex items-center gap-3">
        <div className="min-w-0 flex-1">
          <div className="flex items-center gap-2">
            <p className="truncate font-medium" title={d.fileName}>
              {d.fileName}
            </p>
            <span className={cn("inline-flex shrink-0 items-center gap-1 rounded-md border px-1.5 py-0.5 text-[11px] font-medium", TONE[d.status])}>
              {d.status === "done" && <CheckCircle2 className="size-3" />}
              {d.status === "failed" && <AlertTriangle className="size-3" />}
              {t(`downloads.status.${d.status}` as TKey)}
            </span>
          </div>
          <p className="mt-0.5 truncate text-xs text-muted" title={d.url}>
            {new URL(d.url).host} · {formatRelative(d.finishedAt ?? d.createdAt, lang)}
          </p>
        </div>
        <div className="flex shrink-0 items-center gap-1">
          {(d.status === "downloading" || d.status === "queued") && (
            <IconButton label={t("downloads.pause")} onClick={() => onAct(api.downloadsPause(d.id))}>
              <Pause className="size-4" />
            </IconButton>
          )}
          {(d.status === "paused" || d.status === "failed") && (
            <IconButton label={d.status === "failed" ? t("downloads.retry") : t("downloads.resume")} onClick={() => onAct(api.downloadsResume(d.id))}>
              <Play className="size-4" />
            </IconButton>
          )}
          {ACTIVE.includes(d.status) && (
            <IconButton label={t("downloads.cancel")} onClick={() => onAct(api.downloadsCancel(d.id))}>
              <X className="size-4" />
            </IconButton>
          )}
          {d.status === "done" && (
            <IconButton label={t("downloads.reveal")} onClick={() => onAct(api.downloadsReveal(d.id))}>
              <FolderOpen className="size-4" />
            </IconButton>
          )}
          {!ACTIVE.includes(d.status) && (
            <IconButton label={t("downloads.remove")} onClick={() => onAct(api.downloadsRemove(d.id))}>
              <Trash2 className="size-4" />
            </IconButton>
          )}
        </div>
      </div>
      {ACTIVE.includes(d.status) && (
        <div className="mt-2.5">
          <div className="h-1.5 overflow-hidden rounded-full bg-bg-2">
            <div
              className={cn("h-full rounded-full transition-[width] duration-500", d.status === "paused" ? "bg-warning" : "bg-accent", pct == null && d.status === "downloading" && "w-1/3 animate-pulse")}
              style={pct != null ? { width: `${pct}%` } : undefined}
            />
          </div>
          <div className="mt-1 flex justify-between text-[11px] text-muted tabular-nums">
            <span>
              {formatBytes(d.done, lang)}
              {d.total ? ` / ${formatBytes(d.total, lang)}` : ""}
              {pct != null ? ` · ${Math.floor(pct)} %` : ""}
            </span>
            <span>
              {d.status === "downloading" && d.speed > 0 ? formatSpeed(d.speed, lang) : ""}
              {remaining ? ` · ${remaining}` : ""}
            </span>
          </div>
        </div>
      )}
      {d.status === "failed" && d.error && <p className="mt-1.5 text-xs text-danger">{d.error}</p>}
    </div>
  );
}

function Stat({ icon, label, value, sub }: { icon: React.ReactNode; label: string; value: string; sub?: string }) {
  return (
    <div className="flex items-center gap-3 rounded-xl border border-line bg-card px-4 py-3">
      <span className="text-accent [&>svg]:size-5">{icon}</span>
      <div>
        <p className="text-xs text-muted">{label}</p>
        <p className="text-lg font-semibold tabular-nums">{value}</p>
        {sub && <p className="text-[11px] text-muted">{sub}</p>}
      </div>
    </div>
  );
}

function AddDialog({ open, onClose, onAdded }: { open: boolean; onClose: () => void; onAdded: () => void }) {
  const t = useT();
  const [url, setUrl] = useState("");
  const [name, setName] = useState("");
  const [busy, setBusy] = useState(false);
  useEffect(() => {
    if (open) {
      setUrl("");
      setName("");
    }
  }, [open]);
  let valid = false;
  try {
    const u = new URL(url.trim());
    valid = u.protocol === "https:" || u.protocol === "http:";
  } catch {
    valid = false;
  }
  const submit = async () => {
    setBusy(true);
    try {
      await api.downloadsAdd(url.trim(), name.trim() || null);
      toast.success(t("downloads.added"));
      onAdded();
      onClose();
    } catch (e) {
      toast.error(e);
    } finally {
      setBusy(false);
    }
  };
  return (
    <Modal
      open={open}
      onClose={onClose}
      title={t("downloads.add")}
      footer={
        <>
          <Button variant="ghost" onClick={onClose}>
            {t("common.cancel")}
          </Button>
          <Button variant="primary" loading={busy} disabled={!valid} onClick={() => void submit()}>
            {t("downloads.start")}
          </Button>
        </>
      }
    >
      <div className="space-y-4">
        <Field label={t("downloads.url")} hint={t("downloads.urlHint")}>
          <div className="relative">
            <Link2 className="pointer-events-none absolute top-1/2 left-3 size-4 -translate-y-1/2 text-muted" />
            <TextInput className="w-full pl-9" value={url} onChange={(e) => setUrl(e.target.value)} placeholder="https://…" autoFocus onKeyDown={(e) => e.key === "Enter" && valid && void submit()} />
          </div>
        </Field>
        <Field label={t("downloads.fileName")} optional={t("common.optional")} hint={t("downloads.fileNameHint")}>
          <TextInput value={name} onChange={(e) => setName(e.target.value)} />
        </Field>
      </div>
    </Modal>
  );
}
