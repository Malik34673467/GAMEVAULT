import { useCallback, useEffect, useMemo, useRef, useState } from "react";
import { createPortal } from "react-dom";
import {
  ChevronLeft,
  ChevronRight,
  Copy,
  ExternalLink,
  FilePlus2,
  Film,
  FolderCog,
  FolderOpen,
  Heart,
  ImageOff,
  Images,
  LayoutGrid,
  List,
  RefreshCw,
  Search,
  Trash2,
  X,
} from "lucide-react";
import { useLanguage, useT } from "../i18n";
import { api, fileUrl, onEvent, pickFiles } from "../lib/api";
import { guardDemo, isDemo } from "../lib/data";
import { locale } from "../lib/dates";
import { cn, formatBytes } from "../lib/format";
import { useLibrary } from "../stores/library";
import { useSettings } from "../stores/settings";
import { toast } from "../stores/toast";
import type { GameSummary, MediaItem, MediaQuery, NamedItem } from "../types/api";
import { data } from "../lib/data";
import { Button, IconButton } from "../components/ui/Button";
import { EmptyState } from "../components/ui/Feedback";
import { Segmented, Select, TextArea } from "../components/ui/Form";
import { ConfirmDialog } from "../components/ui/Modal";
import { MediaFoldersDialog } from "../components/insights/MediaFolders";

const PAGE = 120;
const IMAGE_EXT = ["png", "jpg", "jpeg", "webp", "bmp", "gif"];
const VIDEO_EXT = ["mp4", "webm", "mov", "mkv"];

const fileName = (p: string) => p.split(/[\\/]/).pop() ?? p;

/** Loads the cached thumbnail once the tile becomes visible. */
function useThumb(item: MediaItem) {
  const ref = useRef<HTMLDivElement>(null);
  const [src, setSrc] = useState<string | null>(null);
  useEffect(() => {
    if (item.kind !== "image" || item.missing) return;
    const el = ref.current;
    if (!el) return;
    let done = false;
    const io = new IntersectionObserver(
      (entries) => {
        if (done || !entries.some((e) => e.isIntersecting)) return;
        done = true;
        io.disconnect();
        api
          .mediaThumbnail(item.id)
          .then((p) => setSrc(fileUrl(p ?? item.path)))
          .catch(() => setSrc(fileUrl(item.path)));
      },
      { rootMargin: "300px" },
    );
    io.observe(el);
    return () => io.disconnect();
  }, [item.id, item.kind, item.path, item.missing]);
  return { ref, src };
}

export function Thumb({ item, className }: { item: MediaItem; className?: string }) {
  const { ref, src } = useThumb(item);
  const [failed, setFailed] = useState(false);
  return (
    <div ref={ref} className={cn("relative overflow-hidden bg-elevated", className)}>
      {item.kind === "image" && src && !failed && (
        <img src={src} alt="" loading="lazy" decoding="async" draggable={false} onError={() => setFailed(true)} className="gv-img size-full object-cover" data-loaded />
      )}
      {(item.kind === "video" || failed || item.missing) && (
        <div className="flex size-full flex-col items-center justify-center gap-1 text-muted">
          {item.missing || failed ? <ImageOff className="size-6" /> : <Film className="size-7" />}
        </div>
      )}
    </div>
  );
}

