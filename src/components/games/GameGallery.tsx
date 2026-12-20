import { useCallback, useEffect, useState } from "react";
import { Images } from "lucide-react";
import { useLanguage, useT } from "../../i18n";
import { api, onEvent } from "../../lib/api";
import { isDemo } from "../../lib/data";
import { locale } from "../../lib/dates";
import { useLibrary } from "../../stores/library";
import { useNav } from "../../stores/nav";
import { toast } from "../../stores/toast";
import type { MediaItem } from "../../types/api";
import { Thumb, Viewer } from "../../pages/GalleryPage";
import { Button } from "../ui/Button";
import { EmptyState } from "../ui/Feedback";

const PAGE = 120;

/**
 * Screenshots and videos from the gallery that belong to one game – on the game's page
 * in the library. `preview`: a short strip (overview), hidden while there is nothing.
 */
export function GameGallery({ gameId, preview, onShowAll }: { gameId: number; preview?: boolean; onShowAll?: () => void }) {
  const t = useT();
  const lang = useLanguage();
  const navigate = useNav((s) => s.navigate);
  const version = useLibrary((s) => s.version);
  const [items, setItems] = useState<MediaItem[]>([]);
  const [total, setTotal] = useState(0);
  const [loaded, setLoaded] = useState(false);
  const [open, setOpen] = useState<number | null>(null);
  const [tick, setTick] = useState(0);
  const limit = preview ? 6 : PAGE;

  const load = useCallback(async () => {
    if (isDemo()) return setLoaded(true);
    try {
      const page = await api.mediaQuery({ gameId, limit, offset: 0 });
      setItems(page.items);
      setTotal(page.total);
    } catch (e) {
      if (!preview) toast.error(e);
    } finally {
      setLoaded(true);
    }
  }, [gameId, limit, preview]);

  useEffect(() => {
    void load();
  }, [load, version, tick]);
  useEffect(() => {
    let stop: (() => void) | undefined;
    void onEvent("gv://media-changed", () => setTick((n) => n + 1)).then((s) => (stop = s));
    return () => stop?.();
  }, []);

  const more = async () => {
    try {
      const page = await api.mediaQuery({ gameId, limit: PAGE, offset: items.length });
      setItems((l) => [...l, ...page.items]);
      setTotal(page.total);
    } catch (e) {
      toast.error(e);
    }
  };

  if (!loaded) return null;
  if (items.length === 0) {
    if (preview) return null;
    return (
      <EmptyState
        icon={<Images />}
        title={t("game.galleryEmpty")}
        text={t("game.galleryEmptyText")}
        action={<Button onClick={() => navigate("gallery")}>{t("game.openGallery")}</Button>}
      />
    );
  }

  return (
    <section className={preview ? undefined : "pb-10"}>
      {preview && (
        <div className="mb-3 flex items-baseline justify-between gap-4">
          <h2 className="text-[15px] font-semibold">
            {t("game.tabs.gallery")} <span className="text-sm font-normal text-muted">{total}</span>
          </h2>
          {onShowAll && (
            <button type="button" onClick={onShowAll} className="text-xs text-accent hover:underline">
              {t("game.galleryAll")}
            </button>
          )}
        </div>
      )}
      <ul className={preview ? "grid grid-cols-3 gap-2.5" : "grid grid-cols-[repeat(auto-fill,minmax(220px,1fr))] gap-3"}>
        {items.map((m, i) => (
          <li key={m.id} className="group relative">
            <button
              type="button"
              onClick={() => setOpen(i)}
              className="block w-full overflow-hidden rounded-xl ring-1 ring-line hover:ring-accent/60"
              aria-label={m.description ?? new Date(m.takenAt).toLocaleString(locale(lang))}
            >
              <Thumb item={m} className="aspect-video w-full" />
            </button>
            {!preview && (
              <div className="pointer-events-none absolute inset-x-0 bottom-0 rounded-b-xl bg-gradient-to-t from-black/75 to-transparent px-2.5 pt-6 pb-2 opacity-0 transition-opacity group-hover:opacity-100">
                <p className="text-[10.5px] text-white/80">
                  {new Date(m.takenAt).toLocaleString(locale(lang), { dateStyle: "medium", timeStyle: "short" })}
                </p>
              </div>
            )}
          </li>
        ))}
      </ul>
      {!preview && items.length < total && (
        <div className="mt-4 flex justify-center">
          <Button variant="ghost" onClick={() => void more()}>
            {t("gallery.loadMore", { shown: items.length, total })}
          </Button>
        </div>
      )}
      {open != null && items[open] && (
        <Viewer
          items={items}
          index={open}
          onIndex={setOpen}
          onClose={() => setOpen(null)}
          onChange={(m) => {
            // Moved to another game: it no longer belongs here.
            if (m.gameId !== gameId) {
              setItems((l) => l.filter((x) => x.id !== m.id));
              setTotal((n) => n - 1);
              setOpen(null);
            } else setItems((l) => l.map((x) => (x.id === m.id ? m : x)));
          }}
          onRemoved={(id) => {
            setItems((l) => l.filter((x) => x.id !== id));
            setTotal((n) => n - 1);
            setOpen(null);
          }}
        />
      )}
    </section>
  );
}
