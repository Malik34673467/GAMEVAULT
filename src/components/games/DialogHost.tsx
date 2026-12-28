import { useCallback, useEffect, useState } from "react";
import { Check, Layers, Plus, Sparkles } from "lucide-react";
import { useLanguage, useT } from "../../i18n";
import { actions } from "../../lib/actions";
import { data } from "../../lib/data";
import { errorMessage } from "../../lib/errors";
import { cn } from "../../lib/format";
import { useDialogs } from "../../stores/dialogs";
import { useLibrary } from "../../stores/library";
import { useNav } from "../../stores/nav";
import { useSettings } from "../../stores/settings";
import { toast } from "../../stores/toast";
import type { GameSummary } from "../../types/api";
import { Button } from "../ui/Button";
import { EmptyState } from "../ui/Feedback";
import { ConfirmDialog, Modal, PromptDialog } from "../ui/Modal";
import { GameCover } from "./GameCover";
import { GameFormDialog } from "./GameFormDialog";
import { ImportDialog } from "./ImportGames";
import { PickGame } from "./PickGame";
import { SeriesDialog } from "./SeriesView";
import { ChallengeDialog } from "../insights/ChallengeDialog";

/** Renders whichever global dialog is open. */
export function DialogHost() {
  const { dialog, close } = useDialogs();
  const onClose = useCallback(() => close(), [close]);
  if (!dialog) return null;
  switch (dialog.kind) {
    case "addGame":
      return <GameFormDialog gameId={null} onClose={onClose} />;
    case "editGame":
      return <GameFormDialog gameId={dialog.gameId} onClose={onClose} />;
    case "removeGame":
      return <RemoveGameDialog gameId={dialog.gameId} title={dialog.title} onClose={onClose} />;
    case "pickCollection":
      return <CollectionPicker gameIds={dialog.gameIds} onClose={onClose} />;
    case "createCollection":
      return <CollectionNameDialog addGameIds={dialog.addGameIds} onClose={onClose} />;
    case "renameCollection":
      return <CollectionNameDialog id={dialog.id} initial={dialog.name} onClose={onClose} />;
    case "deleteCollection":
      return <DeleteCollectionDialog id={dialog.id} name={dialog.name} onClose={onClose} />;
    case "featuredGame":
      return <FeaturedGameDialog onClose={onClose} />;
    case "import":
      return <ImportDialog onClose={onClose} />;
    case "pickGame":
      return <PickGame onClose={onClose} />;
    case "series":
      return <SeriesDialog gameId={dialog.gameId} onClose={onClose} />;
    case "challenge":
      return <ChallengeDialog gameId={dialog.gameId ?? null} challengeId={dialog.challengeId ?? null} onClose={onClose} />;
  }
}

function RemoveGameDialog({ gameId, title, onClose }: { gameId: number; title: string; onClose: () => void }) {
  const t = useT();
  const [busy, setBusy] = useState(false);
  return (
    <ConfirmDialog
      open
      danger
      busy={busy}
      title={t("game.removeTitle")}
      text={t("game.removeText", { title })}
      confirmLabel={t("game.removeFromLibrary")}
      onClose={onClose}
      onConfirm={async () => {
        setBusy(true);
        try {
          await actions.removeGame(gameId);
          toast.success(t("game.removed", { title }));
          const nav = useNav.getState();
          if (nav.current.page === "game" && nav.current.gameId === gameId) nav.navigate("library");
          onClose();
        } catch (e) {
          toast.error(e);
          setBusy(false);
        }
      }}
    />
  );
}

