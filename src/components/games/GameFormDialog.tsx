import { useEffect, useState } from "react";
import { AlertTriangle, FileCog, FolderOpen, ImagePlus, Link2, Rocket } from "lucide-react";
import { useLanguage, useT } from "../../i18n";
import { actions } from "../../lib/actions";
import { api, ApiError, pickFile, pickFolder } from "../../lib/api";
import { data } from "../../lib/data";
import { errorMessage } from "../../lib/errors";
import { toast } from "../../stores/toast";
import { useNav } from "../../stores/nav";
import type { GameInput } from "../../types/api";
import { Button } from "../ui/Button";
import { Field, TextArea, TextInput } from "../ui/Form";
import { Modal } from "../ui/Modal";

interface FormState {
  executablePath: string;
  launchUri: string;
  arguments: string;
  workingDir: string;
  title: string;
  developer: string;
  publisher: string;
  releaseDate: string;
  genres: string;
  description: string;
  coverPath: string;
}

const EMPTY: FormState = {
  executablePath: "",
  launchUri: "",
  arguments: "",
  workingDir: "",
  title: "",
  developer: "",
  publisher: "",
  releaseDate: "",
  genres: "",
  description: "",
  coverPath: "",
};

/** Backend field names -> form fields. */
const FIELD_MAP: Record<string, keyof FormState> = {
  executablePath: "executablePath",
  launchUri: "launchUri",
  arguments: "arguments",
  workingDir: "workingDir",
  title: "title",
  developer: "developer",
  publisher: "publisher",
  releaseDate: "releaseDate",
  genres: "genres",
  description: "description",
  path: "coverPath",
};

