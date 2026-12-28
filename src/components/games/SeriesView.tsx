import { useCallback, useEffect, useMemo, useState } from "react";
import { ChevronDown, Library, Pencil } from "lucide-react";
import { useLanguage, useT } from "../../i18n";
import { api } from "../../lib/api";
import { isDemo } from "../../lib/data";
import { cn, formatPlaytime } from "../../lib/format";
import { STATUS_COLOR } from "../../lib/status";
import { openDialog } from "../../stores/dialogs";
import { useLibrary } from "../../stores/library";
import { useNav } from "../../stores/nav";
import { toast } from "../../stores/toast";
import type { GameSeries } from "../../types/api";
import { Button, IconButton } from "../ui/Button";
import { EmptyState, Skeleton } from "../ui/Feedback";
import { Field, TextInput } from "../ui/Form";
import { Modal, PromptDialog } from "../ui/Modal";
import { GameCard } from "./GameCard";
import { GameCover } from "./GameCover";

function useSeries(): { list: GameSeries[] | null; reload: () => void } {
  const version = useLibrary((s) => s.version);
  const [list, setList] = useState<GameSeries[] | null>(null);
  const reload = useCallback(() => {
    if (isDemo()) return setList([]);
    api.series().then(setList).catch(() => setList([]));
  }, []);
  useEffect(reload, [reload, version]);
  return { list, reload };
}

/** Bar with one piece per part, coloured by status. */
function Parts({ s }: { s: GameSeries }) {
  const t = useT();
  return (
    <div className="flex gap-1" role="img" aria-label={t("series.progress", { done: s.completed, total: s.games.length })}>
      {s.games.map((g) => (
        <span
          key={g.id}
          title={`${g.title}: ${t(`completion.${g.completionStatus}`)}`}
          className="h-1.5 min-w-1.5 flex-1 rounded-full"
          style={{ background: g.completionStatus === "none" ? "var(--gv-line-strong)" : STATUS_COLOR[g.completionStatus] }}
        />
      ))}
    </div>
  );
}

/** Library view "Spielreihen". */
export function SeriesView() {
  const t = useT();
  const lang = useLanguage();
  const { list, reload } = useSeries();
  const [open, setOpen] = useState<string | null>(null);
  const [rename, setRename] = useState<GameSeries | null>(null);
  if (list == null) {
    return (
      <div className="space-y-4">
        {[0, 1, 2].map((i) => (
          <Skeleton key={i} className="h-32 w-full rounded-xl" />
        ))}
      </div>
    );
  }
  if (list.length === 0) return <EmptyState icon={<Library />} title={t("series.emptyTitle")} text={t("series.emptyText")} />;
  return (
    <div className="space-y-4 pb-10">
      {list.map((s) => {
        const expanded = open === s.name;
        return (
          <section key={s.name} className="gv-cv-row rounded-xl border border-line bg-card">
            <div className="flex items-center gap-5 px-5 py-4">
              <button type="button" onClick={() => setOpen(expanded ? null : s.name)} aria-expanded={expanded} className="flex min-w-0 flex-1 items-center gap-5 text-left">
                {/* Covers like a hand of cards */}
                <span className="flex w-46 shrink-0 items-end pl-2">
                  {s.games.slice(0, 4).map((g, i) => (
                    <span key={g.id} className="-ml-6 w-14 shrink-0 origin-bottom drop-shadow-lg first:ml-0" style={{ transform: `rotate(${(i - Math.min(3, s.games.length - 1) / 2) * 5}deg)`, zIndex: i }}>
                      <GameCover title={g.title} path={g.coverPath} banner={g.bannerPath} rounded="rounded-md" showTitle={false} className="text-[9px] ring-1 ring-black/30" />
                    </span>
                  ))}
                </span>
                <span className="min-w-0 flex-1">
                  <span className="block truncate text-[17px] font-semibold">{s.name}</span>
                  <span className="mt-0.5 mb-2.5 block text-[13px] text-fg-2">
                    {t("series.progress", { done: s.completed, total: s.games.length })} · {formatPlaytime(s.playtimeSeconds, lang)}
                  </span>
                  <Parts s={s} />
                </span>
                <ChevronDown className={cn("size-5 shrink-0 text-muted transition-transform", expanded && "rotate-180")} />
              </button>
              <IconButton size="sm" label={t("series.rename")} onClick={() => setRename(s)}>
                <Pencil className="size-3.5" />
              </IconButton>
            </div>
            {expanded && (
              <div className="grid grid-cols-[repeat(auto-fill,minmax(150px,1fr))] gap-x-5 gap-y-6 border-t border-line px-5 py-5">
                {s.games.map((g) => (
                  <div key={g.id}>
                    <GameCard game={g} />
                    {g.year && <p className="mt-0.5 px-0.5 text-[11px] text-muted">{g.year}</p>}
                  </div>
                ))}
              </div>
            )}
          </section>
        );
      })}
      <p className="text-xs text-muted">{t("series.hint")}</p>
      {rename && (
        <PromptDialog
          open
          title={t("series.rename")}
          label={t("series.name")}
          initial={rename.name}
          confirmLabel={t("common.save")}
          onClose={() => setRename(null)}
          onConfirm={(name) => {
            if (!name.trim() || name.trim() === rename.name) return setRename(null);
            api
              .renameSeries(rename.games.map((g) => g.id), name.trim())
              .then(() => {
                setRename(null);
                reload();
              })
              .catch(toast.error);
          }}
        />
      )}
    </div>
  );
}

