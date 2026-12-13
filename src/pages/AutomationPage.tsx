// GAMEVAULT Automation (Phase 11): rules WHEN → AND → THEN, visual editor,
// templates, test runs and a visible history of everything that ran.

import { useCallback, useEffect, useMemo, useState, type ReactNode } from "react";
import {
  AlertTriangle,
  ArrowDown,
  Bell,
  CircleCheck,
  CirclePlay,
  Copy,
  FlaskConical,
  FolderOpen,
  History,
  Pencil,
  Plus,
  Sparkles,
  Trash2,
  Workflow,
  X,
  Zap,
} from "lucide-react";
import { useLanguage, useT, type TKey } from "../i18n";
import { api, onEvent, pickFile, pickFolder } from "../lib/api";
import { data } from "../lib/data";
import { cn, formatRelative } from "../lib/format";
import { useSettings } from "../stores/settings";
import { toast } from "../stores/toast";
import type { Action, AutomationRule, AutomationRun, Condition, GameSummary, GuardianApp, PowerPlan, RuleBody, Trigger } from "../types/api";
import { Button } from "../components/ui/Button";
import { Select, TextInput, Toggle } from "../components/ui/Form";
import { ConfirmDialog, Modal } from "../components/ui/Modal";

const TRIGGERS: Trigger["type"][] = ["gameStart", "gameEnd", "appStart", "windowsStart", "processStart", "processEnd", "storageLow", "time", "downloadDone", "downloadFailed"];
const CONDITIONS: Condition["type"][] = ["noGameRunning", "gameRunning", "processRunning", "processNotRunning", "cpuAbove", "cpuBelow", "gpuAbove", "gpuBelow", "freeSpaceBelow", "timeBetween", "downloadRunning", "noDownloadRunning"];
const ACTIONS: Action["type"][] = ["notify", "launchApp", "launchGame", "closeApp", "powerPlan", "guardianScan", "openFolder", "pauseDownloads", "resumeDownloads", "runCommand"];
const CRITICAL: Action["type"][] = ["closeApp", "runCommand"];

function newTrigger(type: Trigger["type"]): Trigger {
  switch (type) {
    case "gameStart":
    case "gameEnd":
      return { type, gameId: null };
    case "processStart":
    case "processEnd":
      return { type, name: "" };
    case "time":
      return { type, at: "20:00", days: [] };
    default:
      return { type } as Trigger;
  }
}

function newCondition(type: Condition["type"]): Condition {
  switch (type) {
    case "cpuAbove":
    case "cpuBelow":
    case "gpuAbove":
    case "gpuBelow":
      return { type, pct: 80 };
    case "freeSpaceBelow":
      return { type, mount: "C:\\", gb: 20 };
    case "processRunning":
    case "processNotRunning":
      return { type, name: "" };
    case "gameRunning":
      return { type, gameId: null };
    case "timeBetween":
      return { type, from: "18:00", to: "23:00" };
    default:
      return { type } as Condition;
  }
}

function newAction(type: Action["type"]): Action {
  switch (type) {
    case "launchApp":
      return { type, path: "", args: [] };
    case "runCommand":
      return { type, program: "", args: [] };
    case "launchGame":
      return { type, gameId: 0 };
    case "closeApp":
      return { type, name: "" };
    case "notify":
      return { type, title: "GAMEVAULT", body: "" };
    case "powerPlan":
      return { type, guid: "", name: "" };
    case "guardianScan":
      return { type, appId: null, deep: false };
    case "openFolder":
      return { type, path: "" };
    case "pauseDownloads":
    case "resumeDownloads":
      return { type };
  }
}

/** Ready-made rules that people often want. */
function templates(t: ReturnType<typeof useT>): Array<{ key: string; name: string; body: RuleBody }> {
  return [
    {
      key: "power",
      name: t("auto.tpl.power"),
      body: { trigger: { type: "gameStart", gameId: null }, conditions: [], actions: [{ type: "powerPlan", guid: "", name: "" }], confirmedCritical: false },
    },
    {
      key: "powerBack",
      name: t("auto.tpl.powerBack"),
      body: { trigger: { type: "gameEnd", gameId: null }, conditions: [{ type: "noGameRunning" }], actions: [{ type: "powerPlan", guid: "", name: "" }], confirmedCritical: false },
    },
    {
      key: "discord",
      name: t("auto.tpl.discord"),
      body: { trigger: { type: "gameStart", gameId: null }, conditions: [{ type: "processNotRunning", name: "Discord.exe" }], actions: [{ type: "launchApp", path: "", args: [] }], confirmedCritical: false },
    },
    {
      key: "storage",
      name: t("auto.tpl.storage"),
      body: { trigger: { type: "storageLow" }, conditions: [], actions: [{ type: "notify", title: t("auto.tpl.storageTitle"), body: t("auto.tpl.storageBody") }], confirmedCritical: false },
    },
    {
      key: "guardian",
      name: t("auto.tpl.guardian"),
      body: { trigger: { type: "time", at: "20:00", days: [7] }, conditions: [{ type: "noGameRunning" }], actions: [{ type: "guardianScan", appId: null, deep: false }], confirmedCritical: false },
    },
    {
      key: "late",
      name: t("auto.tpl.late"),
      body: { trigger: { type: "time", at: "23:30", days: [] }, conditions: [{ type: "gameRunning", gameId: null }], actions: [{ type: "notify", title: t("auto.tpl.lateTitle"), body: t("auto.tpl.lateBody") }], confirmedCritical: false },
    },
  ];
}

