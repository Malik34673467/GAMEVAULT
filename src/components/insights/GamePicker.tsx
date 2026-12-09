import { useEffect, useState } from "react";
import { useT } from "../../i18n";
import { api } from "../../lib/api";
import { data } from "../../lib/data";
import { useLibrary } from "../../stores/library";
import type { GameSummary, GameWithFolders } from "../../types/api";
import { Select } from "../ui/Form";

/** Game selector: games that already have folders first, then the whole library. */
export function GamePicker({ value, onChange, kind }: { value: number | null; onChange: (id: number | null) => void; kind: "saves" | "mods" }) {
  const t = useT();
  const version = useLibrary((s) => s.version);
  const [games, setGames] = useState<GameSummary[]>([]);
  const [withFolders, setWithFolders] = useState<GameWithFolders[]>([]);

  useEffect(() => {
    data.queryGames({ sort: "title", sortDir: "asc", limit: 5000 }).then(setGames).catch(() => setGames([]));
    api.foldersOverview().then(setWithFolders).catch(() => setWithFolders([]));
  }, [version]);

  const configured = withFolders.filter((g) => (kind === "saves" ? g.saves : g.mods) > 0);
  const configuredIds = new Set(configured.map((g) => g.gameId));

  useEffect(() => {
    const first = configured[0];
    if (value == null && first) onChange(first.gameId);
  }, [configured.length]); // eslint-disable-line react-hooks/exhaustive-deps

  return (
    <Select value={value ?? ""} onChange={(e) => onChange(e.target.value ? Number(e.target.value) : null)} className="w-80 max-w-full">
      <option value="">{t("folders.chooseGame")}</option>
      {configured.length > 0 && (
        <optgroup label={kind === "saves" ? t("folders.withSaves") : t("folders.withMods")}>
          {configured.map((g) => (
            <option key={g.gameId} value={g.gameId}>
              {g.title}
            </option>
          ))}
        </optgroup>
      )}
      <optgroup label={t("folders.allGames")}>
        {games
          .filter((g) => !configuredIds.has(g.id))
          .map((g) => (
            <option key={g.id} value={g.id}>
              {g.title}
            </option>
          ))}
      </optgroup>
    </Select>
  );
}
