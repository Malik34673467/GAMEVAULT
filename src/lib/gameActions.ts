// User-facing game actions with feedback (toasts), shared by cards, the list,
// the details page and the dashboard.

import { createElement } from "react";
import { Download, Edit3, FolderOpen, Heart, HeartOff, Info, Layers, Play, Trash2, X } from "lucide-react";
import { translate, currentLanguage } from "../i18n";
import { actions } from "./actions";
import { hasBackend } from "./api";
import { useSettings } from "../stores/settings";
import { openDialog } from "../stores/dialogs";
import { useNav } from "../stores/nav";
import { toast } from "../stores/toast";
import { useTracking } from "../stores/tracking";
import type { GameSummary } from "../types/api";
import type { MenuItem } from "../components/ui/Menu";

const t = (k: string, p?: Record<string, string | number>) => translate(currentLanguage(), k, p);
const icon = (c: typeof Play) => createElement(c);

const launching = new Set<number>();

/** "Minimize GAMEVAULT when a game starts" (setting). */
async function minimizeIfWanted() {
  if (!hasBackend || !useSettings.getState().values.minimizeOnLaunch) return;
  try {
    const { getCurrentWindow } = await import("@tauri-apps/api/window");
    await getCurrentWindow().minimize();
  } catch {
    /* not essential */
  }
}

export async function launchGame(game: Pick<GameSummary, "id" | "title">) {
  if (launching.has(game.id)) return;
  launching.add(game.id);
  toast.info(t("game.starting"));
  try {
    const res = await actions.launch(game.id);
    if (res.viaLauncher) {
      toast.success(t("game.startedViaLauncher", { title: game.title }));
      useTracking.getState().expectStart(game.id, game.title);
    } else if (res.exitedEarly && res.handedOff) {
      toast.info(t("game.handedOff", { title: game.title }));
      useTracking.getState().expectStart(game.id, game.title);
    } else if (res.exitedEarly) {
      toast.warning(t("game.exitedEarly", { title: game.title, code: res.exitCode ?? "?" }));
    } else {
      toast.success(t("game.started", { title: game.title }));
    }
    if (!res.exitedEarly || res.handedOff || res.viaLauncher) void minimizeIfWanted();
  } catch (e) {
    toast.error(e);
  } finally {
    launching.delete(game.id);
  }
}

/** Uninstalled Steam games: Steam opens its install dialog for the game. */
export function canInstall(game: Pick<GameSummary, "isInstalled" | "platformId">): boolean {
  return !game.isInstalled && game.platformId === "steam";
}

export async function installGame(game: Pick<GameSummary, "id" | "title">) {
  if (launching.has(game.id)) return;
  launching.add(game.id);
  try {
    await actions.launch(game.id);
    toast.info(t("game.installViaSteam", { title: game.title }));
  } catch (e) {
    toast.error(e);
  } finally {
    launching.delete(game.id);
  }
}

export async function toggleFavorite(game: Pick<GameSummary, "id" | "isFavorite">) {
  try {
    await actions.setFavorite(game.id, !game.isFavorite);
  } catch (e) {
    toast.error(e);
  }
}

export async function openGameFolder(id: number) {
  try {
    await actions.openFolder(id);
  } catch (e) {
    toast.error(e);
  }
}

/** Context menu entries for a game. */
export function gameMenuItems(game: GameSummary, opts: { collectionId?: number | null } = {}): MenuItem[] {
  const items: MenuItem[] = [
    canInstall(game)
      ? { label: t("game.install"), icon: icon(Download), onSelect: () => void installGame(game) }
      : { label: t("game.play"), icon: icon(Play), onSelect: () => void launchGame(game), disabled: !game.isInstalled },
    { label: t("game.details"), icon: icon(Info), onSelect: () => useNav.getState().navigate("game", game.id) },
    { type: "separator" },
    {
      label: game.isFavorite ? t("game.unfavorite") : t("game.favorite"),
      icon: icon(game.isFavorite ? HeartOff : Heart),
      onSelect: () => void toggleFavorite(game),
    },
    { label: t("game.addToCollection"), icon: icon(Layers), onSelect: () => openDialog({ kind: "pickCollection", gameIds: [game.id] }) },
  ];
  if (opts.collectionId != null) {
    const cid = opts.collectionId;
    items.push({
      label: t("game.removeFromCollection"),
      icon: icon(X),
      onSelect: () => void actions.removeFromCollection(cid, game.id).catch(toast.error),
    });
  }
  items.push(
    { label: t("game.openFolder"), icon: icon(FolderOpen), onSelect: () => void openGameFolder(game.id), disabled: !game.isInstalled },
    { type: "separator" },
    { label: t("game.edit"), icon: icon(Edit3), onSelect: () => openDialog({ kind: "editGame", gameId: game.id }) },
    {
      label: t("game.removeFromLibrary"),
      icon: icon(Trash2),
      danger: true,
      onSelect: () => openDialog({ kind: "removeGame", gameId: game.id, title: game.title }),
    },
  );
  return items;
}
