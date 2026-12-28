// Saving the own look as a file, sending it to friends and using theirs.

import { useCallback, useEffect, useState } from "react";
import { Download, Film, FolderOpen, History, Images, Palette, Save, Trash2 } from "lucide-react";
import { useLanguage, useT } from "../../i18n";
import { api, pickFile } from "../../lib/api";
import { cn, formatBytes, formatDate } from "../../lib/format";
import { logoUrl } from "../../lib/logo";
import { previewColors } from "../../lib/look";
import { useSettings } from "../../stores/settings";
import { toast } from "../../stores/toast";
import type { Design, DesignOverview, Settings } from "../../types/api";
import { Button, IconButton } from "../ui/Button";
import { ConfirmDialog, Modal, PromptDialog } from "../ui/Modal";
import { Block, Section } from "./parts";

/** A tiny GAMEVAULT window in the colours of the design. */
export function DesignPreview({ look, thumb, video, className }: { look: Partial<Settings>; thumb: string | null; video: boolean; className?: string }) {
  const c = previewColors(look);
  const radius = look.uiCorners === "sharp" ? 1 : look.uiCorners === "pill" ? 9 : 5;
  const dim = (look.uiBackgroundDim ?? 60) / 100;
  const see = thumb ? 0.74 : 1;
  const mix = (color: string) => (see < 1 || look.uiGlass ? `color-mix(in oklab, ${color} ${Math.round((look.uiGlass ? 0.66 : see) * 100)}%, transparent)` : color);
  return (
    <div aria-hidden className={cn("relative aspect-[16/10] w-full overflow-hidden", className)} style={{ background: c.bg, color: c.fg }}>
      {thumb && (
        <>
          <div className="absolute inset-0 bg-cover bg-center" style={{ backgroundImage: `url("${thumb}")`, filter: look.uiBackgroundBlur ? "blur(2px)" : undefined }} />
          <div className="absolute inset-0" style={{ background: c.bg, opacity: dim }} />
        </>
      )}
      <div className="absolute inset-y-0 left-0 flex w-[23%] flex-col gap-[5%] p-[4%]" style={{ background: mix(c.sidebar), borderRight: `1px solid ${c.line}` }}>
        <img src={logoUrl(look.appIcon ?? "violet")} alt="" className="mb-[14%] w-[44%] rounded-[22%]" />
        {[0, 1, 2, 3].map((i) => (
          <span key={i} className="h-[4.5%] rounded-full" style={{ width: `${[86, 70, 78, 60][i]}%`, background: i === 0 ? c.accent : c.muted, opacity: i === 0 ? 1 : 0.45 }} />
        ))}
      </div>
      <div className="absolute inset-y-0 right-0 left-[23%] p-[5%]">
        <span data-font={look.uiFont ?? "inter"} className="block text-[11px] leading-none font-bold">
          Aa
        </span>
        <div className="mt-[7%] grid grid-cols-4 gap-[5%]">
          {[0, 1, 2, 3].map((i) => (
            <span key={i} className="aspect-[2/3]" style={{ borderRadius: radius, background: i === 0 ? `linear-gradient(150deg, color-mix(in oklab, ${c.accent} 70%, white), ${c.accent})` : mix(c.card), border: `1px solid ${c.line}` }} />
          ))}
        </div>
        <div className="mt-[7%] flex gap-[5%]">
          <span className="h-3 w-[30%]" style={{ borderRadius: radius, background: c.accent }} />
          <span className="h-3 w-[22%]" style={{ borderRadius: radius, background: mix(c.card), border: `1px solid ${c.line}` }} />
        </div>
      </div>
      {video && (
        <span className="absolute right-1.5 bottom-1.5 flex size-5 items-center justify-center rounded bg-black/60 text-white">
          <Film className="size-3" />
        </span>
      )}
    </div>
  );
}

/** After a design was used: load the settings again and tell Windows about the icon. */
async function taken() {
  await useSettings.getState().load();
  await api.shellApply().catch(() => null);
}

