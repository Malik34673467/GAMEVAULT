import { useEffect, useState } from "react";
import { ChevronDown, ChevronRight, Inbox, Trash2 } from "lucide-react";
import { useLanguage, useT } from "../../i18n";
import { api } from "../../lib/api";
import { data } from "../../lib/data";
import { formatBytes } from "../../lib/format";
import { toast } from "../../stores/toast";
import type { GameSummary, MinecraftProfile, ModInboxItem } from "../../types/api";
import { Badge } from "../ui/Feedback";
import { Button } from "../ui/Button";
import { Select } from "../ui/Form";
import { ConfirmDialog, Modal } from "../ui/Modal";

/** "Nicht zugeordnet": mods GAMEVAULT could not assign to a game yet. */
export function ModInbox({ version, onAssigned }: { version: number; onAssigned: (gameId: number | null) => void }) {
  const t = useT();
  const lang = useLanguage();
  const [items, setItems] = useState<ModInboxItem[]>([]);
  const [open, setOpen] = useState(true);
  const [assign, setAssign] = useState<ModInboxItem | null>(null);
  const [remove, setRemove] = useState<ModInboxItem | null>(null);

  const load = () => {
    api.modsInboxList().then(setItems).catch(() => setItems([]));
  };
  useEffect(load, [version]);

  if (items.length === 0) return null;
  return (
    <section className="mb-6 rounded-xl border border-line bg-card">
      <button type="button" className="flex w-full items-center gap-2 px-4 py-3 text-left" onClick={() => setOpen(!open)}>
        <Inbox className="size-4 text-accent" />
        <span className="flex-1 text-[14px] font-semibold">{t("modInbox.title", { n: items.length })}</span>
        {open ? <ChevronDown className="size-4 text-muted" /> : <ChevronRight className="size-4 text-muted" />}
      </button>
      {open && (
        <div className="border-t border-line px-4 py-3">
          <p className="mb-2 text-xs text-muted">{t("modInbox.text")}</p>
          <ul className="divide-y divide-line/60">
            {items.map((it) => {
              const a = it.analysis;
              const top = a?.candidates[0];
              return (
                <li key={it.id} className="flex items-center gap-3 py-2">
                  <div className="min-w-0 flex-1">
                    <p className="flex flex-wrap items-center gap-2 truncate text-[13px] font-medium">
                      {a?.name ?? it.name}
                      {a?.meta.version && <Badge>v{a.meta.version}</Badge>}
                      {a?.meta.loader && <Badge tone="accent">{a.meta.loader}</Badge>}
                    </p>
                    <p className="truncate text-[11px] text-muted">
                      {it.name} · {formatBytes(it.sizeBytes, lang)}
                      {top
                        ? ` · ${t("modInbox.maybe", { game: top.title, n: top.confidence })}`
                        : a?.detectedGame
                          ? ` · ${t("modInbox.notInLibrary", { game: a.detectedGame })}`
                          : a?.decision === "minecraft"
                            ? ` · ${t("modImport.decision.minecraft")}`
                            : ""}
                    </p>
                  </div>
                  <Button size="sm" variant="primary" onClick={() => setAssign(it)}>
                    {t("modInbox.assign")}
                  </Button>
                  <button type="button" title={t("modInbox.delete")} className="rounded p-1.5 text-muted hover:bg-elevated hover:text-danger" onClick={() => setRemove(it)}>
                    <Trash2 className="size-4" />
                  </button>
                </li>
              );
            })}
          </ul>
        </div>
      )}
      {assign && (
        <AssignDialog
          item={assign}
          onClose={() => setAssign(null)}
          onDone={(gameId) => {
            setAssign(null);
            load();
            onAssigned(gameId);
          }}
        />
      )}
      <ConfirmDialog
        open={remove != null}
        title={t("modInbox.deleteTitle")}
        text={t("modInbox.deleteText", { name: remove?.name ?? "" })}
        confirmLabel={t("modInbox.delete")}
        danger
        onConfirm={async () => {
          if (!remove) return;
          try {
            await api.modsInboxRemove(remove.id);
          } catch (e) {
            toast.error(e);
          }
          setRemove(null);
          load();
        }}
        onClose={() => setRemove(null)}
      />
    </section>
  );
}