/** On the page of a game: the other parts of its series. */
export function GameSeriesRow({ gameId }: { gameId: number }) {
  const t = useT();
  const { list } = useSeries();
  const navigate = useNav((s) => s.navigate);
  const s = list?.find((x) => x.games.some((g) => g.id === gameId));
  if (!s || s.games.length < 2) return null;
  return (
    <section>
      <div className="mb-3 flex items-baseline justify-between gap-4">
        <h2 className="text-[15px] font-semibold">
          {t("series.partOf", { name: s.name })} <span className="text-sm font-normal text-muted">{t("series.progress", { done: s.completed, total: s.games.length })}</span>
        </h2>
        <button type="button" onClick={() => openDialog({ kind: "series", gameId })} className="text-xs text-accent hover:underline">
          {t("series.change")}
        </button>
      </div>
      <ul className="gv-no-scrollbar flex gap-3 overflow-x-auto pb-1">
        {s.games.map((g) => (
          <li key={g.id} className="w-24 shrink-0">
            <button type="button" onClick={() => navigate("game", g.id)} aria-current={g.id === gameId ? "true" : undefined} title={g.title} className="block w-full text-left">
              <GameCover title={g.title} path={g.coverPath} banner={g.bannerPath} rounded="rounded-lg" className={cn("text-[11px]", g.id === gameId ? "ring-2 ring-accent" : "opacity-80 hover:opacity-100")} />
              <span className="mt-1.5 flex items-center gap-1.5 text-[11px] text-fg-2">
                <span className="size-1.5 shrink-0 rounded-full" style={{ background: STATUS_COLOR[g.completionStatus] }} />
                <span className="truncate">{g.year ?? t(`completion.${g.completionStatus}`)}</span>
              </span>
            </button>
          </li>
        ))}
      </ul>
    </section>
  );
}

/** "Reihe ändern": which series a game belongs to. */
export function SeriesDialog({ gameId, onClose }: { gameId: number; onClose: () => void }) {
  const t = useT();
  const { list } = useSeries();
  const current = useMemo(() => list?.find((s) => s.games.some((g) => g.id === gameId))?.name ?? "", [list, gameId]);
  const [name, setName] = useState<string | null>(null);
  const value = name ?? current;
  const apply = async (job: Promise<void>) => {
    try {
      await job;
      useLibrary.getState().bump();
      onClose();
    } catch (e) {
      toast.error(e);
    }
  };
  return (
    <Modal
      open
      onClose={onClose}
      title={t("series.dialogTitle")}
      width="sm"
      footer={
        <>
          <Button variant="ghost" onClick={() => void apply(api.resetSeries(gameId))}>
            {t("series.auto")}
          </Button>
          <Button variant="primary" onClick={() => void apply(api.setSeries(gameId, value.trim() || null))}>
            {t("common.save")}
          </Button>
        </>
      }
    >
      <Field label={t("series.name")} hint={t("series.dialogHint")}>
        <TextInput value={value} maxLength={80} list="gv-series" onChange={(e) => setName(e.target.value)} />
        <datalist id="gv-series">
          {list?.map((s) => (
            <option key={s.name} value={s.name} />
          ))}
        </datalist>
      </Field>
    </Modal>
  );
}