export function DesignsSection() {
  const t = useT();
  const lang = useLanguage();
  const profile = useSettings((s) => s.values.profileName);
  const [all, setAll] = useState<DesignOverview | null>(null);
  const [busy, setBusy] = useState<string | null>(null);
  const [naming, setNaming] = useState(false);
  const [error, setError] = useState<string | null>(null);
  const [incoming, setIncoming] = useState<{ path: string; design: Design } | null>(null);
  const [removing, setRemoving] = useState<Design | null>(null);

  const reload = useCallback(() => api.designs().then(setAll).catch(() => setAll(null)), []);
  useEffect(() => void reload(), [reload]);

  const run = async (key: string, job: () => Promise<unknown>) => {
    setBusy(key);
    try {
      await job();
    } catch (e) {
      toast.error(e);
    } finally {
      setBusy(null);
      void reload();
    }
  };
  const used = (name: string) => toast.success(t("settings.designs.applied", { name }));

  const save = (name: string) => {
    if (!name.trim()) return setError(t("settings.designs.nameNeeded"));
    setNaming(false);
    void run("save", async () => {
      const r = await api.designSave(name);
      toast.success(t("settings.designs.saved", { name: r.design.name }));
      if (r.videoLeftOut) toast.warning(t("settings.designs.videoLeftOut"));
    });
  };

  const info = (d: Design) =>
    [d.author && t("settings.designs.by", { name: d.author }), d.createdAt && formatDate(d.createdAt, lang), formatBytes(d.sizeBytes, lang)].filter(Boolean).join(" · ");

  return (
    <Section title={t("settings.designs.title")} hint={t("settings.designs.hint")}>
      <Block label={t("settings.designs.mine")} hint={t("settings.designs.mineHint")} keywords="design theme teilen share export import datei">
        <div className="flex flex-wrap gap-2">
          <Button variant="primary" size="sm" icon={<Save className="size-4" />} loading={busy === "save"} onClick={() => (setError(null), setNaming(true))}>
            {t("settings.designs.save")}
          </Button>
          <Button
            size="sm"
            icon={<Download className="size-4" />}
            onClick={async () => {
              const path = await pickFile(t("settings.designs.fileType"), ["gvdesign"]);
              if (!path) return;
              try {
                setIncoming({ path, design: await api.designRead(path) });
              } catch (e) {
                toast.error(e);
              }
            }}
          >
            {t("settings.designs.open")}
          </Button>
          {all?.previous && (
            <Button size="sm" variant="ghost" icon={<History className="size-4" />} loading={busy === "undo"} onClick={() => void run("undo", () => api.designUndo().then(taken))}>
              {t("settings.designs.undo")}
            </Button>
          )}
        </div>
        {all && all.designs.length === 0 && (
          <p className="mt-4 flex items-center gap-2 text-[13px] text-muted">
            <Palette className="size-4" />
            {t("settings.designs.empty")}
          </p>
        )}
        {all && all.designs.length > 0 && (
          <ul className="mt-4 grid grid-cols-1 gap-3 sm:grid-cols-2 lg:grid-cols-3">
            {all.designs.map((d) => (
              <li key={d.file} className="overflow-hidden rounded-xl border border-line bg-bg-2">
                <DesignPreview look={d.look} thumb={d.thumb} video={d.video} className="border-b border-line" />
                <div className="p-3">
                  <p className="truncate text-sm font-semibold" title={d.name}>
                    {d.name}
                  </p>
                  <p className="mt-0.5 truncate text-xs text-muted">{info(d)}</p>
                  <div className="mt-3 flex items-center gap-1">
                    <Button size="sm" className="flex-1" loading={busy === d.file} disabled={busy != null} onClick={() => void run(d.file, () => api.designApply(d.file).then(taken).then(() => used(d.name)))}>
                      {t("settings.designs.use")}
                    </Button>
                    <IconButton size="sm" label={t("settings.designs.reveal")} onClick={() => api.designReveal(d.file).catch(toast.error)}>
                      <FolderOpen className="size-4" />
                    </IconButton>
                    <IconButton size="sm" label={t("common.delete")} onClick={() => setRemoving(d)}>
                      <Trash2 className="size-4" />
                    </IconButton>
                  </div>
                </div>
              </li>
            ))}
          </ul>
        )}
      </Block>
      <PromptDialog
        open={naming}
        title={t("settings.designs.save")}
        label={t("settings.designs.name", { name: profile })}
        confirmLabel={t("common.save")}
        error={error}
        onConfirm={save}
        onClose={() => setNaming(false)}
      />
      <Modal
        open={incoming != null}
        onClose={() => setIncoming(null)}
        title={t("settings.designs.openTitle")}
        width="sm"
        footer={
          <>
            <Button variant="ghost" onClick={() => setIncoming(null)}>
              {t("common.cancel")}
            </Button>
            <Button
              variant="primary"
              onClick={() => {
                const file = incoming!;
                setIncoming(null);
                void run("import", () => api.designImport(file.path).then((d) => taken().then(() => used(d.name))));
              }}
            >
              {t("settings.designs.use")}
            </Button>
          </>
        }
      >
        {incoming && (
          <>
            <DesignPreview look={incoming.design.look} thumb={incoming.design.thumb} video={incoming.design.video} className="rounded-xl border border-line" />
            <p className="mt-4 text-[15px] font-semibold">{incoming.design.name}</p>
            <p className="mt-0.5 text-xs text-muted">{info(incoming.design)}</p>
            {incoming.design.pictures.length > 0 && (
              <p className="mt-3 flex items-center gap-2 text-[13px] text-fg-2">
                <Images className="size-4" />
                {t(incoming.design.pictures.length === 1 ? "settings.designs.onePicture" : "settings.designs.pictures", { n: incoming.design.pictures.length })}
              </p>
            )}
            <p className="mt-3 text-[13px] leading-relaxed text-fg-2">{t("settings.designs.openText")}</p>
          </>
        )}
      </Modal>
      <ConfirmDialog
        open={removing != null}
        title={t("settings.designs.removeTitle")}
        text={t("settings.designs.removeText", { name: removing?.name ?? "" })}
        confirmLabel={t("common.delete")}
        danger
        onConfirm={() => {
          const d = removing!;
          setRemoving(null);
          void run(d.file, () => api.designRemove(d.file));
        }}
        onClose={() => setRemoving(null)}
      />
    </Section>
  );
}
