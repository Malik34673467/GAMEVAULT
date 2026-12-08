// All state-changing operations. Each one blocks demo mode, calls the
// backend, then refreshes the affected views.

import { api } from "./api";
import { guardDemo } from "./data";
import { useLibrary } from "../stores/library";
import { useNotifications } from "../stores/notifications";
import type { ArtworkKind, GameInput, PersonalUpdate } from "../types/api";

function changed() {
  useLibrary.getState().bump();
  void useNotifications.getState().reload();
}

export const actions = {
  async addGame(input: GameInput, allowPossibleDuplicate: boolean) {
    guardDemo();
    const g = await api.addManualGame(input, allowPossibleDuplicate);
    changed();
    return g;
  },
  async updateGame(id: number, input: GameInput) {
    guardDemo();
    const g = await api.updateGame(id, input);
    changed();
    return g;
  },
  async updatePersonal(id: number, update: PersonalUpdate) {
    guardDemo();
    const g = await api.updatePersonal(id, update);
    changed();
    return g;
  },
  async setFavorite(id: number, favorite: boolean) {
    guardDemo();
    await api.setFavorite(id, favorite);
    changed();
  },
  async removeGame(id: number) {
    guardDemo();
    await api.removeGame(id);
    changed();
  },
  async launch(id: number) {
    guardDemo();
    return api.launchGame(id);
  },
  async openFolder(id: number) {
    guardDemo();
    await api.openGameFolder(id);
  },
  async setArtwork(gameId: number, kind: ArtworkKind, path: string) {
    guardDemo();
    await api.setCustomArtwork(gameId, kind, path);
    changed();
  },
  async resetArtwork(gameId: number, kind: ArtworkKind) {
    guardDemo();
    await api.resetArtwork(gameId, kind);
    changed();
  },
  async createCollection(name: string) {
    guardDemo();
    const id = await api.createCollection(name);
    changed();
    return id;
  },
  async renameCollection(id: number, name: string) {
    guardDemo();
    await api.renameCollection(id, name);
    changed();
  },
  async deleteCollection(id: number) {
    guardDemo();
    await api.deleteCollection(id);
    changed();
  },
  async moveCollection(id: number, delta: -1 | 1) {
    guardDemo();
    const ids = useLibrary.getState().collections.map((c) => c.id);
    const i = ids.indexOf(id);
    const j = i + delta;
    if (i < 0 || j < 0 || j >= ids.length) return;
    [ids[i], ids[j]] = [ids[j]!, ids[i]!];
    await api.reorderCollections(ids);
    changed();
  },
  async addToCollection(collectionId: number, gameIds: number[]) {
    guardDemo();
    await api.addToCollection(collectionId, gameIds);
    changed();
  },
  async removeFromCollection(collectionId: number, gameId: number) {
    guardDemo();
    await api.removeFromCollection(collectionId, gameId);
    changed();
  },
  async setCollectionCover(collectionId: number, gameId: number | null) {
    guardDemo();
    await api.setCollectionCover(collectionId, gameId);
    changed();
  },
};
