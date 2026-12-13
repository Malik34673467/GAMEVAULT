import { useEffect, useMemo, useState } from "react";
import { AlertTriangle, Archive, Box, CheckCircle2, FileBox, FolderOpen, Inbox, Radar, XCircle } from "lucide-react";
import { useLanguage, useT } from "../../i18n";
import { api } from "../../lib/api";
import { data } from "../../lib/data";
import { cn, formatBytes } from "../../lib/format";
import { modErrorText } from "../../lib/mods";
import { toast } from "../../stores/toast";
import type { AnalyzedMod, GameSummary, Language, MinecraftProfile } from "../../types/api";
import { Badge } from "../ui/Feedback";
import { Button } from "../ui/Button";
import { Select } from "../ui/Form";
import { Modal } from "../ui/Modal";

interface Row {
  a: AnalyzedMod;
  gameId: number | null;
  folderId: number | null;
  confirmed: boolean;
  profileId: string | null;
  result?: { ok: boolean; text: string };
}

function initial(a: AnalyzedMod, preferGameId: number | null): Row {
  const an = a.analysis;
  const top = an?.candidates[0];
  if (!an) return { a, gameId: null, folderId: null, confirmed: false, profileId: null };
  if (an.decision === "minecraft") return { a, gameId: null, folderId: null, confirmed: false, profileId: null };
  if (an.decision === "auto" && top) return { a, gameId: top.gameId, folderId: top.folderId, confirmed: true, profileId: null };
  if (top) return { a, gameId: top.gameId, folderId: top.folderId, confirmed: false, profileId: null };
  return { a, gameId: preferGameId, folderId: null, confirmed: false, profileId: null };
}

/** Shows what GAMEVAULT recognised in dropped/picked mod files and installs them on confirmation. */
export function ModImportDialog({
  paths,
  preferGameId = null,
  onClose,
  onDone,
}: {
  paths: string[];
  preferGameId?: number | null;
  onClose: () => void;
  onDone: () => void;
}) {
  const t = useT();
  const lang = useLanguage();
  const [rows, setRows] = useState<Row[] | null>(null);
  const [games, setGames] = useState<GameSummary[]>([]);
  const [profiles, setProfiles] = useState<MinecraftProfile[]>([]);
  const [busy, setBusy] = useState(false);
  const [done, setDone] = useState(false);

  const analyze = (list: string[]) => api.modsAnalyze(list);

  useEffect(() => {
    analyze(paths)
      .then((r) => setRows(r.map((a) => initial(a, preferGameId))))
      .catch((e) => {
        toast.error(e);
        onClose();
      });
    data.queryGames({ sort: "title", sortDir: "asc", limit: 5000 }).then(setGames).catch(() => setGames([]));
  }, [paths]); // eslint-disable-line react-hooks/exhaustive-deps

  const needsMinecraft = rows?.some((r) => r.a.analysis?.decision === "minecraft") ?? false;
  useEffect(() => {
    if (!needsMinecraft) return;
    api
      .minecraftOverview()
      .then((o) => setProfiles(o.profiles.filter((p) => p.modsDir)))
      .catch(() => setProfiles([]));
  }, [needsMinecraft]);

  const update = (i: number, patch: Partial<Row>) => setRows((cur) => cur?.map((r, j) => (j === i ? { ...r, ...patch } : r)) ?? null);

  const willInstall = (r: Row) =>
    r.a.analysis != null && ((r.a.analysis.decision === "minecraft" && r.profileId != null) || (r.gameId != null && r.confirmed));
  const summary = useMemo(() => {
    const list = rows ?? [];
    return {
      install: list.filter(willInstall).length,
      inbox: list.filter((r) => r.a.analysis && !willInstall(r)).length,
      broken: list.filter((r) => !r.a.analysis).length,
    };
  }, [rows]);

  const detectFolder = async (i: number, gameId: number) => {
    try {
      const found = await api.modsDetect(gameId);
      const sugg = found[0]?.suggestions.filter((s) => !s.alreadyAdded) ?? [];
      if (sugg.length === 0) {
        toast.info(t("modImport.noFolderFound"));
        return;
      }
      for (const s of sugg) await api.folderAdd(gameId, "mods", s.path, s.pattern, s.label);
      toast.success(t("modImport.folderAdded", { n: sugg.length }));
      const [again] = await analyze([rows![i]!.a.source]);
      if (again) {
        const c = again.analysis?.candidates.find((x) => x.gameId === gameId);
        update(i, { a: again, folderId: c?.folderId ?? null });
      }
    } catch (e) {
      toast.error(e);
    }
  };

  const run = async () => {
    if (!rows) return;
    setBusy(true);
    const next = [...rows];
    const toInbox: string[] = [];
    for (let i = 0; i < next.length; i++) {
      const r = next[i]!;
      const an = r.a.analysis;
      if (!an) continue;
      try {
        if (an.decision === "minecraft" && r.profileId) {
          const names = await api.minecraftInstallMods(r.profileId, [r.a.source]);
          next[i] = { ...r, result: { ok: true, text: t("modImport.installedMc", { names: names.join(", ") }) } };
        } else if (r.gameId != null && r.confirmed) {
          const rep = await api.modsImport(r.a.source, r.gameId, r.folderId);
          const names = [...new Set(rep.placed.map((p) => p.name))];
          const text =
            t("modImport.installed", { names: names.slice(0, 4).join(", ") + (names.length > 4 ? " …" : "") }) +
            (rep.skipped ? " " + t("modImport.skipped", { n: rep.skipped }) : "");
          next[i] = { ...r, result: { ok: true, text } };
        } else {
          toInbox.push(r.a.source);
          next[i] = { ...r, result: { ok: true, text: t("modImport.toInbox") } };
        }
      } catch (e) {
        next[i] = { ...r, result: { ok: false, text: errorText(e, t) } };
      }
      setRows([...next]);
    }
    if (toInbox.length) {
      try {
        await api.modsInboxAdd(toInbox);
      } catch (e) {
        toast.error(e);
      }
    }
    setBusy(false);
    setDone(true);
    onDone();
  };

  return (
    <Modal
      open
      onClose={busy ? () => undefined : onClose}
      title={t("modImport.title", { n: paths.length })}
      width="lg"
      footer={
        done ? (
          <Button variant="primary" onClick={onClose}>
            {t("common.close")}
          </Button>
        ) : (
          <>
            <p className="mr-auto text-xs text-muted">
              {t("modImport.summary", { install: summary.install, inbox: summary.inbox })}
              {summary.broken > 0 && ` · ${t("modImport.broken", { n: summary.broken })}`}
            </p>
            <Button onClick={onClose} disabled={busy}>
              {t("common.cancel")}
            </Button>
            <Button variant="primary" loading={busy} disabled={!rows || summary.install + summary.inbox === 0} onClick={() => void run()}>
              {t("modImport.run")}
            </Button>
          </>
        )
      }
    >
      {rows == null ? (
        <p className="flex items-center gap-2 py-8 text-sm text-muted">
          <Radar className="size-4 animate-pulse text-accent" /> {t("modImport.analyzing")}
        </p>
      ) : (
        <ul className="space-y-2.5">
          {rows.map((r, i) => (
            <ImportRow
              key={r.a.source}
              r={r}
              games={games}
              profiles={profiles}
              lang={lang}
              locked={busy || done}
              onChange={(p) => update(i, p)}
              onDetectFolder={(g) => void detectFolder(i, g)}
            />
          ))}
        </ul>
      )}
      <p className="mt-4 text-[11px] leading-relaxed text-muted">{t("modImport.safety")}</p>
    </Modal>
  );
}