export function AutomationPage() {
  const t = useT();
  const lang = useLanguage();
  const values = useSettings((s) => s.values);
  const setSetting = useSettings((s) => s.set);
  const [rules, setRules] = useState<AutomationRule[] | null>(null);
  const [runs, setRuns] = useState<AutomationRun[]>([]);
  const [editing, setEditing] = useState<{ id: number | null; name: string; body: RuleBody } | null>(null);
  const [testing, setTesting] = useState<AutomationRule | null>(null);
  const [deleting, setDeleting] = useState<AutomationRule | null>(null);

  const reload = useCallback(() => {
    api.automationList().then(setRules).catch(() => setRules([]));
    api.automationRuns(null).then(setRuns).catch(() => setRuns([]));
  }, []);
  useEffect(() => {
    reload();
    let stop: (() => void) | undefined;
    void onEvent("gv://automation-run", reload).then((s) => (stop = s));
    return () => stop?.();
  }, [reload]);

  const tpls = useMemo(() => templates(t), [t]);

  return (
    <div className="mx-auto max-w-6xl space-y-8 pb-12">
      <header className="flex flex-wrap items-end justify-between gap-4">
        <div>
          <h1 className="text-[26px] font-bold tracking-tight">{t("auto.title")}</h1>
          <p className="mt-1 max-w-2xl text-sm text-fg-2">{t("auto.subtitle")}</p>
        </div>
        <div className="flex items-center gap-4">
          <label className="flex items-center gap-2 text-sm text-fg-2">
            <Toggle label={t("auto.master")} checked={values.automationEnabled} onChange={(v) => setSetting("automationEnabled", v).catch(toast.error)} />
            {values.automationEnabled ? t("auto.masterOn") : t("auto.masterOff")}
          </label>
          <Button variant="primary" icon={<Plus className="size-4" />} onClick={() => setEditing({ id: null, name: "", body: { trigger: newTrigger("gameStart"), conditions: [], actions: [newAction("notify")], confirmedCritical: false } })}>
            {t("auto.new")}
          </Button>
        </div>
      </header>

      {!values.automationEnabled && <p className="rounded-xl border border-warning/30 bg-warning/10 px-4 py-3 text-sm text-warning">{t("auto.pausedHint")}</p>}

      <section>
        <h2 className="mb-3 flex items-center gap-2 text-[15px] font-semibold">
          <Sparkles className="size-4 text-accent" />
          {t("auto.templates")}
        </h2>
        <div className="grid grid-cols-1 gap-2 sm:grid-cols-2 lg:grid-cols-3">
          {tpls.map((tp) => (
            <button
              key={tp.key}
              type="button"
              onClick={() => setEditing({ id: null, name: tp.name, body: structuredClone(tp.body) })}
              className="rounded-xl border border-line bg-card px-4 py-3 text-left text-sm transition-colors hover:border-accent/50"
            >
              <p className="font-medium">{tp.name}</p>
              <p className="mt-0.5 text-xs text-muted">{t(`auto.tpl.${tp.key}Hint` as TKey)}</p>
            </button>
          ))}
        </div>
      </section>

      <section>
        <h2 className="mb-3 text-[17px] font-semibold">{t("auto.rules")}</h2>
        {rules && rules.length === 0 ? (
          <div className="rounded-xl border border-dashed border-line bg-card/50 px-6 py-10 text-center">
            <Workflow className="mx-auto mb-3 size-8 text-accent" />
            <p className="font-medium">{t("auto.emptyTitle")}</p>
            <p className="mx-auto mt-1 max-w-lg text-sm text-fg-2">{t("auto.emptyText")}</p>
          </div>
        ) : (
          <div className="space-y-3">
            {rules?.map((r) => (
              <RuleCard
                key={r.id}
                rule={r}
                onToggle={(v) => api.automationSetEnabled(r.id, v).then(reload).catch(toast.error)}
                onEdit={() => setEditing({ id: r.id, name: r.name, body: { trigger: r.trigger, conditions: r.conditions, actions: r.actions, confirmedCritical: r.confirmedCritical } })}
                onTest={() => setTesting(r)}
                onDuplicate={() => api.automationDuplicate(r.id, t("auto.copySuffix")).then(reload).catch(toast.error)}
                onDelete={() => setDeleting(r)}
              />
            ))}
          </div>
        )}
      </section>

      <section className="rounded-xl border border-line bg-card p-5">
        <h2 className="mb-1 flex items-center gap-2 text-[15px] font-semibold">
          <History className="size-4 text-accent" />
          {t("auto.history")}
        </h2>
        <p className="mb-3 text-xs text-muted">{t("auto.historyHint")}</p>
        {runs.length === 0 ? (
          <p className="py-4 text-center text-sm text-muted">{t("auto.noRuns")}</p>
        ) : (
          <div className="max-h-80 overflow-y-auto rounded-lg border border-line">
            <table className="w-full text-left text-xs">
              <thead className="sticky top-0 bg-elevated text-muted">
                <tr>
                  <th className="px-3 py-2 font-medium">{t("auto.when")}</th>
                  <th className="px-3 py-2 font-medium">{t("auto.rule")}</th>
                  <th className="px-3 py-2 font-medium">{t("auto.result")}</th>
                  <th className="px-3 py-2 font-medium">{t("auto.details")}</th>
                </tr>
              </thead>
              <tbody>
                {runs.map((r) => (
                  <tr key={r.id} className="border-t border-line/70">
                    <td className="px-3 py-1.5 whitespace-nowrap text-fg-2">{new Date(r.at).toLocaleString(lang, { dateStyle: "short", timeStyle: "short" })}</td>
                    <td className="px-3 py-1.5 font-medium">{r.ruleName}</td>
                    <td className="px-3 py-1.5">
                      <span className={cn("rounded px-1.5 py-0.5", r.result === "ok" ? "bg-success/12 text-success" : r.result === "failed" ? "bg-danger/12 text-danger" : "bg-elevated text-fg-2")}>
                        {t(`auto.results.${r.result}` as TKey)}
                      </span>
                    </td>
                    <td className="max-w-md truncate px-3 py-1.5 font-mono text-muted" title={r.message ?? ""}>
                      {r.message}
                    </td>
                  </tr>
                ))}
              </tbody>
            </table>
          </div>
        )}
      </section>

      {editing && <RuleEditor initial={editing} onClose={() => setEditing(null)} onSaved={reload} />}
      {testing && <TestDialog rule={testing} onClose={() => setTesting(null)} onDone={reload} />}
      <ConfirmDialog
        open={deleting != null}
        title={t("auto.deleteTitle")}
        text={t("auto.deleteText", { name: deleting?.name ?? "" })}
        confirmLabel={t("common.remove")}
        danger
        onConfirm={() => {
          if (deleting) void api.automationDelete(deleting.id).then(reload).catch(toast.error);
          setDeleting(null);
        }}
        onClose={() => setDeleting(null)}
      />
    </div>
  );
}