export function GalleryPage() {
  const t = useT();
  const lang = useLanguage();
  const demo = useSettings((s) => s.values.demoMode);
  const view = useSettings((s) => s.values.galleryView);
  const setSetting = useSettings((s) => s.set);
  const version = useLibrary((s) => s.version);
  const [query, setQuery] = useState<MediaQuery>({});
  const [search, setSearch] = useState("");
  const [items, setItems] = useState<MediaItem[]>([]);
  const [total, setTotal] = useState(0);
  const [games, setGames] = useState<NamedItem[]>([]);
  const [loaded, setLoaded] = useState(false);
  const [scanning, setScanning] = useState(false);
  const [openIndex, setOpenIndex] = useState<number | null>(null);
  const [folders, setFolders] = useState(false);
  const [tick, setTick] = useState(0);

  // Debounced search.
  useEffect(() => {
    const h = setTimeout(() => setQuery((q) => ({ ...q, search: search.trim() || null })), 250);
    return () => clearTimeout(h);
  }, [search]);

  const load = useCallback(async () => {
    if (isDemo()) return;
    try {
      const page = await api.mediaQuery({ ...query, limit: PAGE, offset: 0 });
      setItems(page.items);
      setTotal(page.total);
      setGames(await api.mediaGames());
    } catch (e) {
      toast.error(e);
    } finally {
      setLoaded(true);
    }
  }, [query]);

  useEffect(() => {
    void load();
  }, [load, version, tick]);

  useEffect(() => {
    let stop: (() => void) | undefined;
    void onEvent("gv://media-changed", () => setTick((n) => n + 1)).then((s) => (stop = s));
    return () => stop?.();
  }, []);

  if (demo) return <EmptyState icon={<Images />} title={t("gallery.title")} text={t("statsPage.demo")} />;

  const more = async () => {
    try {
      const page = await api.mediaQuery({ ...query, limit: PAGE, offset: items.length });
      setItems((i) => [...i, ...page.items]);
      setTotal(page.total);
    } catch (e) {
      toast.error(e);
    }
  };

  const scan = async () => {
    setScanning(true);
    try {
      guardDemo();
      const r = await api.mediaScan();
      toast.success(t("gallery.scanned", { added: r.added, removed: r.removed }));
      if (r.unreadableDirs.length) toast.warning(t("gallery.unreadable", { n: r.unreadableDirs.length }));
      setTick((n) => n + 1);
    } catch (e) {
      toast.error(e);
    } finally {
      setScanning(false);
    }
  };

  const addFiles = async () => {
    const files = await pickFiles(t("gallery.mediaFiles"), [...IMAGE_EXT, ...VIDEO_EXT]);
    if (files.length === 0) return;
    try {
      guardDemo();
      const n = await api.mediaImport(files);
      toast.success(t("gallery.added", { n }));
      setTick((x) => x + 1);
    } catch (e) {
      toast.error(e);
    }
  };

  const update = (m: MediaItem) => setItems((list) => list.map((x) => (x.id === m.id ? m : x)));
  const filtersActive = !!(query.search || query.gameId != null || query.kind || query.favoritesOnly || query.from || query.to);

  return (
    <div className="space-y-5 pb-10">
      <header className="flex flex-wrap items-end justify-between gap-4">
        <div>
          <h1 className="text-[26px] font-bold tracking-tight">{t("gallery.title")}</h1>
          <p className="mt-1 text-sm text-fg-2">{t("gallery.subtitle")}</p>
        </div>
        <div className="flex flex-wrap gap-2">
          <Button icon={<FolderCog className="size-4" />} onClick={() => setFolders(true)}>
            {t("gallery.folders")}
          </Button>
          <Button icon={<FilePlus2 className="size-4" />} onClick={() => void addFiles()}>
            {t("gallery.addFiles")}
          </Button>
          <Button variant="primary" loading={scanning} icon={<RefreshCw className="size-4" />} onClick={() => void scan()}>
            {t("gallery.scan")}
          </Button>
        </div>
      </header>

      <div className="flex flex-wrap items-center gap-2">
        <label className="relative min-w-56 flex-1">
          <Search className="pointer-events-none absolute top-1/2 left-3 size-4 -translate-y-1/2 text-muted" />
          <input
            value={search}
            onChange={(e) => setSearch(e.target.value)}
            placeholder={t("gallery.search")}
            className="h-9 w-full rounded-lg border border-line bg-card pr-3 pl-9 text-sm outline-none focus:border-accent/60"
          />
        </label>
        <Select
          aria-label={t("gallery.game")}
          value={query.gameId ?? ""}
          onChange={(e) => setQuery((q) => ({ ...q, gameId: e.target.value === "" ? null : Number(e.target.value) }))}
          className="h-9 w-52"
        >
          <option value="">{t("gallery.allGames")}</option>
          <option value="0">{t("gallery.noGame")}</option>
          {games.map((g) => (
            <option key={g.id} value={g.id}>
              {g.name} ({g.gameCount})
            </option>
          ))}
        </Select>
        <Segmented
          label={t("gallery.kind")}
          value={query.kind ?? "all"}
          onChange={(v) => setQuery((q) => ({ ...q, kind: v === "all" ? null : v }))}
          options={[
            { value: "all", label: t("gallery.kinds.all") },
            { value: "image", label: t("gallery.kinds.image") },
            { value: "video", label: t("gallery.kinds.video") },
          ]}
        />
        <button
          type="button"
          aria-pressed={!!query.favoritesOnly}
          onClick={() => setQuery((q) => ({ ...q, favoritesOnly: !q.favoritesOnly }))}
          className={cn("inline-flex h-9 items-center gap-1.5 rounded-lg border px-3 text-[13px]", query.favoritesOnly ? "border-accent/50 bg-accent/10 text-fg" : "border-line text-muted hover:text-fg")}
        >
          <Heart className={cn("size-4", query.favoritesOnly && "fill-[#ff6b8b] text-[#ff6b8b]")} /> {t("gallery.favorites")}
        </button>
        <div className="flex h-9 items-center gap-1.5 rounded-lg border border-line bg-card px-2 text-xs">
          <input type="date" aria-label={t("statsPage.from")} value={query.from ?? ""} onChange={(e) => setQuery((q) => ({ ...q, from: e.target.value || null }))} className="bg-transparent outline-none" />
          <span className="text-muted">–</span>
          <input type="date" aria-label={t("statsPage.to")} value={query.to ?? ""} onChange={(e) => setQuery((q) => ({ ...q, to: e.target.value || null }))} className="bg-transparent outline-none" />
        </div>
        <Select aria-label={t("gallery.sort")} value={query.oldestFirst ? "old" : "new"} onChange={(e) => setQuery((q) => ({ ...q, oldestFirst: e.target.value === "old" }))} className="h-9 w-36">
          <option value="new">{t("gallery.newest")}</option>
          <option value="old">{t("gallery.oldest")}</option>
        </Select>
        <Segmented
          label={t("gallery.view")}
          iconOnly
          value={view}
          onChange={(v) => void setSetting("galleryView", v).catch(toast.error)}
          options={[
            { value: "grid", label: t("library.gridView"), icon: <LayoutGrid className="size-4" /> },
            { value: "list", label: t("library.listView"), icon: <List className="size-4" /> },
          ]}
        />
      </div>

      {loaded && items.length === 0 ? (
        filtersActive ? (
          <EmptyState icon={<Search />} title={t("gallery.noMatches")} action={<Button onClick={() => { setSearch(""); setQuery({}); }}>{t("gallery.resetFilters")}</Button>} />
        ) : (
          <EmptyState
            icon={<Images />}
            title={t("gallery.empty")}
            text={t("gallery.emptyHint")}
            action={
              <div className="flex gap-2">
                <Button onClick={() => setFolders(true)}>{t("gallery.folders")}</Button>
                <Button variant="primary" loading={scanning} onClick={() => void scan()}>
                  {t("gallery.scan")}
                </Button>
              </div>
            }
          />
        )
      ) : view === "grid" ? (
        <ul className="grid grid-cols-[repeat(auto-fill,minmax(220px,1fr))] gap-3">
          {items.map((m, i) => (
            <li key={m.id} className="gv-cv group relative">
              <button type="button" onClick={() => setOpenIndex(i)} className="block w-full overflow-hidden rounded-xl ring-1 ring-line hover:ring-accent/60" aria-label={fileName(m.path)}>
                <Thumb item={m} className="aspect-video w-full" />
              </button>
              <div className="pointer-events-none absolute inset-x-0 bottom-0 rounded-b-xl bg-gradient-to-t from-black/75 to-transparent px-2.5 pt-6 pb-2 opacity-0 transition-opacity group-hover:opacity-100">
                <p className="truncate text-[11.5px] font-medium text-white">{m.gameTitle ?? fileName(m.path)}</p>
                <p className="text-[10.5px] text-white/75">{new Date(m.takenAt).toLocaleString(locale(lang), { dateStyle: "medium", timeStyle: "short" })}</p>
              </div>
              {m.isFavorite && <Heart className="absolute top-2 right-2 size-4 fill-[#ff6b8b] text-[#ff6b8b] drop-shadow" />}
              {m.kind === "video" && <Film className="absolute top-2 left-2 size-4 text-white drop-shadow" />}
            </li>
          ))}
        </ul>
      ) : (
        <ul className="overflow-hidden rounded-xl border border-line">
          {items.map((m, i) => (
            <li key={m.id} className="border-b border-line/70 last:border-0">
              <button type="button" onClick={() => setOpenIndex(i)} className="flex w-full items-center gap-4 px-3 py-2 text-left hover:bg-elevated/50">
                <Thumb item={m} className="aspect-video w-28 shrink-0 rounded-md" />
                <div className="min-w-0 flex-1">
                  <p className="truncate text-[13px] font-medium">{fileName(m.path)}</p>
                  <p className="truncate text-xs text-muted">
                    {m.gameTitle ?? t("gallery.noGame")}
                    {m.tags.length > 0 && ` · ${m.tags.map((x) => `#${x}`).join(" ")}`}
                    {m.missing && ` · ${t("gallery.missing")}`}
                  </p>
                </div>
                <span className="w-40 shrink-0 text-xs text-fg-2">{new Date(m.takenAt).toLocaleString(locale(lang), { dateStyle: "medium", timeStyle: "short" })}</span>
                <span className="w-20 shrink-0 text-right text-xs text-muted">{formatBytes(m.sizeBytes, lang)}</span>
                {m.isFavorite ? <Heart className="size-4 shrink-0 fill-[#ff6b8b] text-[#ff6b8b]" /> : <span className="size-4 shrink-0" />}
              </button>
            </li>
          ))}
        </ul>
      )}

      {items.length < total && (
        <div className="flex justify-center">
          <Button variant="ghost" onClick={() => void more()}>
            {t("gallery.loadMore", { shown: items.length, total })}
          </Button>
        </div>
      )}

      {openIndex != null && items[openIndex] && (
        <Viewer
          items={items}
          index={openIndex}
          onIndex={setOpenIndex}
          onClose={() => setOpenIndex(null)}
          onChange={update}
          onRemoved={(id) => {
            setItems((l) => l.filter((x) => x.id !== id));
            setTotal((n) => n - 1);
            setOpenIndex(null);
          }}
        />
      )}
      {folders && (
        <MediaFoldersDialog
          onClose={(changed) => {
            setFolders(false);
            if (changed) void scan();
          }}
        />
      )}
    </div>
  );
}

export function Viewer(props: {
  items: MediaItem[];
  index: number;
  onIndex: (i: number) => void;
  onClose: () => void;
  onChange: (m: MediaItem) => void;
  onRemoved: (id: number) => void;
}) {
  const t = useT();
  const lang = useLanguage();
  const m = props.items[props.index]!;
  const [games, setGames] = useState<GameSummary[]>([]);
  const [description, setDescription] = useState(m.description ?? "");
  const [tagInput, setTagInput] = useState("");
  const [removing, setRemoving] = useState(false);
  const src = useMemo(() => (m.missing ? null : fileUrl(m.path)), [m.path, m.missing]);

  useEffect(() => {
    data.queryGames({ sort: "title", sortDir: "asc" }).then(setGames).catch(() => setGames([]));
  }, []);
  useEffect(() => setDescription(m.description ?? ""), [m.id, m.description]);

  const { onIndex, onClose, index, items } = props;
  useEffect(() => {
    const onKey = (e: KeyboardEvent) => {
      const typing = (e.target as HTMLElement).closest("input, textarea, select");
      if (e.key === "Escape") onClose();
      if (typing) return;
      if (e.key === "ArrowRight" && index < items.length - 1) onIndex(index + 1);
      if (e.key === "ArrowLeft" && index > 0) onIndex(index - 1);
    };
    window.addEventListener("keydown", onKey);
    return () => window.removeEventListener("keydown", onKey);
  }, [index, items.length, onIndex, onClose]);

  const save = async (u: Parameters<typeof api.mediaUpdate>[1]) => {
    try {
      guardDemo();
      props.onChange(await api.mediaUpdate(m.id, u));
    } catch (e) {
      toast.error(e);
    }
  };
  const addTag = () => {
    const tag = tagInput.trim();
    setTagInput("");
    if (!tag || m.tags.some((x) => x.toLowerCase() === tag.toLowerCase())) return;
    void save({ tags: [...m.tags, tag] });
  };

  return createPortal(
    <div className="gv-fade-in fixed inset-0 z-50 flex bg-black/92" role="dialog" aria-modal="true" aria-label={fileName(m.path)}>
      <div className="relative flex min-w-0 flex-1 items-center justify-center p-6">
        {m.missing ? (
          <EmptyState icon={<ImageOff />} title={t("gallery.missing")} text={m.path} />
        ) : m.kind === "image" ? (
          <img src={src ?? undefined} alt={m.description ?? fileName(m.path)} className="max-h-full max-w-full object-contain" />
        ) : (
          // eslint-disable-next-line jsx-a11y/media-has-caption
          <video key={m.id} src={src ?? undefined} controls autoPlay className="max-h-full max-w-full" onError={() => toast.info(t("gallery.videoUnsupported"))} />
        )}
        {props.index > 0 && (
          <button type="button" aria-label={t("gallery.previous")} onClick={() => props.onIndex(props.index - 1)} className="absolute top-1/2 left-4 flex size-11 -translate-y-1/2 items-center justify-center rounded-full bg-white/10 text-white hover:bg-white/20">
            <ChevronLeft className="size-6" />
          </button>
        )}
        {props.index < props.items.length - 1 && (
          <button type="button" aria-label={t("gallery.next")} onClick={() => props.onIndex(props.index + 1)} className="absolute top-1/2 right-4 flex size-11 -translate-y-1/2 items-center justify-center rounded-full bg-white/10 text-white hover:bg-white/20">
            <ChevronRight className="size-6" />
          </button>
        )}
        <span className="absolute bottom-4 left-1/2 -translate-x-1/2 rounded-full bg-black/60 px-3 py-1 text-xs text-white/80 tabular-nums">
          {props.index + 1} / {props.items.length}
        </span>
      </div>

      <aside className="flex w-[340px] shrink-0 flex-col border-l border-line bg-card">
        <div className="flex items-center justify-between border-b border-line px-5 py-3.5">
          <p className="truncate text-sm font-semibold" title={fileName(m.path)}>
            {fileName(m.path)}
          </p>
          <IconButton label={t("common.close")} size="sm" onClick={props.onClose}>
            <X className="size-4" />
          </IconButton>
        </div>
        <div className="flex-1 space-y-5 overflow-y-auto px-5 py-4 text-[13px]">
          <div className="flex items-center gap-2">
            <Button
              size="sm"
              icon={<Heart className={cn("size-4", m.isFavorite && "fill-[#ff6b8b] text-[#ff6b8b]")} />}
              onClick={() => void save({ isFavorite: !m.isFavorite })}
            >
              {m.isFavorite ? t("gallery.unfavorite") : t("gallery.favorite")}
            </Button>
          </div>
          <dl className="space-y-1.5 text-xs">
            <div className="flex justify-between gap-3">
              <dt className="text-muted">{t("gallery.date")}</dt>
              <dd>{new Date(m.takenAt).toLocaleString(locale(lang), { dateStyle: "medium", timeStyle: "short" })}</dd>
            </div>
            <div className="flex justify-between gap-3">
              <dt className="text-muted">{t("gallery.size")}</dt>
              <dd>{formatBytes(m.sizeBytes, lang)}</dd>
            </div>
            <div className="flex justify-between gap-3">
              <dt className="text-muted">{t("gallery.source")}</dt>
              <dd>{t(m.source === "scan" ? "gallery.fromScan" : "gallery.fromImport")}</dd>
            </div>
          </dl>
          <div>
            <p className="mb-1.5 text-xs text-muted">{t("gallery.game")}</p>
            <Select value={m.gameId ?? ""} onChange={(e) => void save({ gameId: e.target.value ? Number(e.target.value) : null })} className="w-full">
              <option value="">{t("gallery.noGame")}</option>
              {games.map((g) => (
                <option key={g.id} value={g.id}>
                  {g.title}
                </option>
              ))}
            </Select>
          </div>
          <div>
            <p className="mb-1.5 text-xs text-muted">{t("gallery.description")}</p>
            <TextArea value={description} onChange={(e) => setDescription(e.target.value)} maxLength={2000} className="min-h-20" />
            {description !== (m.description ?? "") && (
              <div className="mt-2 flex justify-end">
                <Button size="sm" variant="primary" onClick={() => void save({ description: description.trim() || null })}>
                  {t("common.save")}
                </Button>
              </div>
            )}
          </div>
          <div>
            <p className="mb-1.5 text-xs text-muted">{t("gallery.tags")}</p>
            <div className="flex flex-wrap items-center gap-1.5">
              {m.tags.map((tag) => (
                <span key={tag} className="inline-flex items-center gap-1 rounded-lg border border-line bg-elevated py-0.5 pr-1 pl-2.5 text-xs">
                  #{tag}
                  <button type="button" aria-label={`${t("common.remove")}: ${tag}`} onClick={() => void save({ tags: m.tags.filter((x) => x !== tag) })} className="rounded p-0.5 text-muted hover:text-fg">
                    <X className="size-3" />
                  </button>
                </span>
              ))}
              <input
                value={tagInput}
                onChange={(e) => setTagInput(e.target.value)}
                onKeyDown={(e) => {
                  if (e.key === "Enter" || e.key === ",") {
                    e.preventDefault();
                    addTag();
                  }
                }}
                onBlur={addTag}
                maxLength={40}
                placeholder={t("game.addTag")}
                className="h-7 w-32 rounded-lg border border-dashed border-line bg-transparent px-2.5 text-xs placeholder:text-muted focus:border-accent focus:outline-none"
              />
            </div>
          </div>
          <div>
            <p className="mb-1.5 text-xs text-muted">{t("gallery.path")}</p>
            <p className="font-mono text-[11px] break-all text-fg-2" data-selectable>
              {m.path}
            </p>
          </div>
        </div>
        <div className="grid grid-cols-2 gap-2 border-t border-line p-4">
          <Button
            size="sm"
            icon={<Copy className="size-4" />}
            onClick={() =>
              void navigator.clipboard
                .writeText(m.path)
                .then(() => toast.success(t("gallery.copied")))
                .catch(toast.error)
            }
          >
            {t("gallery.copyPath")}
          </Button>
          <Button size="sm" icon={<ExternalLink className="size-4" />} disabled={m.missing} onClick={() => void api.mediaOpen(m.id).catch(toast.error)}>
            {t("gallery.open")}
          </Button>
          <Button size="sm" icon={<FolderOpen className="size-4" />} disabled={m.missing} onClick={() => void api.mediaReveal(m.id).catch(toast.error)}>
            {t("gallery.reveal")}
          </Button>
          <Button size="sm" variant="ghost" icon={<Trash2 className="size-4" />} onClick={() => setRemoving(true)}>
            {t("common.remove")}
          </Button>
        </div>
      </aside>
      {removing && (
        <ConfirmDialog
          open
          title={t("gallery.removeTitle")}
          text={t("gallery.removeText")}
          confirmLabel={t("gallery.remove")}
          onClose={() => setRemoving(false)}
          onConfirm={async () => {
            try {
              guardDemo();
              await api.mediaRemove([m.id]);
              setRemoving(false);
              props.onRemoved(m.id);
            } catch (e) {
              toast.error(e);
            }
          }}
        />
      )}
    </div>,
    document.body,
  );
}