function errorText(e: unknown, t: ReturnType<typeof useT>): string {
  return modErrorText(e, t) ?? (e as { technical?: string; message?: string })?.technical ?? (e as { message?: string })?.message ?? String(e);
}

function ImportRow({
  r,
  games,
  profiles,
  lang,
  locked,
  onChange,
  onDetectFolder,
}: {
  r: Row;
  games: GameSummary[];
  profiles: MinecraftProfile[];
  lang: Language;
  locked: boolean;
  onChange: (p: Partial<Row>) => void;
  onDetectFolder: (gameId: number) => void;
}) {
  const t = useT();
  const an = r.a.analysis;
  const fileName = r.a.source.split(/[\\/]/).pop() ?? r.a.source;

  if (!an) {
    return (
      <li className="flex items-start gap-3 rounded-lg border border-danger/40 bg-danger/6 px-3 py-2.5">
        <XCircle className="mt-0.5 size-4 shrink-0 text-danger" />
        <div className="min-w-0">
          <p className="truncate text-[13px] font-medium">{fileName}</p>
          <p className="text-[11.5px] text-fg-2">{t("modImport.unreadable")}</p>
        </div>
      </li>
    );
  }

  const Icon = an.kind === "archive" ? Archive : an.kind === "folder" ? FolderOpen : FileBox;
  const cand = an.candidates.find((c) => c.gameId === r.gameId);
  const isMc = an.decision === "minecraft";
  const candIds = new Set(an.candidates.map((c) => c.gameId));
  const noFolder = r.gameId != null && cand != null && cand.folderId == null;

  return (
    <li className={cn("rounded-lg border px-3 py-2.5", r.result ? (r.result.ok ? "border-success/40" : "border-danger/40") : "border-line bg-bg-2/50")}>
      <div className="flex items-start gap-3">
        <Icon className="mt-0.5 size-4 shrink-0 text-accent" />
        <div className="min-w-0 flex-1">
          <p className="flex flex-wrap items-center gap-x-2 gap-y-1 text-[13px] font-medium">
            <span className="truncate">{an.name}</span>
            {an.meta.version && <Badge>v{an.meta.version}</Badge>}
            {an.meta.loader && <Badge tone="accent">{an.meta.loader}</Badge>}
            {isMc && an.minecraft?.minecraft && <Badge>MC {an.minecraft.minecraft}</Badge>}
          </p>
          <p className="truncate text-[11px] text-muted" title={r.a.source}>
            {fileName} · {t("modImport.files", { n: an.files })} · {formatBytes(an.sizeBytes, lang)}
          </p>
          <DecisionLine r={r} />
          {an.warnings.map((w) => (
            <p key={w} className="mt-1 flex items-start gap-1.5 text-[11.5px] text-warning">
              <AlertTriangle className="mt-px size-3.5 shrink-0" />
              {t(`modImport.warn.${w}`, { game: an.detectedGame ?? "" })}
            </p>
          ))}
          {an.meta.dependencies.length > 0 && (
            <p className="mt-1 truncate text-[11px] text-fg-2" title={an.meta.dependencies.join(", ")}>
              {t("modImport.deps", { list: an.meta.dependencies.slice(0, 5).join(", ") })}
            </p>
          )}

          {!r.result && !locked && (
            <div className="mt-2 flex flex-wrap items-center gap-2">
              {isMc ? (
                profiles.length === 0 ? (
                  <p className="text-[11.5px] text-fg-2">{t("modImport.noProfiles")}</p>
                ) : (
                  <Select value={r.profileId ?? ""} onChange={(e) => onChange({ profileId: e.target.value || null })} className="w-96 max-w-full">
                    <option value="">{t("modImport.pickProfile")}</option>
                    {profiles.map((p) => (
                      <option key={p.id} value={p.id}>
                        {p.launcher} · {p.name}
                        {p.version ? ` · ${p.version}` : ""}
                        {p.loader ? ` · ${p.loader}` : ""}
                      </option>
                    ))}
                  </Select>
                )
              ) : (
                <>
                  <Select
                    value={r.gameId ?? ""}
                    onChange={(e) => {
                      const id = e.target.value ? Number(e.target.value) : null;
                      const c = an.candidates.find((x) => x.gameId === id);
                      onChange({ gameId: id, folderId: c?.folderId ?? null, confirmed: id != null && (r.confirmed || c == null) });
                    }}
                    className="w-80 max-w-full"
                  >
                    <option value="">{t("modImport.noGame")}</option>
                    {an.candidates.length > 0 && (
                      <optgroup label={t("modImport.suggested")}>
                        {an.candidates.map((c) => (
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
                  {r.gameId != null && an.decision !== "auto" && (
                    <label className="flex cursor-pointer items-center gap-1.5 text-[12px] text-fg-2">
                      <input type="checkbox" className="accent-[var(--gv-accent)]" checked={r.confirmed} onChange={(e) => onChange({ confirmed: e.target.checked })} />
                      {t("modImport.confirm")}
                    </label>
                  )}
                  {noFolder && (
                    <Button size="sm" variant="ghost" onClick={() => onDetectFolder(r.gameId!)}>
                      {t("modImport.detectFolder")}
                    </Button>
                  )}
                  {cand?.folderLabel && <span className="text-[11px] text-muted">→ {cand.folderLabel}</span>}
                </>
              )}
            </div>
          )}
          {r.result && (
            <p className={cn("mt-1.5 flex items-start gap-1.5 text-[12px]", r.result.ok ? "text-success" : "text-danger")}>
              {r.result.ok ? <CheckCircle2 className="mt-px size-3.5 shrink-0" /> : <XCircle className="mt-px size-3.5 shrink-0" />}
              {r.result.text}
            </p>
          )}
        </div>
      </div>
    </li>
  );
}

function DecisionLine({ r }: { r: Row }) {
  const t = useT();
  const an = r.a.analysis!;
  const top = an.candidates[0];
  if (an.decision === "minecraft")
    return (
      <p className="mt-1 flex items-center gap-1.5 text-[11.5px] text-accent-2">
        <Box className="size-3.5" /> {t("modImport.decision.minecraft")}
      </p>
    );
  if (an.decision === "auto" && top)
    return <p className="mt-1 text-[11.5px] text-success">{t("modImport.decision.auto", { game: top.title, n: top.confidence })}</p>;
  if (an.decision === "confirm" && top)
    return <p className="mt-1 text-[11.5px] text-warning">{t("modImport.decision.confirm", { game: top.title, n: top.confidence })}</p>;
  return (
    <p className="mt-1 flex items-center gap-1.5 text-[11.5px] text-fg-2">
      <Inbox className="size-3.5" /> {t("modImport.decision.unknown")}
    </p>
  );
}