// ----- Describing rules ----------------------------------------------------------

function useNames() {
  const [games, setGames] = useState<GameSummary[]>([]);
  const [apps, setApps] = useState<GuardianApp[]>([]);
  useEffect(() => {
    data.queryGames({ sort: "title", sortDir: "asc", limit: 5000 }).then(setGames).catch(() => setGames([]));
    api.guardianList().then(setApps).catch(() => setApps([]));
  }, []);
  return { games, apps };
}

function fileName(p: string) {
  return p.split(/[\\/]/).filter(Boolean).pop() ?? p;
}

function describeTrigger(tr: Trigger, t: ReturnType<typeof useT>, games: GameSummary[]): string {
  const game = (id: number | null) => (id == null ? t("auto.anyGame") : games.find((g) => g.id === id)?.title ?? `#${id}`);
  switch (tr.type) {
    case "gameStart":
    case "gameEnd":
      return t(`auto.trigger.${tr.type}Desc` as TKey, { game: game(tr.gameId) });
    case "processStart":
    case "processEnd":
      return t(`auto.trigger.${tr.type}Desc` as TKey, { name: tr.name || "…" });
    case "time":
      return t("auto.trigger.timeDesc", { at: tr.at, days: tr.days.length ? tr.days.map((d) => t(`auto.day.${d}` as TKey)).join(", ") : t("auto.everyDay") });
    default:
      return t(`auto.trigger.${tr.type}` as TKey);
  }
}

