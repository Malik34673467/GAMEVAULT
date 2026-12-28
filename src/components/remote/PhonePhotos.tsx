import { useEffect, useState } from "react";
import { Check, Download, FolderOpen, Images, Loader2, RefreshCw } from "lucide-react";
import { useLanguage, useT } from "../../i18n";
import { api } from "../../lib/api";
import { cn, formatBytes } from "../../lib/format";
import { toast } from "../../stores/toast";
import type { PhonePhoto, RemoteDevice } from "../../types/api";
import { Button } from "../ui/Button";
import { Select } from "../ui/Form";

/**
 * The newest photos of a phone. Nothing is loaded before the click: the photos would
 * otherwise be on the screen every time somebody opens this page.
 */
export function PhonePhotos({ devices }: { devices: RemoteDevice[] }) {
  const t = useT();
  const lang = useLanguage();
  const online = devices.filter((d) => d.online);
  const [picked, setPicked] = useState<string | null>(null);
  const [photos, setPhotos] = useState<PhonePhoto[] | null>(null);
  const [more, setMore] = useState(false);
  const [busy, setBusy] = useState(false);
  const [got, setGot] = useState<Record<string, "asking" | "done">>({});

  const device = online.find((d) => d.id === picked) ?? online[0] ?? null;
  const id = device?.id ?? null;
  useEffect(() => {
    setPhotos(null);
    setMore(false);
    setGot({});
  }, [id]);
  // Switched off on the phone: gone from the PC, too.
  const allowed = device?.info.photos;
  useEffect(() => {
    if (!allowed) setPhotos(null);
  }, [allowed]);

  const load = async (offset: number) => {
    if (!id) return;
    setBusy(true);
    try {
      const p = await api.remotePhotos(id, offset);
      setPhotos((old) => (offset === 0 ? p.photos : [...(old ?? []), ...p.photos.filter((n) => !old?.some((o) => o.id === n.id))]));
      setMore(p.more);
    } catch (e) {
      toast.error(e);
    } finally {
      setBusy(false);
    }
  };

  const get = async (p: PhonePhoto) => {
    if (!id || got[p.id]) return;
    setGot((g) => ({ ...g, [p.id]: "asking" }));
    try {
      await api.remotePhotoGet(id, p.id);
      setGot((g) => ({ ...g, [p.id]: "done" }));
    } catch (e) {
      toast.error(e);
      setGot(({ [p.id]: _, ...rest }) => rest);
    }
  };

  const files = device?.permissions.includes("files") ?? false;
  const note = !device
    ? t("remote.photos.offline")
    : allowed == null
      ? t("remote.photos.old")
      : !allowed
        ? t("remote.photos.off", { name: device.name })
        : null;

  return (
    <section>
      <div className="mb-1 flex flex-wrap items-center justify-between gap-2">
        <h2 className="text-[17px] font-semibold">{t("remote.photos.title")}</h2>
        <div className="flex items-center gap-2">
          {online.length > 1 && (
            <Select value={id ?? ""} onChange={(e) => setPicked(e.target.value)} className="w-44" aria-label={t("remote.photos.phone")}>
              {online.map((d) => (
                <option key={d.id} value={d.id}>
                  {d.name}
                </option>
              ))}
            </Select>
          )}
          {photos && (
            <>
              <Button size="sm" variant="ghost" icon={<FolderOpen className="size-3.5" />} onClick={() => api.remoteOpenFolder("inbox").catch(toast.error)}>
                {t("remote.files.inbox")}
              </Button>
              <Button size="sm" variant="ghost" icon={<RefreshCw className={cn("size-3.5", busy && "animate-spin")} />} disabled={busy} onClick={() => void load(0)}>
                {t("remote.photos.reload")}
              </Button>
            </>
          )}
        </div>
      </div>
      <p className="mb-3 text-xs text-muted">{t("remote.photos.hint")}</p>
      {note || !photos ? (
        <div className="flex flex-col items-center gap-3 rounded-xl border border-dashed border-line px-4 py-6 text-center text-sm text-fg-2">
          {note ? (
            <p className="max-w-lg">{note}</p>
          ) : (
            <Button icon={busy ? <Loader2 className="size-4 animate-spin" /> : <Images className="size-4" />} disabled={busy} onClick={() => void load(0)}>
              {t(busy ? "remote.photos.loading" : "remote.photos.show")}
            </Button>
          )}
        </div>
      ) : photos.length === 0 ? (
        <p className="rounded-xl border border-dashed border-line px-4 py-6 text-center text-sm text-muted">{t("remote.photos.none")}</p>
      ) : (
        <>
          {!files && <p className="mb-2 text-xs text-warning">{t("remote.photos.needFiles")}</p>}
          <ul className="grid grid-cols-[repeat(auto-fill,minmax(108px,1fr))] gap-2">
            {photos.map((p) => {
              const st = got[p.id];
              return (
                <li key={p.id}>
                  <button
                    type="button"
                    disabled={!files || st === "asking"}
                    onClick={() => void get(p)}
                    title={`${p.name} · ${formatBytes(p.size, lang)} · ${new Date(p.taken).toLocaleString(lang)}`}
                    aria-label={t("remote.photos.get", { name: p.name })}
                    className="group relative block aspect-square w-full overflow-hidden rounded-lg border border-line bg-elevated transition-colors duration-150 enabled:hover:border-accent"
                  >
                    <img src={`data:image/jpeg;base64,${p.thumb}`} alt="" className="size-full object-cover transition-transform duration-200 group-enabled:group-hover:scale-105" />
                    <span
                      className={cn(
                        "absolute inset-0 flex items-center justify-center bg-black/50 text-white transition-opacity duration-150",
                        st ? "opacity-100" : "opacity-0 group-enabled:group-hover:opacity-100 group-focus-visible:opacity-100",
                      )}
                    >
                      {st === "asking" ? <Loader2 className="size-5 animate-spin" /> : st === "done" ? <Check className="size-5" /> : <Download className="size-5" />}
                    </span>
                  </button>
                </li>
              );
            })}
          </ul>
          {more && (
            <Button className="mt-3" size="sm" disabled={busy} onClick={() => void load(photos.length)}>
              {t(busy ? "remote.photos.loading" : "remote.photos.more")}
            </Button>
          )}
        </>
      )}
    </section>
  );
}
