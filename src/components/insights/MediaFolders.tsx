import { useEffect, useState } from "react";
import { FolderPlus, Plus, X } from "lucide-react";
import { useT, type TKey } from "../../i18n";
import { api, pickFolder } from "../../lib/api";
import { useSettings } from "../../stores/settings";
import { toast } from "../../stores/toast";
import type { SuggestedFolder } from "../../types/api";
import { Button, IconButton } from "../ui/Button";
import { Toggle } from "../ui/Form";
import { Modal } from "../ui/Modal";

/** Folders the gallery scans. Only these – never the whole computer. */
export function MediaFoldersDialog({ onClose }: { onClose: (changed: boolean) => void }) {
  const t = useT();
  const values = useSettings((s) => s.values);
  const setSetting = useSettings((s) => s.set);
  const [suggested, setSuggested] = useState<SuggestedFolder[]>([]);
  const [changed, setChanged] = useState(false);

  useEffect(() => {
    api.mediaSuggestedDirs().then(setSuggested).catch(() => setSuggested([]));
  }, []);

  const same = (a: string, b: string) => a.replace(/[\\/]+$/, "").toLowerCase() === b.replace(/[\\/]+$/, "").toLowerCase();
  const setDirs = async (dirs: string[]) => {
    try {
      await setSetting("mediaDirs", dirs);
      setChanged(true);
    } catch (e) {
      toast.error(e);
    }
  };
  const add = (dir: string) => {
    if (values.mediaDirs.some((d) => same(d, dir))) return;
    void setDirs([...values.mediaDirs, dir]);
  };

  return (
    <Modal
      open
      onClose={() => onClose(changed)}
      title={t("gallery.foldersTitle")}
      footer={
        <Button variant="primary" onClick={() => onClose(changed)}>
          {changed ? t("gallery.saveAndScan") : t("common.close")}
        </Button>
      }
    >
      <div className="space-y-5">
        <p className="text-sm text-fg-2">{t("gallery.foldersHint")}</p>
        <ul className="space-y-1.5">
          {values.mediaDirs.map((d) => (
            <li key={d} className="flex items-center gap-2 rounded-lg border border-line bg-bg-2/60 px-3 py-2">
              <span className="min-w-0 flex-1 truncate font-mono text-xs" title={d}>
                {d}
              </span>
              <IconButton size="sm" label={t("common.remove")} onClick={() => void setDirs(values.mediaDirs.filter((x) => x !== d))}>
                <X className="size-3.5" />
              </IconButton>
            </li>
          ))}
          {values.mediaDirs.length === 0 && <li className="text-xs text-muted">{t("gallery.noFolders")}</li>}
        </ul>
        <Button
          size="sm"
          icon={<FolderPlus className="size-4" />}
          onClick={async () => {
            const dir = await pickFolder();
            if (dir) add(dir);
          }}
        >
          {t("settings.addFolder")}
        </Button>

        {suggested.filter((s) => !values.mediaDirs.some((d) => same(d, s.path))).length > 0 && (
          <div>
            <p className="mb-2 text-xs font-medium text-fg-2">{t("gallery.suggested")}</p>
            <ul className="space-y-1.5">
              {suggested
                .filter((s) => !values.mediaDirs.some((d) => same(d, s.path)))
                .map((s) => (
                  <li key={s.path} className="flex items-center gap-2 text-xs">
                    <span className="w-28 shrink-0 text-muted">{t(`gallery.suggestedKinds.${s.kind}` as TKey)}</span>
                    <span className="min-w-0 flex-1 truncate font-mono" title={s.path}>
                      {s.path}
                    </span>
                    <Button size="sm" variant="ghost" icon={<Plus className="size-3.5" />} onClick={() => add(s.path)}>
                      {t("gallery.addSuggested")}
                    </Button>
                  </li>
                ))}
            </ul>
          </div>
        )}

        <div className="space-y-3 border-t border-line pt-4">
          <label className="flex items-center justify-between gap-4 text-sm">
            <span>
              {t("gallery.steamScreenshots")}
              <span className="block text-xs text-muted">{t("gallery.steamScreenshotsHint")}</span>
            </span>
            <Toggle
              label={t("gallery.steamScreenshots")}
              checked={values.mediaSteamScreenshots}
              onChange={(v) => void setSetting("mediaSteamScreenshots", v).then(() => setChanged(true)).catch(toast.error)}
            />
          </label>
          <label className="flex items-center justify-between gap-4 text-sm">
            <span>
              {t("gallery.autoScan")}
              <span className="block text-xs text-muted">{t("gallery.autoScanHint")}</span>
            </span>
            <Toggle label={t("gallery.autoScan")} checked={values.mediaAutoScan} onChange={(v) => void setSetting("mediaAutoScan", v).catch(toast.error)} />
          </label>
        </div>
      </div>
    </Modal>
  );
}