function describeCondition(c: Condition, t: ReturnType<typeof useT>, games: GameSummary[]): string {
  switch (c.type) {
    case "cpuAbove":
    case "cpuBelow":
    case "gpuAbove":
    case "gpuBelow":
      return t(`auto.cond.${c.type}Desc` as TKey, { pct: c.pct });
    case "freeSpaceBelow":
      return t("auto.cond.freeSpaceBelowDesc", { mount: c.mount, gb: c.gb });
    case "processRunning":
    case "processNotRunning":
      return t(`auto.cond.${c.type}Desc` as TKey, { name: c.name || "…" });
    case "gameRunning":
      return c.gameId == null ? t("auto.cond.gameRunning") : t("auto.cond.gameRunningDesc", { game: games.find((g) => g.id === c.gameId)?.title ?? `#${c.gameId}` });
    case "timeBetween":
      return t("auto.cond.timeBetweenDesc", { from: c.from, to: c.to });
    default:
      return t(`auto.cond.${c.type}` as TKey);
  }
}

function describeAction(a: Action, t: ReturnType<typeof useT>, games: GameSummary[], apps: GuardianApp[]): string {
  switch (a.type) {
    case "launchApp":
      return t("auto.act.launchAppDesc", { name: a.path ? fileName(a.path) : "…" });
    case "runCommand":
      return t("auto.act.runCommandDesc", { name: a.program ? fileName(a.program) : "…" });
    case "launchGame":
      return t("auto.act.launchGameDesc", { game: games.find((g) => g.id === a.gameId)?.title ?? "…" });
    case "closeApp":
      return t("auto.act.closeAppDesc", { name: a.name || "…" });
    case "notify":
      return t("auto.act.notifyDesc", { title: a.title });
    case "powerPlan":
      return t("auto.act.powerPlanDesc", { name: a.name || "…" });
    case "guardianScan":
      return t(a.deep ? "auto.act.guardianDeepDesc" : "auto.act.guardianScanDesc", { app: a.appId == null ? t("auto.allApps") : apps.find((x) => x.id === a.appId)?.name ?? `#${a.appId}` });
    case "openFolder":
      return t("auto.act.openFolderDesc", { name: a.path ? fileName(a.path) : "…" });
    case "pauseDownloads":
    case "resumeDownloads":
      return t(`auto.act.${a.type}` as TKey);
  }
}

function Chip({ children, tone }: { children: ReactNode; tone: "when" | "and" | "then" }) {
  return (
    <span
      className={cn(
        "inline-flex items-center rounded-lg border px-2 py-1 text-xs",
        tone === "when" && "border-accent/40 bg-accent/10 text-fg",
        tone === "and" && "border-line bg-bg-2 text-fg-2",
        tone === "then" && "border-success/30 bg-success/10 text-fg",
      )}
    >
      {children}
    </span>
  );
}

function RuleCard(props: { rule: AutomationRule; onToggle: (v: boolean) => void; onEdit: () => void; onTest: () => void; onDuplicate: () => void; onDelete: () => void }) {
  const t = useT();
  const lang = useLanguage();
  const { games, apps } = useNames();
  const r = props.rule;
  return (
    <div className={cn("rounded-xl border bg-card p-4", r.enabled ? "border-line" : "border-line/60 opacity-70")}>
      <div className="flex flex-wrap items-start gap-3">
        <Toggle label={r.name} checked={r.enabled} onChange={props.onToggle} />
        <div className="min-w-0 flex-1">
          <p className="flex items-center gap-2 text-[15px] font-semibold">
            {r.name}
            {r.critical && (
              <span className="inline-flex items-center gap-1 rounded border border-warning/30 px-1.5 text-[10.5px] font-medium text-warning">
                <AlertTriangle className="size-3" />
                {t("auto.critical")}
              </span>
            )}
          </p>
          <div className="mt-2 flex flex-wrap items-center gap-1.5">
            <span className="text-[11px] font-semibold tracking-wide text-muted uppercase">{t("auto.whenLabel")}</span>
            <Chip tone="when">{describeTrigger(r.trigger, t, games)}</Chip>
            {r.conditions.map((c, i) => (
              <span key={i} className="contents">
                <span className="text-[11px] font-semibold tracking-wide text-muted uppercase">{t("auto.andLabel")}</span>
                <Chip tone="and">{describeCondition(c, t, games)}</Chip>
              </span>
            ))}
            <span className="text-[11px] font-semibold tracking-wide text-muted uppercase">→ {t("auto.thenLabel")}</span>
            {r.actions.map((a, i) => (
              <Chip key={i} tone="then">
                {describeAction(a, t, games, apps)}
              </Chip>
            ))}
          </div>
          <p className="mt-2 text-[11px] text-muted">{r.lastRunAt ? t("auto.lastRun", { when: formatRelative(r.lastRunAt, lang) }) : t("auto.neverRun")}</p>
        </div>
        <div className="flex shrink-0 gap-1">
          <IconBtn label={t("auto.edit")} onClick={props.onEdit}>
            <Pencil className="size-4" />
          </IconBtn>
          <IconBtn label={t("auto.test")} onClick={props.onTest}>
            <FlaskConical className="size-4" />
          </IconBtn>
          <IconBtn label={t("auto.duplicate")} onClick={props.onDuplicate}>
            <Copy className="size-4" />
          </IconBtn>
          <IconBtn label={t("common.remove")} onClick={props.onDelete}>
            <Trash2 className="size-4" />
          </IconBtn>
        </div>
      </div>
    </div>
  );
}