function AssignDialog({ item, onClose, onDone }: { item: ModInboxItem; onClose: () => void; onDone: (gameId: number | null) => void }) {
  const t = useT();
  const a = item.analysis;
  const isMc = a?.decision === "minecraft";
  const [games, setGames] = useState<GameSummary[]>([]);
  const [profiles, setProfiles] = useState<MinecraftProfile[]>([]);
  const [gameId, setGameId] = useState<number | null>(a?.candidates[0]?.gameId ?? null);
  const [profileId, setProfileId] = useState<string | null>(null);
  const [busy, setBusy] = useState(false);

  useEffect(() => {
    if (isMc) api.minecraftOverview().then((o) => setProfiles(o.profiles.filter((p) => p.modsDir))).catch(() => setProfiles([]));
    else data.queryGames({ sort: "title", sortDir: "asc", limit: 5000 }).then(setGames).catch(() => setGames([]));
  }, [isMc]);

  const cands = a?.candidates ?? [];
  const candIds = new Set(cands.map((c) => c.gameId));

  const run = async () => {
    setBusy(true);
    try {
      if (isMc && profileId) {
        await api.minecraftInstallMods(profileId, [item.path]);
        await api.modsInboxRemove(item.id);
        toast.success(t("modInbox.assigned"));
        onDone(null);
      } else if (gameId != null) {
        const c = cands.find((x) => x.gameId === gameId);
        await api.modsInboxAssign(item.id, gameId, c?.folderId ?? null);
        toast.success(t("modInbox.assigned"));
        onDone(gameId);
      }
    } catch (e) {
      const reason = (e as { reason?: string })?.reason;
      if (reason === "no_mod_folder") toast.info(t("modImport.err.no_mod_folder"));
      else toast.error(e);
    } finally {
      setBusy(false);
    }
  };

  return (
    <Modal
      open
      onClose={onClose}
      title={t("modInbox.assignTitle", { name: a?.name ?? item.name })}
      footer={
        <>
          <Button onClick={onClose}>{t("common.cancel")}</Button>
          <Button variant="primary" loading={busy} disabled={isMc ? !profileId : gameId == null} onClick={() => void run()}>
            {t("modInbox.assign")}
          </Button>
        </>
      }
    >
      {isMc ? (
        profiles.length === 0 ? (
          <p className="text-sm text-fg-2">{t("modImport.noProfiles")}</p>
        ) : (
          <Select value={profileId ?? ""} onChange={(e) => setProfileId(e.target.value || null)}>
            <option value="">{t("modImport.pickProfile")}</option>
            {profiles.map((p) => (
              <option key={p.id} value={p.id}>
                {p.launcher} · {p.name}
                {p.version ? ` · ${p.version}` : ""}
              </option>
            ))}
          </Select>
        )
      ) : (
        <Select value={gameId ?? ""} onChange={(e) => setGameId(e.target.value ? Number(e.target.value) : null)}>
          <option value="">{t("modImport.noGame")}</option>
          {cands.length > 0 && (
            <optgroup label={t("modImport.suggested")}>
              {cands.map((c) => (
                <option key={c.gameId} value={c.gameId}>
                  {c.title} ({c.confidence} %)
                </option>
              ))}
            </optgroup>
          )}
          <optgroup label={t("modImport.allGames")}>
            {games
              .filter((g) => !candIds.has(g.id))
              .map((g) => (
                <option key={g.id} value={g.id}>
                  {g.title}
                </option>
              ))}
          </optgroup>
        </Select>
      )}
      <p className="mt-3 text-xs text-muted">{t("modInbox.assignHint")}</p>
    </Modal>
  );
}
