import { useEffect, useState } from "react";
import { useLanguage, useT } from "../../i18n";
import { api } from "../../lib/api";
import { data, guardDemo } from "../../lib/data";
import { useLibrary } from "../../stores/library";
import { toast } from "../../stores/toast";
import type { ChallengeKind, GameSummary } from "../../types/api";
import { Button } from "../ui/Button";
import { Field, Segmented, Select, TextArea, TextInput } from "../ui/Form";
import { Modal } from "../ui/Modal";
import { errorMessage } from "../../lib/errors";

/** Create or edit a personal challenge. */
export function ChallengeDialog({ gameId, challengeId, onClose }: { gameId: number | null; challengeId: number | null; onClose: () => void }) {
  const t = useT();
  const lang = useLanguage();
  const [games, setGames] = useState<GameSummary[]>([]);
  const [kind, setKind] = useState<ChallengeKind>(gameId ? "playtime" : "custom");
  const [game, setGame] = useState<number | null>(gameId);
  const [title, setTitle] = useState("");
  const [hours, setHours] = useState("10");
  const [notes, setNotes] = useState("");
  const [busy, setBusy] = useState(false);
  const [error, setError] = useState<string | null>(null);

  useEffect(() => {
    data.queryGames({ sort: "title", sortDir: "asc" }).then(setGames).catch(() => setGames([]));
  }, []);

  useEffect(() => {
    if (challengeId == null) return;
    api
      .challenges(null)
      .then((list) => {
        const c = list.find((x) => x.id === challengeId);
        if (!c) return;
        setKind(c.kind);
        setGame(c.gameId);
        setTitle(c.title);
        setHours(c.targetMinutes ? String(Math.round((c.targetMinutes / 60) * 10) / 10) : "10");
        setNotes(c.notes ?? "");
      })
      .catch(toast.error);
  }, [challengeId]);

  // Sensible default titles that the user can change.
  const gameTitle = games.find((g) => g.id === game)?.title ?? "";
  const placeholder =
    kind === "playtime"
      ? t("challenges.defaultPlaytime", { hours: hours || "?", game: gameTitle || "…" })
      : kind === "complete"
        ? t("challenges.defaultComplete", { game: gameTitle || "…" })
        : t("challenges.customPlaceholder");

  const save = async () => {
    setError(null);
    const h = Number.parseFloat(hours.replace(",", "."));
    if (kind !== "custom" && game == null) return setError(t("challenges.gameRequired"));
    if (kind === "playtime" && (!Number.isFinite(h) || h <= 0 || h > 100000)) return setError(t("errors.reasons.out_of_range"));
    const finalTitle = title.trim() || (kind === "custom" ? "" : placeholder);
    if (!finalTitle) return setError(t("errors.reasons.empty"));
    setBusy(true);
    try {
      guardDemo();
      const input = {
        gameId: game,
        title: finalTitle,
        kind,
        targetMinutes: kind === "playtime" ? Math.round(h * 60) : null,
        notes: notes.trim() || null,
      };
      if (challengeId != null) await api.updateChallenge(challengeId, input);
      else await api.createChallenge(input);
      useLibrary.getState().bump();
      toast.success(t("challenges.saved"));
      onClose();
    } catch (e) {
      setError(errorMessage(e, lang));
    } finally {
      setBusy(false);
    }
  };

  return (
    <Modal
      open
      onClose={onClose}
      title={challengeId != null ? t("challenges.editTitle") : t("challenges.newTitle")}
      footer={
        <>
          <Button variant="ghost" onClick={onClose}>
            {t("common.cancel")}
          </Button>
          <Button variant="primary" loading={busy} onClick={() => void save()}>
            {t("common.save")}
          </Button>
        </>
      }
    >
      <div className="space-y-4">
        <Segmented
          label={t("challenges.kind")}
          value={kind}
          onChange={setKind}
          options={(["playtime", "complete", "custom"] as const).map((k) => ({ value: k, label: t(`challenges.kinds.${k}`) }))}
        />
        <p className="text-xs text-muted">{t(`challenges.kindHints.${kind}`)}</p>
        <Field label={t("challenges.game")} optional={kind === "custom" ? t("common.optional") : undefined}>
          <Select value={game ?? ""} onChange={(e) => setGame(e.target.value ? Number(e.target.value) : null)} className="w-full">
            <option value="">{t("challenges.noGame")}</option>
            {games.map((g) => (
              <option key={g.id} value={g.id}>
                {g.title}
              </option>
            ))}
          </Select>
        </Field>
        {kind === "playtime" && (
          <Field label={t("challenges.targetHours")}>
            <TextInput inputMode="decimal" value={hours} onChange={(e) => setHours(e.target.value)} className="w-40" />
          </Field>
        )}
        <Field label={t("challenges.titleLabel")}>
          <TextInput value={title} onChange={(e) => setTitle(e.target.value)} placeholder={placeholder} maxLength={100} />
        </Field>
        <Field label={t("challenges.notes")} optional={t("common.optional")}>
          <TextArea value={notes} onChange={(e) => setNotes(e.target.value)} maxLength={1000} className="min-h-20" />
        </Field>
        {error && <p className="text-sm text-danger">{error}</p>}
      </div>
    </Modal>
  );
}