function IconBtn({ label, onClick, children }: { label: string; onClick: () => void; children: ReactNode }) {
  return (
    <button type="button" title={label} aria-label={label} onClick={onClick} className="grid size-8 place-items-center rounded-lg text-muted hover:bg-elevated hover:text-fg">
      {children}
    </button>
  );
}

// ----- Editor --------------------------------------------------------------------

function Block({ label, tone, children, icon }: { label: string; tone: "when" | "and" | "then"; children: ReactNode; icon: ReactNode }) {
  return (
    <div className={cn("rounded-xl border p-4", tone === "when" ? "border-accent/40 bg-accent/5" : tone === "then" ? "border-success/30 bg-success/5" : "border-line bg-bg-2/50")}>
      <p className="mb-3 flex items-center gap-2 text-[12px] font-bold tracking-[0.12em] uppercase">
        {icon}
        {label}
      </p>
      {children}
    </div>
  );
}

function Arrow() {
  return (
    <div className="flex justify-center py-1 text-muted">
      <ArrowDown className="size-4" />
    </div>
  );
}

function ProcessInput({ value, onChange, processes }: { value: string; onChange: (v: string) => void; processes: string[] }) {
  const t = useT();
  return (
    <>
      <TextInput value={value} onChange={(e) => onChange(e.target.value)} list="gv-processes" placeholder={t("auto.processPlaceholder")} className="w-56 font-mono text-xs" maxLength={64} />
      <datalist id="gv-processes">
        {processes.map((p) => (
          <option key={p} value={p} />
        ))}
      </datalist>
    </>
  );
}

function GameSelect({ value, onChange, games, allowAny }: { value: number | null; onChange: (v: number | null) => void; games: GameSummary[]; allowAny: boolean }) {
  const t = useT();
  return (
    <Select value={value ?? ""} onChange={(e) => onChange(e.target.value ? Number(e.target.value) : null)} className="w-64">
      {allowAny ? <option value="">{t("auto.anyGame")}</option> : <option value="">{t("auto.chooseGame")}</option>}
      {games.map((g) => (
        <option key={g.id} value={g.id}>
          {g.title}
        </option>
      ))}
    </Select>
  );
}

