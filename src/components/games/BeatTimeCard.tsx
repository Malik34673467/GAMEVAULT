import { useEffect, useState } from "react";
import { ExternalLink, Flag, Pencil } from "lucide-react";
import { useLanguage, useT } from "../../i18n";
import { api } from "../../lib/api";
import { isDemo } from "../../lib/data";
import { cn, formatPlaytime } from "../../lib/format";
import { hoursText, parseHours } from "../../lib/pick";
import { useLibrary } from "../../stores/library";
import { toast } from "../../stores/toast";
import type { BeatTimes, GameDetails } from "../../types/api";
import { Button, IconButton } from "../ui/Button";
import { Field, TextInput } from "../ui/Form";
import { Modal } from "../ui/Modal";

const PARTS = ["main", "extra", "full"] as const;
const NONE: BeatTimes = { main: null, extra: null, full: null };

/** "Durchspielzeit": how far the play time is through the story. */
export function BeatTimeCard({ game }: { game: GameDetails }) {
  const t = useT();
  const lang = useLanguage();
  const [times, setTimes] = useState<BeatTimes>(NONE);
  const [edit, setEdit] = useState(false);
  const endless = game.completionStatus === "endless";

  useEffect(() => {
    if (isDemo()) return setTimes({ ...NONE, main: game.beatMinutes });
    api.beatTimes(game.id).then(setTimes).catch(() => setTimes(NONE));
  }, [game.id, game.beatMinutes]);

  const rows = PARTS.filter((p) => times[p] != null);
  return (
    <section className="rounded-xl border border-line bg-card px-5 py-4">
      <div className="flex items-center justify-between">
        <h2 className="flex items-center gap-2 text-[15px] font-semibold">
          <Flag className="size-4 text-accent" /> {t("beat.title")}
        </h2>
        <IconButton size="sm" label={t("beat.edit")} onClick={() => setEdit(true)} disabled={isDemo()}>
          <Pencil className="size-3.5" />
        </IconButton>
      </div>
      {rows.length === 0 ? (
        <p className="mt-1.5 text-[13px] text-muted">
          {endless ? t("beat.endless") : t("beat.empty")}{" "}
          {!endless && !isDemo() && (
            <button type="button" className="text-accent-2 hover:underline" onClick={() => setEdit(true)}>
              {t("beat.enter")}
            </button>
          )}
        </p>
      ) : (
        <ul className="mt-3 space-y-3">
          {rows.map((p) => {
            const total = times[p]! * 60;
            const part = Math.min(1, game.playtimeSeconds / total);
            const left = total - game.playtimeSeconds;
            return (
              <li key={p}>
                <div className="mb-1 flex items-baseline justify-between gap-3 text-[13px]">
                  <span>{t(`beat.${p}`)}</span>
                  <span className="text-xs text-fg-2 tabular-nums">
                    {formatPlaytime(game.playtimeSeconds, lang)} / {formatPlaytime(total, lang)}
                  </span>
                </div>
                <div className="h-2 overflow-hidden rounded-full bg-elevated" role="progressbar" aria-valuemin={0} aria-valuemax={100} aria-valuenow={Math.round(part * 100)} aria-label={t(`beat.${p}`)}>
                  <div className={cn("h-full rounded-full transition-[width] duration-700", game.completionStatus === "completed" ? "bg-success" : "bg-accent")} style={{ width: `${Math.max(part * 100, part > 0 ? 2 : 0)}%` }} />
                </div>
                <p className="mt-1 text-[11px] text-muted">{left > 0 ? t("beat.left", { time: formatPlaytime(left, lang), percent: Math.round(part * 100) }) : t("beat.over")}</p>
              </li>
            );
          })}
        </ul>
      )}
      {edit && (
        <EditTimes
          game={game}
          initial={times}
          onClose={() => setEdit(false)}
          onSaved={(v) => {
            setTimes(v);
            setEdit(false);
            useLibrary.getState().bump();
          }}
        />
      )}
    </section>
  );
}

function EditTimes({ game, initial, onClose, onSaved }: { game: GameDetails; initial: BeatTimes; onClose: () => void; onSaved: (v: BeatTimes) => void }) {
  const t = useT();
  const lang = useLanguage();
  const [text, setText] = useState(() => ({ main: hoursText(initial.main, lang), extra: hoursText(initial.extra, lang), full: hoursText(initial.full, lang) }));
  const parsed = { main: parseHours(text.main), extra: parseHours(text.extra), full: parseHours(text.full) };
  const ok = PARTS.every((p) => parsed[p] !== undefined);
  const save = async () => {
    if (!ok) return;
    try {
      const v = parsed as BeatTimes;
      await api.setBeatTimes(game.id, v);
      onSaved(v);
    } catch (e) {
      toast.error(e);
    }
  };
  return (
    <Modal
      open
      onClose={onClose}
      title={t("beat.editTitle", { title: game.title })}
      width="sm"
      footer={
        <>
          <Button variant="ghost" onClick={onClose}>
            {t("common.cancel")}
          </Button>
          <Button variant="primary" disabled={!ok} onClick={() => void save()}>
            {t("common.save")}
          </Button>
        </>
      }
    >
      <form
        className="space-y-4"
        onSubmit={(e) => {
          e.preventDefault();
          void save();
        }}
      >
        {PARTS.map((p) => (
          <Field key={p} label={t(`beat.${p}`)} error={parsed[p] === undefined ? t("beat.invalid") : null}>
            <div className="flex items-center gap-2">
              <TextInput value={text[p]} inputMode="decimal" placeholder="–" invalid={parsed[p] === undefined} onChange={(e) => setText({ ...text, [p]: e.target.value })} className="w-28" />
              <span className="text-[13px] text-muted">{t("beat.hours")}</span>
            </div>
          </Field>
        ))}
        <button type="submit" hidden />
        <div className="rounded-lg border border-line bg-bg-2/60 p-3">
          <Button size="sm" icon={<ExternalLink className="size-3.5" />} onClick={() => api.lookupBeatTimes(game.id).catch(toast.error)}>
            {t("beat.lookup")}
          </Button>
          <p className="mt-2 text-[11.5px] leading-relaxed text-muted">{t("beat.lookupHint")}</p>
        </div>
      </form>
    </Modal>
  );
}
