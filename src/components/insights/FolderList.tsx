import { FolderOpen, FolderPlus, X } from "lucide-react";
import { useT } from "../../i18n";
import { api, pickFolder } from "../../lib/api";
import { cn } from "../../lib/format";
import { toast } from "../../stores/toast";
import type { GameFolder } from "../../types/api";
import { Button } from "../ui/Button";

/** Save or mod folders of one game, with open / remove and "add folder". */
export function FolderList({ gameId, kind, folders, onChanged }: { gameId: number; kind: "saves" | "mods"; folders: GameFolder[]; onChanged: () => void }) {
  const t = useT();
  const add = async (path?: string) => {
    const dir = path ?? (await pickFolder());
    if (!dir) return;
    try {
      await api.folderAdd(gameId, kind, dir);
      onChanged();
    } catch (e) {
      toast.error(e);
    }
  };
  return (
    <div className="space-y-2">
      {folders.map((f) => (
        <div key={f.id} className="flex items-center gap-2 rounded-lg border border-line bg-bg-2/60 px-3 py-2">
          <FolderOpen className={cn("size-4 shrink-0", f.exists ? "text-accent" : "text-danger")} />
          <div className="min-w-0 flex-1">
            <p className="truncate font-mono text-[12px]" title={f.path}>
              {f.path}
            </p>
            {(f.label || f.pattern) && (
              <p className="truncate text-[11px] text-muted" title={f.pattern ?? undefined}>
                {f.label}
                {f.pattern && ` · ${t("folders.onlyFiles", { files: f.pattern.split(";").join(", ") })}`}
              </p>
            )}
          </div>
          {!f.exists && <span className="text-[11px] text-danger">{t("folders.missing")}</span>}
          <button type="button" className="rounded p-1 text-muted hover:bg-elevated hover:text-fg" title={t("settings.openFolder")} onClick={() => api.folderOpen(f.id).catch(toast.error)}>
            <FolderOpen className="size-3.5" />
          </button>
          <button
            type="button"
            className="rounded p-1 text-muted hover:bg-elevated hover:text-danger"
            title={t("folders.remove")}
            onClick={() => api.folderRemove(f.id).then(onChanged).catch(toast.error)}
          >
            <X className="size-3.5" />
          </button>
        </div>
      ))}
      <Button size="sm" icon={<FolderPlus className="size-4" />} onClick={() => void add()}>
        {t("folders.add")}
      </Button>
    </div>
  );
}