function RuleEditor({ initial, onClose, onSaved }: { initial: { id: number | null; name: string; body: RuleBody }; onClose: () => void; onSaved: () => void }) {
  const t = useT();
  const { games, apps } = useNames();
  const [name, setName] = useState(initial.name);
  const [body, setBody] = useState<RuleBody>(initial.body);
  const [busy, setBusy] = useState(false);
  const [plans, setPlans] = useState<PowerPlan[]>([]);
  const [processes, setProcesses] = useState<string[]>([]);

  useEffect(() => {
    api.automationPowerPlans().then(setPlans).catch(() => setPlans([]));
    api.automationProcesses().then(setProcesses).catch(() => setProcesses([]));
  }, []);

  const critical = body.actions.some((a) => CRITICAL.includes(a.type));
  // Things that still need a choice before the rule can work.
  const incomplete =
    body.actions.some(
      (a) =>
        (a.type === "launchApp" && !a.path) ||
        (a.type === "runCommand" && !a.program) ||
        (a.type === "powerPlan" && !a.guid) ||
        (a.type === "openFolder" && !a.path) ||
        (a.type === "launchGame" && !a.gameId) ||
        (a.type === "closeApp" && !a.name.trim()) ||
        (a.type === "notify" && !a.title.trim()),
    ) ||
    ((tr0) => (tr0.type === "processStart" || tr0.type === "processEnd") && !tr0.name.trim())(body.trigger) ||
    body.conditions.some((c) => (c.type === "processRunning" || c.type === "processNotRunning") && !c.name.trim());
  const setTrigger = (tr: Trigger) => setBody((b) => ({ ...b, trigger: tr }));
  const setCond = (i: number, c: Condition) => setBody((b) => ({ ...b, conditions: b.conditions.map((x, j) => (j === i ? c : x)) }));
  const setAct = (i: number, a: Action) => setBody((b) => ({ ...b, actions: b.actions.map((x, j) => (j === i ? a : x)), confirmedCritical: CRITICAL.includes(a.type) && !CRITICAL.includes(b.actions[i]?.type as Action["type"]) ? false : b.confirmedCritical }));

  const save = async () => {
    setBusy(true);
    try {
      if (initial.id == null) await api.automationCreate(name.trim(), body);
      else await api.automationUpdate(initial.id, name.trim(), body);
      toast.success(t("auto.saved"));
      onSaved();
      onClose();
    } catch (e) {
      toast.error(e);
    } finally {
      setBusy(false);
    }
  };

  const tr = body.trigger;
  return (
    <Modal
      open
      onClose={onClose}
      title={initial.id == null ? t("auto.new") : t("auto.edit")}
      width="lg"
      footer={
        <>
          <Button variant="ghost" onClick={onClose}>
            {t("common.cancel")}
          </Button>
          <Button variant="primary" loading={busy} disabled={!name.trim() || body.actions.length === 0 || incomplete || (critical && !body.confirmedCritical)} onClick={() => void save()}>
            {t("common.save")}
          </Button>
        </>
      }
    >
      <TextInput value={name} onChange={(e) => setName(e.target.value)} placeholder={t("auto.namePlaceholder")} maxLength={80} className="mb-4 w-full" />
      {incomplete && <p className="mb-3 text-xs text-warning">{t("auto.incomplete")}</p>}

      <Block label={t("auto.whenLabel")} tone="when" icon={<Zap className="size-4 text-accent" />}>
        <div className="flex flex-wrap items-center gap-2">
          <Select value={tr.type} onChange={(e) => setTrigger(newTrigger(e.target.value as Trigger["type"]))} className="w-60">
            {TRIGGERS.map((x) => (
              <option key={x} value={x}>
                {t(`auto.trigger.${x}` as TKey)}
              </option>
            ))}
          </Select>
          {(tr.type === "gameStart" || tr.type === "gameEnd") && <GameSelect value={tr.gameId} onChange={(v) => setTrigger({ ...tr, gameId: v })} games={games} allowAny />}
          {(tr.type === "processStart" || tr.type === "processEnd") && <ProcessInput value={tr.name} onChange={(v) => setTrigger({ ...tr, name: v })} processes={processes} />}
          {tr.type === "time" && (
            <>
              <TextInput type="time" value={tr.at} onChange={(e) => setTrigger({ ...tr, at: e.target.value })} className="w-28" />
              <div className="flex gap-1">
                {[1, 2, 3, 4, 5, 6, 7].map((d) => (
                  <button
                    key={d}
                    type="button"
                    aria-pressed={tr.days.includes(d)}
                    onClick={() => setTrigger({ ...tr, days: tr.days.includes(d) ? tr.days.filter((x) => x !== d) : [...tr.days, d].sort() })}
                    className={cn("h-8 w-9 rounded-md border text-xs", tr.days.includes(d) ? "border-accent bg-accent/15 text-fg" : "border-line text-muted")}
                  >
                    {t(`auto.day.${d}` as TKey)}
                  </button>
                ))}
              </div>
              <span className="text-xs text-muted">{tr.days.length === 0 && t("auto.everyDay")}</span>
            </>
          )}
        </div>
        {tr.type === "windowsStart" && <p className="mt-2 text-xs text-muted">{t("auto.windowsStartHint")}</p>}
      </Block>
      <Arrow />
      <Block label={t("auto.andLabel")} tone="and" icon={<CircleCheck className="size-4 text-fg-2" />}>
        {body.conditions.length === 0 && <p className="mb-2 text-xs text-muted">{t("auto.noConditions")}</p>}
        <div className="space-y-2">
          {body.conditions.map((c, i) => (
            <div key={i} className="flex flex-wrap items-center gap-2">
              <Select value={c.type} onChange={(e) => setCond(i, newCondition(e.target.value as Condition["type"]))} className="w-60">
                {CONDITIONS.map((x) => (
                  <option key={x} value={x}>
                    {t(`auto.cond.${x}` as TKey)}
                  </option>
                ))}
              </Select>
              {(c.type === "cpuAbove" || c.type === "cpuBelow" || c.type === "gpuAbove" || c.type === "gpuBelow") && (
                <span className="flex items-center gap-1 text-sm">
                  <TextInput type="number" min={0} max={100} value={c.pct} onChange={(e) => setCond(i, { ...c, pct: Number(e.target.value) })} className="w-20" /> %
                </span>
              )}
              {c.type === "freeSpaceBelow" && (
                <>
                  <TextInput value={c.mount} onChange={(e) => setCond(i, { ...c, mount: e.target.value })} className="w-20 font-mono" />
                  <span className="flex items-center gap-1 text-sm">
                    <TextInput type="number" min={1} value={c.gb} onChange={(e) => setCond(i, { ...c, gb: Number(e.target.value) })} className="w-24" /> GB
                  </span>
                </>
              )}
              {(c.type === "processRunning" || c.type === "processNotRunning") && <ProcessInput value={c.name} onChange={(v) => setCond(i, { ...c, name: v })} processes={processes} />}
              {c.type === "gameRunning" && <GameSelect value={c.gameId} onChange={(v) => setCond(i, { ...c, gameId: v })} games={games} allowAny />}
              {c.type === "timeBetween" && (
                <>
                  <TextInput type="time" value={c.from} onChange={(e) => setCond(i, { ...c, from: e.target.value })} className="w-28" />–
                  <TextInput type="time" value={c.to} onChange={(e) => setCond(i, { ...c, to: e.target.value })} className="w-28" />
                </>
              )}
              <IconBtn label={t("common.remove")} onClick={() => setBody((b) => ({ ...b, conditions: b.conditions.filter((_, j) => j !== i) }))}>
                <X className="size-4" />
              </IconBtn>
            </div>
          ))}
        </div>
        {body.conditions.length < 10 && (
          <Button size="sm" variant="ghost" className="mt-2 -ml-2" icon={<Plus className="size-4" />} onClick={() => setBody((b) => ({ ...b, conditions: [...b.conditions, newCondition("noGameRunning")] }))}>
            {t("auto.addCondition")}
          </Button>
        )}
      </Block>
      <Arrow />
      <Block label={t("auto.thenLabel")} tone="then" icon={<CirclePlay className="size-4 text-success" />}>
        <div className="space-y-3">
          {body.actions.map((a, i) => (
            <div key={i} className="space-y-2">
              <div className="flex flex-wrap items-center gap-2">
                <Select value={a.type} onChange={(e) => setAct(i, newAction(e.target.value as Action["type"]))} className="w-60">
                  {ACTIONS.map((x) => (
                    <option key={x} value={x}>
                      {t(`auto.act.${x}` as TKey)}
                    </option>
                  ))}
                </Select>
                {(a.type === "launchApp" || a.type === "runCommand") && (
                  <>
                    <TextInput readOnly value={a.type === "launchApp" ? a.path : a.program} placeholder={t("auto.noProgram")} className="min-w-48 flex-1 font-mono text-xs" />
                    <Button
                      size="sm"
                      icon={<FolderOpen className="size-4" />}
                      onClick={async () => {
                        const p = await pickFile(t("auto.programs"), ["exe"]);
                        if (p) setAct(i, a.type === "launchApp" ? { ...a, path: p } : { ...a, program: p });
                      }}
                    >
                      {t("auto.choose")}
                    </Button>
                  </>
                )}
                {a.type === "launchGame" && <GameSelect value={a.gameId || null} onChange={(v) => setAct(i, { ...a, gameId: v ?? 0 })} games={games} allowAny={false} />}
                {a.type === "closeApp" && <ProcessInput value={a.name} onChange={(v) => setAct(i, { ...a, name: v })} processes={processes} />}
                {a.type === "powerPlan" && (
                  <Select
                    value={a.guid}
                    onChange={(e) => {
                      const p = plans.find((x) => x.guid === e.target.value);
                      setAct(i, { ...a, guid: p?.guid ?? "", name: p?.name ?? "" });
                    }}
                    className="w-60"
                  >
                    <option value="">{plans.length ? t("auto.choosePlan") : t("auto.noPlans")}</option>
                    {plans.map((p) => (
                      <option key={p.guid} value={p.guid}>
                        {p.name}
                        {p.active ? ` (${t("auto.active")})` : ""}
                      </option>
                    ))}
                  </Select>
                )}
                {a.type === "guardianScan" && (
                  <>
                    <Select value={a.appId ?? ""} onChange={(e) => setAct(i, { ...a, appId: e.target.value ? Number(e.target.value) : null })} className="w-56">
                      <option value="">{t("auto.allApps")}</option>
                      {apps.map((x) => (
                        <option key={x.id} value={x.id}>
                          {x.name}
                        </option>
                      ))}
                    </Select>
                    <label className="flex items-center gap-2 text-xs text-fg-2">
                      <Toggle label={t("auto.deepScan")} checked={a.deep} onChange={(v) => setAct(i, { ...a, deep: v })} />
                      {t("auto.deepScan")}
                    </label>
                  </>
                )}
                {a.type === "openFolder" && (
                  <>
                    <TextInput readOnly value={a.path} placeholder={t("auto.noFolder")} className="min-w-48 flex-1 font-mono text-xs" />
                    <Button
                      size="sm"
                      icon={<FolderOpen className="size-4" />}
                      onClick={async () => {
                        const p = await pickFolder();
                        if (p) setAct(i, { ...a, path: p });
                      }}
                    >
                      {t("auto.choose")}
                    </Button>
                  </>
                )}
                {body.actions.length > 1 && (
                  <IconBtn label={t("common.remove")} onClick={() => setBody((b) => ({ ...b, actions: b.actions.filter((_, j) => j !== i) }))}>
                    <X className="size-4" />
                  </IconBtn>
                )}
              </div>
              {a.type === "notify" && (
                <div className="flex flex-wrap gap-2 pl-1">
                  <TextInput value={a.title} onChange={(e) => setAct(i, { ...a, title: e.target.value })} placeholder={t("auto.notifyTitle")} maxLength={80} className="w-56" />
                  <TextInput value={a.body} onChange={(e) => setAct(i, { ...a, body: e.target.value })} placeholder={t("auto.notifyBody")} maxLength={300} className="min-w-60 flex-1" />
                </div>
              )}
              {(a.type === "launchApp" || a.type === "runCommand") && (
                <TextInput
                  value={a.args.join(" ")}
                  onChange={(e) => setAct(i, { ...a, args: e.target.value.split(" ").filter(Boolean) })}
                  placeholder={t("auto.args")}
                  className="w-full font-mono text-xs"
                />
              )}
              {a.type === "closeApp" && <p className="text-xs text-muted">{t("auto.closeHint")}</p>}
              {a.type === "runCommand" && <p className="text-xs text-muted">{t("auto.runHint")}</p>}
            </div>
          ))}
        </div>
        {body.actions.length < 10 && (
          <Button size="sm" variant="ghost" className="mt-2 -ml-2" icon={<Plus className="size-4" />} onClick={() => setBody((b) => ({ ...b, actions: [...b.actions, newAction("notify")] }))}>
            {t("auto.addAction")}
          </Button>
        )}
      </Block>

      {critical && (
        <label className="mt-4 flex items-start gap-3 rounded-xl border border-warning/40 bg-warning/10 p-4 text-sm">
          <input type="checkbox" className="mt-0.5 size-4 accent-[var(--gv-warning)]" checked={body.confirmedCritical} onChange={(e) => setBody((b) => ({ ...b, confirmedCritical: e.target.checked }))} />
          <span>
            <span className="flex items-center gap-1.5 font-semibold text-warning">
              <AlertTriangle className="size-4" />
              {t("auto.criticalTitle")}
            </span>
            <span className="mt-1 block text-fg-2">{t("auto.criticalText")}</span>
          </span>
        </label>
      )}
    </Modal>
  );
}