export function GameFormDialog({ gameId, onClose }: { gameId: number | null; onClose: () => void }) {
  const t = useT();
  const lang = useLanguage();
  const editing = gameId != null;
  const [form, setForm] = useState<FormState>(EMPTY);
  const [errors, setErrors] = useState<Partial<Record<keyof FormState, string>>>({});
  const [possibleDuplicate, setPossibleDuplicate] = useState<string | null>(null);
  const [exeWarning, setExeWarning] = useState<string | null>(null);
  /** Launcher link suggested for the chosen .exe (e.g. Steam). */
  const [suggestion, setSuggestion] = useState<{ uri: string; name: string } | null>(null);
  const [busy, setBusy] = useState(false);
  const [loading, setLoading] = useState(editing);

  useEffect(() => {
    if (gameId == null) return;
    data
      .getGame(gameId)
      .then((g) => {
        setForm({
          executablePath: g.launch?.executablePath ?? "",
          launchUri: g.launchUri ?? "",
          arguments: g.launch?.arguments ?? "",
          workingDir: g.launch?.workingDir ?? "",
          title: g.title,
          developer: g.developer ?? "",
          publisher: g.publisher ?? "",
          releaseDate: g.releaseDate ?? "",
          genres: g.genres.join(", "),
          description: g.description ?? "",
          coverPath: "",
        });
        // Existing game without launcher link: check whether it is a Steam game.
        if (g.launch && !g.launchUri) {
          api
            .checkExecutable(g.launch.executablePath)
            .then((c) => c.suggestedUri && setSuggestion({ uri: c.suggestedUri, name: c.launcherTitle ?? g.title }))
            .catch(() => undefined);
        }
      })
      .catch((e) => {
        toast.error(e);
        onClose();
      })
      .finally(() => setLoading(false));
  }, [gameId, onClose]);

  const update = (patch: Partial<FormState>) => {
    setForm((f) => ({ ...f, ...patch }));
    setErrors((e) => {
      const next = { ...e };
      for (const k of Object.keys(patch)) delete next[k as keyof FormState];
      return next;
    });
    if ("title" in patch) setPossibleDuplicate(null);
  };

  const browseExecutable = async () => {
    const path = await pickFile(t("form.executableFilter"), ["exe"]);
    if (!path) return;
    try {
      const check = await api.checkExecutable(path);
      setExeWarning(null);
      if (check.existingGameId != null && check.existingGameId !== gameId) {
        const other = await api.getGame(check.existingGameId).catch(() => null);
        setExeWarning(t("form.alreadyInLibrary", { title: other?.title ?? "?" }));
      }
      const steamTitle = check.launcherTitle;
      setForm((f) => ({
        ...f,
        executablePath: check.path,
        title: f.title.trim() ? f.title : (steamTitle ?? check.suggestedTitle),
        // New Steam game: use Steam to start it right away.
        launchUri: !editing && check.suggestedUri && !f.launchUri.trim() ? check.suggestedUri : f.launchUri,
      }));
      setSuggestion(check.suggestedUri ? { uri: check.suggestedUri, name: steamTitle ?? check.suggestedTitle } : null);
      setErrors((e) => ({ ...e, executablePath: undefined }));
    } catch (e) {
      update({ executablePath: path });
      setErrors((er) => ({ ...er, executablePath: errorMessage(e, lang) }));
    }
  };

  const browseWorkingDir = async () => {
    const dir = await pickFolder();
    if (dir) update({ workingDir: dir });
  };

  const browseCover = async () => {
    const p = await pickFile(t("game.imageFilter"), ["png", "jpg", "jpeg", "webp", "gif"]);
    if (p) update({ coverPath: p });
  };

  const submit = async (allowPossibleDuplicate = false) => {
    const input: GameInput = {
      title: form.title,
      developer: form.developer || null,
      publisher: form.publisher || null,
      releaseDate: form.releaseDate || null,
      description: form.description || null,
      genres: form.genres.split(",").map((s) => s.trim()).filter(Boolean),
      launchUri: form.launchUri.trim() || null,
      launch: form.executablePath.trim()
        ? { executablePath: form.executablePath.trim(), arguments: form.arguments || null, workingDir: form.workingDir || null }
        : null,
    };
    setBusy(true);
    try {
      if (gameId != null) {
        await actions.updateGame(gameId, input);
        toast.success(t("form.saved"));
      } else {
        const g = await actions.addGame(input, allowPossibleDuplicate);
        if (form.coverPath) {
          // The game exists now; a failing image must not undo that.
          await actions.setArtwork(g.id, "cover", form.coverPath).catch(toast.error);
        }
        toast.success(t("form.added", { title: g.title }));
        useNav.getState().navigate("game", g.id);
      }
      onClose();
    } catch (e) {
      if (e instanceof ApiError) {
        const p = e.payload;
        if (p.code === "possible_duplicate") {
          setPossibleDuplicate(p.existingTitle ?? "");
          return;
        }
        if (p.code === "duplicate") {
          setErrors({ executablePath: t("form.alreadyInLibrary", { title: p.existingTitle ?? "?" }) });
          return;
        }
        const field = p.field ? FIELD_MAP[p.field] : undefined;
        if (p.code === "validation" && field) {
          setErrors({ [field]: errorMessage(e, lang) });
          return;
        }
      }
      toast.error(e);
    } finally {
      setBusy(false);
    }
  };

  return (
    <Modal
      open
      onClose={onClose}
      title={editing ? t("form.editTitle") : t("form.addTitle")}
      width="lg"
      footer={
        <>
          <Button variant="ghost" onClick={onClose}>
            {t("common.cancel")}
          </Button>
          {possibleDuplicate != null ? (
            <Button variant="primary" loading={busy} onClick={() => void submit(true)}>
              {t("form.addAnyway")}
            </Button>
          ) : (
            <Button variant="primary" loading={busy} disabled={loading} onClick={() => void submit(false)}>
              {editing ? t("common.save") : t("library.addGame")}
            </Button>
          )}
        </>
      }
    >
      <form
        className="grid grid-cols-2 gap-x-5 gap-y-4"
        onSubmit={(e) => {
          e.preventDefault();
          void submit(possibleDuplicate != null);
        }}
      >
        <Field
          className="col-span-2"
          label={t("form.executable")}
          optional={t("common.optional")}
          hint={exeWarning ?? t("form.executableHint")}
          error={errors.executablePath}
        >
          <div className="flex gap-2">
            <TextInput
              value={form.executablePath}
              onChange={(e) => update({ executablePath: e.target.value })}
              placeholder={"C:\\Games\\…\\game.exe"}
              invalid={!!errors.executablePath}
              spellCheck={false}
            />
            <Button icon={<FileCog className="size-4" />} onClick={() => void browseExecutable()}>
              {t("common.browse")}
            </Button>
          </div>
        </Field>

        {suggestion && (
          <div className="col-span-2 flex items-center gap-3 rounded-lg border border-accent/30 bg-accent/10 px-3.5 py-3 text-[13px]">
            <Rocket className="size-4 shrink-0 text-accent" />
            <span className="flex-1 text-fg-2">{t("form.steamDetected", { name: suggestion.name })}</span>
            {form.launchUri.trim() !== suggestion.uri && (
              <Button size="sm" variant="primary" onClick={() => update({ launchUri: suggestion.uri })}>
                {t("form.useSteam")}
              </Button>
            )}
          </div>
        )}

        <Field
          className="col-span-2"
          label={t("form.launchUri")}
          optional={t("common.optional")}
          hint={t("form.launchUriHint")}
          error={errors.launchUri}
        >
          <div className="relative">
            <Link2 className="pointer-events-none absolute top-1/2 left-3 size-4 -translate-y-1/2 text-muted" />
            <TextInput
              value={form.launchUri}
              onChange={(e) => update({ launchUri: e.target.value })}
              placeholder="steam://rungameid/359550"
              spellCheck={false}
              maxLength={300}
              invalid={!!errors.launchUri}
              className="pl-9"
            />
          </div>
        </Field>

        <Field className="col-span-2" label={t("form.title")} error={errors.title}>
          <TextInput value={form.title} onChange={(e) => update({ title: e.target.value })} maxLength={200} invalid={!!errors.title} />
        </Field>

        {possibleDuplicate != null && (
          <div className="col-span-2 flex items-start gap-2.5 rounded-lg border border-warning/30 bg-warning/10 px-3.5 py-3 text-[13px] text-warning">
            <AlertTriangle className="mt-0.5 size-4 shrink-0" />
            {t("form.possibleDuplicate", { title: possibleDuplicate })}
          </div>
        )}

        <Field label={t("form.arguments")} optional={t("common.optional")} error={errors.arguments}>
          <TextInput
            value={form.arguments}
            onChange={(e) => update({ arguments: e.target.value })}
            placeholder={t("form.argumentsPlaceholder")}
            spellCheck={false}
            disabled={!form.executablePath.trim()}
          />
        </Field>
        <Field label={t("form.workingDir")} optional={t("common.optional")} hint={t("form.workingDirHint")} error={errors.workingDir}>
          <div className="flex gap-2">
            <TextInput
              value={form.workingDir}
              onChange={(e) => update({ workingDir: e.target.value })}
              spellCheck={false}
              disabled={!form.executablePath.trim()}
            />
            <Button
              aria-label={t("common.browse")}
              title={t("common.browse")}
              icon={<FolderOpen className="size-4" />}
              onClick={() => void browseWorkingDir()}
              disabled={!form.executablePath.trim()}
            />
          </div>
        </Field>

        <Field label={t("form.developer")} optional={t("common.optional")} error={errors.developer}>
          <TextInput value={form.developer} onChange={(e) => update({ developer: e.target.value })} maxLength={200} />
        </Field>
        <Field label={t("form.publisher")} optional={t("common.optional")} error={errors.publisher}>
          <TextInput value={form.publisher} onChange={(e) => update({ publisher: e.target.value })} maxLength={200} />
        </Field>
        <Field label={t("form.releaseDate")} optional={t("common.optional")} error={errors.releaseDate}>
          <TextInput
            value={form.releaseDate}
            onChange={(e) => update({ releaseDate: e.target.value })}
            placeholder={t("form.releaseDatePlaceholder")}
            maxLength={10}
            invalid={!!errors.releaseDate}
          />
        </Field>
        <Field label={t("form.genres")} optional={t("common.optional")} error={errors.genres}>
          <TextInput value={form.genres} onChange={(e) => update({ genres: e.target.value })} placeholder={t("form.genresPlaceholder")} />
        </Field>
        <Field className="col-span-2" label={t("form.description")} optional={t("common.optional")} error={errors.description}>
          <TextArea value={form.description} onChange={(e) => update({ description: e.target.value })} maxLength={10000} rows={3} />
        </Field>

        {!editing && (
          <Field className="col-span-2" label={t("form.cover")} optional={t("common.optional")} hint={t("form.coverHint")} error={errors.coverPath}>
            <div className="flex gap-2">
              <TextInput value={form.coverPath} readOnly placeholder="—" />
              <Button icon={<ImagePlus className="size-4" />} onClick={() => void browseCover()}>
                {t("form.chooseCover")}
              </Button>
            </div>
          </Field>
        )}
        <button type="submit" className="hidden" />
      </form>
    </Modal>
  );
}
