import { useCallback, useEffect, useState } from "react";
import { Archive, FolderOpen, History, Loader2, Plus, RotateCcw, Trash2 } from "lucide-react";
import { useLanguage, useT, type TKey } from "../../i18n";
import { api, hasBackend, onEvent } from "../../lib/api";
import { locale } from "../../lib/dates";
import { cn, formatBytes } from "../../lib/format";
import { toast } from "../../stores/toast";
import type { BackupInfo, BackupOverview } from "../../types/api";
import { Button, IconButton } from "../ui/Button";
import { ConfirmDialog } from "../ui/Modal";

export function useBackups() {
  const [overview, setOverview] = useState<BackupOverview | null>(null);
  const reload = useCallback(() => {
    if (!hasBackend) return setOverview({ dir: "", defaultDir: "", backups: [], lastRestore: null });
    api.backupsOverview().then(setOverview).catch(() => setOverview(null));
  }, []);
  useEffect(() => {
    reload();
    let stop: (() => void) | undefined;
    void onEvent("gv://backups-changed", reload).then((s) => (stop = s));
    return () => stop?.();
  }, [reload]);
  return { overview, reload };
}

export function backupLabel(b: BackupInfo, lang: string) {
  return new Date(b.createdAt).toLocaleString(locale(lang), { dateStyle: "medium", timeStyle: "short" });
}

/** List of vault backups with restore/delete. Works even without a database. */
export function BackupList({ overview, onChanged, compact }: { overview: BackupOverview; onChanged: () => void; compact?: boolean }) {
  const t = useT();
  const lang = useLanguage();
  const [restoring, setRestoring] = useState<BackupInfo | null>(null);
  const [deleting, setDeleting] = useState<BackupInfo | null>(null);
  const [busy, setBusy] = useState(false);

  if (overview.backups.length === 0) return <p className="py-3 text-xs text-muted">{t("backups.none")}</p>;

  return (
    <>
      <ul className={cn("space-y-1.5 overflow-y-auto", compact ? "max-h-56" : "max-h-80")}>
        {overview.backups.map((b) => (
          <li key={b.path} className="flex items-center gap-3 rounded-lg border border-line bg-bg-2/50 px-3 py-2">
            <History className="size-4 shrink-0 text-muted" />
            <div className="min-w-0 flex-1">
              <p className="text-[13px] font-medium">
                {backupLabel(b, lang)}
                <span className="ml-2 rounded border border-line px-1.5 py-px text-[10px] font-normal text-muted">{t(`backups.kinds.${b.kind}` as TKey)}</span>
              </p>
              <p className="truncate text-[11px] text-muted" title={b.path}>
                {b.gameCount != null ? t("backups.contents", { games: b.gameCount, sessions: b.sessionCount ?? 0 }) : t("backups.unreadable")} · {formatBytes(b.sizeBytes, lang)}
                {b.tooNew && ` · ${t("backups.tooNew")}`}
              </p>
            </div>
            <Button size="sm" icon={<RotateCcw className="size-3.5" />} disabled={b.tooNew || b.gameCount == null} onClick={() => setRestoring(b)}>
              {t("backups.restore")}
            </Button>
            {!compact && (
              <IconButton size="sm" label={t("common.delete")} onClick={() => setDeleting(b)}>
                <Trash2 className="size-3.5" />
              </IconButton>
            )}
          </li>
        ))}
      </ul>
      {restoring && (
        <ConfirmDialog
          open
          busy={busy}
          title={t("backups.restoreTitle")}
          text={t("backups.restoreText", { date: backupLabel(restoring, lang), games: restoring.gameCount ?? 0 })}
          confirmLabel={t("backups.restoreNow")}
          onClose={() => setRestoring(null)}
          onConfirm={async () => {
            setBusy(true);
            try {
              await api.backupRestore(restoring.fileName);
            } catch (e) {
              toast.error(e);
              setBusy(false);
            }
          }}
        />
      )}
      {deleting && (
        <ConfirmDialog
          open
          danger
          title={t("backups.deleteTitle")}
          text={t("backups.deleteText", { date: backupLabel(deleting, lang) })}
          confirmLabel={t("common.delete")}
          onClose={() => setDeleting(null)}
          onConfirm={async () => {
            try {
              await api.backupDelete(deleting.fileName);
              setDeleting(null);
              onChanged();
            } catch (e) {
              toast.error(e);
            }
          }}
        />
      )}
    </>
  );
}

/** Settings section: automatic vault backups outside the app folder. */
export function BackupSettings() {
  const t = useT();
  const { overview, reload } = useBackups();
  const [creating, setCreating] = useState(false);

  return (
    <div className="space-y-3 py-4">
      <div className="flex items-start gap-3 text-[13px] text-fg-2">
        <Archive className="mt-0.5 size-4 shrink-0 text-accent" />
        <p>{t("backups.explain")}</p>
      </div>
      {overview && (
        <p className="text-xs text-muted">
          {t("backups.location")}: <span className="font-mono text-fg-2">{overview.dir}</span>
        </p>
      )}
      <div className="flex flex-wrap gap-2">
        <Button
          size="sm"
          variant="primary"
          icon={creating ? <Loader2 className="size-4 animate-spin" /> : <Plus className="size-4" />}
          disabled={creating || !hasBackend}
          onClick={async () => {
            setCreating(true);
            try {
              await api.backupCreate();
              toast.success(t("backups.created"));
              reload();
            } catch (e) {
              toast.error(e);
            } finally {
              setCreating(false);
            }
          }}
        >
          {t("backups.createNow")}
        </Button>
        <Button size="sm" icon={<FolderOpen className="size-4" />} disabled={!hasBackend} onClick={() => void api.backupOpenFolder().catch(toast.error)}>
          {t("settings.openFolder")}
        </Button>
      </div>
      {overview && <BackupList overview={overview} onChanged={reload} />}
    </div>
  );
}