function TestDialog({ rule, onClose, onDone }: { rule: AutomationRule; onClose: () => void; onDone: () => void }) {
  const t = useT();
  const [result, setResult] = useState<Awaited<ReturnType<typeof api.automationTest>> | null>(null);
  const [busy, setBusy] = useState(false);
  const [confirm, setConfirm] = useState(false);

  useEffect(() => {
    api.automationTest(rule.id, false).then(setResult).catch(toast.error);
  }, [rule.id]);

  const runNow = async () => {
    setBusy(true);
    try {
      const r = await api.automationTest(rule.id, true);
      setResult(r);
      toast.success(t("auto.ranNow"));
      onDone();
    } catch (e) {
      toast.error(e);
    } finally {
      setBusy(false);
      setConfirm(false);
    }
  };

  return (
    <Modal open onClose={onClose} title={t("auto.testTitle", { name: rule.name })}>
      <p className="mb-4 text-sm text-fg-2">{t("auto.testText")}</p>
      {!result ? (
        <p className="text-sm text-muted">…</p>
      ) : (
        <div className="space-y-3 text-sm">
          <p className={cn("flex items-center gap-2 font-medium", result.conditionsMet ? "text-success" : "text-warning")}>
            {result.conditionsMet ? <CircleCheck className="size-4" /> : <AlertTriangle className="size-4" />}
            {result.conditionsMet ? t("auto.condOk") : t("auto.condNot", { cond: t(`auto.cond.${result.failedCondition}` as TKey) })}
          </p>
          {result.executed && <p className="font-mono text-xs text-fg-2">{result.message || "–"}</p>}
          <div className="flex justify-end gap-2 pt-2">
            <Button variant="ghost" onClick={onClose}>
              {t("common.close")}
            </Button>
            <Button variant="primary" icon={<Bell className="size-4" />} loading={busy} onClick={() => setConfirm(true)}>
              {t("auto.runNow")}
            </Button>
          </div>
        </div>
      )}
      <ConfirmDialog
        open={confirm}
        title={t("auto.runNow")}
        text={t(rule.critical ? "auto.runNowCritical" : "auto.runNowText", { name: rule.name })}
        confirmLabel={t("auto.runNow")}
        danger={rule.critical}
        busy={busy}
        onConfirm={() => void runNow()}
        onClose={() => setConfirm(false)}
      />
    </Modal>
  );
}