function CollectionPicker({ gameIds, onClose }: { gameIds: number[]; onClose: () => void }) {
  const t = useT();
  const collections = useLibrary((s) => s.collections);
  const open = useDialogs((s) => s.open);
  const [busy, setBusy] = useState<number | null>(null);
  return (
    <Modal
      open
      onClose={onClose}
      title={t("game.addToCollection")}
      width="sm"
      footer={
        <Button icon={<Plus className="size-4" />} onClick={() => open({ kind: "createCollection", addGameIds: gameIds })}>
          {t("library.newCollection")}
        </Button>
      }
    >
      {collections.length === 0 ? (
        <EmptyState compact icon={<Layers />} title={t("library.noCollections")} />
      ) : (
        <ul className="-mx-2 space-y-0.5">
          {collections.map((c) => (
            <li key={c.id}>
              <button
                type="button"
                disabled={busy != null}
                onClick={async () => {
                  setBusy(c.id);
                  try {
                    await actions.addToCollection(c.id, gameIds);
                    toast.success(`${c.name} ✓`);
                    onClose();
                  } catch (e) {
                    toast.error(e);
                    setBusy(null);
                  }
                }}
                className="flex w-full items-center justify-between rounded-lg px-3 py-2.5 text-left text-sm hover:bg-elevated"
              >
                <span className="font-medium">{c.name}</span>
                <span className="text-xs text-muted">
                  {c.gameCount === 1 ? t("library.gameCountOne") : t("library.gameCount", { n: c.gameCount })}
                </span>
              </button>
            </li>
          ))}
        </ul>
      )}
    </Modal>
  );
}

function CollectionNameDialog(props: { id?: number; initial?: string; addGameIds?: number[]; onClose: () => void }) {
  const t = useT();
  const lang = useLanguage();
  const [error, setError] = useState<string | null>(null);
  const [busy, setBusy] = useState(false);
  const renaming = props.id != null;
  return (
    <PromptDialog
      open
      title={renaming ? t("library.renameCollection") : t("library.newCollection")}
      label={t("library.collectionName")}
      initial={props.initial}
      confirmLabel={renaming ? t("common.save") : t("common.create")}
      error={error}
      busy={busy}
      onClose={props.onClose}
      onConfirm={async (name) => {
        setBusy(true);
        try {
          if (props.id != null) {
            await actions.renameCollection(props.id, name);
          } else {
            const id = await actions.createCollection(name);
            if (props.addGameIds?.length) await actions.addToCollection(id, props.addGameIds);
          }
          props.onClose();
        } catch (e) {
          setError(errorMessage(e, lang));
          setBusy(false);
        }
      }}
    />
  );
}

function DeleteCollectionDialog({ id, name, onClose }: { id: number; name: string; onClose: () => void }) {
  const t = useT();
  const [busy, setBusy] = useState(false);
  return (
    <ConfirmDialog
      open
      danger
      busy={busy}
      title={t("library.deleteCollection")}
      text={t("library.deleteCollectionText", { name })}
      confirmLabel={t("common.delete")}
      onClose={onClose}
      onConfirm={async () => {
        setBusy(true);
        try {
          await actions.deleteCollection(id);
          onClose();
        } catch (e) {
          toast.error(e);
          setBusy(false);
        }
      }}
    />
  );
}

function FeaturedGameDialog({ onClose }: { onClose: () => void }) {
  const t = useT();
  const featured = useSettings((s) => s.values.featuredGameId);
  const setSetting = useSettings((s) => s.set);
  const [games, setGames] = useState<GameSummary[]>([]);

  useEffect(() => {
    data.queryGames({ sort: "title" }).then(setGames).catch(toast.error);
  }, []);

  const choose = (id: number | null) => {
    setSetting("featuredGameId", id).catch(toast.error);
    onClose();
  };

  return (
    <Modal open onClose={onClose} title={t("home.changeFeatured")} width="lg">
      <button
        type="button"
        onClick={() => choose(null)}
        className={cn(
          "mb-4 flex w-full items-center gap-3 rounded-xl border px-4 py-3 text-left text-sm",
          featured == null ? "border-accent bg-accent/10" : "border-line hover:bg-elevated",
        )}
      >
        <Sparkles className="size-4 text-accent" />
        {t("home.featuredAuto")}
        {featured == null && <Check className="ml-auto size-4 text-accent" />}
      </button>
      <div className="grid grid-cols-5 gap-3">
        {games.map((g) => (
          <button
            key={g.id}
            type="button"
            onClick={() => choose(g.id)}
            className={cn("rounded-xl p-1 text-left", featured === g.id ? "ring-2 ring-accent" : "hover:bg-elevated")}
          >
            <GameCover title={g.title} path={g.coverPath} banner={g.bannerPath} className="text-[10px]" />
            <p className="mt-1.5 truncate px-0.5 text-xs">{g.title}</p>
          </button>
        ))}
      </div>
    </Modal>
  );
}
