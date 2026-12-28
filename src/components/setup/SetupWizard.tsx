import { useEffect, useState, type ReactNode } from "react";
import { ArrowLeft, ArrowRight, Check, FolderPlus, History, Monitor, Moon, Sun, X } from "lucide-react";
import { useT, type TKey } from "../../i18n";
import { api, pickFolder } from "../../lib/api";
import { cn } from "../../lib/format";
import { useLogo } from "../../lib/logo";
import { useNav } from "../../stores/nav";
import { useSettings } from "../../stores/settings";
import { toast } from "../../stores/toast";
import type { IntegrationsInfo, Language, PlatformId, Theme } from "../../types/api";
import { ImportPanel } from "../games/ImportGames";
import { PlatformBadge } from "../games/PlatformBadge";
import { BackupList, useBackups } from "../insights/Backups";
import { Button } from "../ui/Button";

const STEPS = ["welcome", "sources", "libraries", "appearance", "import", "done"] as const;
type Step = (typeof STEPS)[number];
const ACCENTS = ["#8B6CFF", "#5B8CFF", "#2EC4B6", "#3ECF8E", "#F5B547", "#FF7A59", "#F2555A", "#E86BD0"];
const SOURCES: PlatformId[] = ["steam", "epic", "ubisoft", "ea", "gog", "xbox", "battlenet"];

/** First-launch setup. Skippable at any time; everything can be changed later. */
export function SetupWizard() {
  const t = useT();
  const logo = useLogo();
  const values = useSettings((s) => s.values);
  const setSetting = useSettings((s) => s.set);
  const [step, setStep] = useState<Step>("welcome");
  const [info, setInfo] = useState<IntegrationsInfo | null>(null);
  const index = STEPS.indexOf(step);
  const { overview, reload } = useBackups();
  const backups = overview?.backups.filter((b) => !b.tooNew && (b.gameCount ?? 0) > 0) ?? [];
  const enabled = (p: PlatformId) => !values.disabledPlatforms.includes(p) && (p !== "steam" || values.steamEnabled);
  const toggle = (p: PlatformId, on: boolean) => {
    if (p === "steam") set("steamEnabled", on);
    set("disabledPlatforms", on ? values.disabledPlatforms.filter((x) => x !== p) : [...values.disabledPlatforms.filter((x) => x !== p), p]);
  };
  const anySource = SOURCES.some(enabled);

  useEffect(() => {
    api.integrationsInfo().then(setInfo).catch(() => setInfo(null));
  }, []);

  const finish = () => {
    setSetting("setupCompleted", true).catch(toast.error);
    useNav.getState().navigate("home");
  };
  const go = (delta: number) => {
    let next = STEPS[Math.min(Math.max(index + delta, 0), STEPS.length - 1)]!;
    // Without Steam there are no libraries to configure; without sources nothing to import.
    if (next === "libraries" && !enabled("steam")) next = STEPS[STEPS.indexOf(next) + delta]!;
    if (next === "import" && !anySource) next = STEPS[STEPS.indexOf(next) + delta]!;
    setStep(next);
  };
  const set = <K extends Parameters<typeof setSetting>[0]>(k: K, v: Parameters<typeof setSetting>[1]) =>
    setSetting(k, v as never).catch(toast.error);

  return (
    <div className="gv-fade-in fixed inset-0 z-[80] flex bg-bg text-fg" data-tauri-drag-region>
      <div className="pointer-events-none absolute -top-40 -left-40 size-[620px] rounded-full bg-accent/15 blur-[140px]" />
      {/* Step rail */}
      <aside className="relative flex w-72 shrink-0 flex-col border-r border-line bg-sidebar/80 px-7 py-9">
        <div className="flex items-center gap-3">
          <img src={logo} alt="" className="size-10 rounded-xl" />
          <div>
            <div className="text-[15px] font-bold tracking-[0.14em]">GAMEVAULT</div>
            <div className="text-[9px] tracking-[0.12em] text-muted">{t("app.tagline")}</div>
          </div>
        </div>
        <ol className="mt-12 space-y-1">
          {STEPS.filter((s) => (s !== "libraries" || enabled("steam")) && (s !== "import" || anySource)).map((s) => {
            const i = STEPS.indexOf(s);
            return (
              <li
                key={s}
                className={cn(
                  "flex items-center gap-3 rounded-lg px-3 py-2.5 text-sm",
                  s === step ? "bg-accent/14 font-medium text-fg" : i < index ? "text-fg-2" : "text-muted",
                )}
              >
                <span
                  className={cn(
                    "flex size-6 items-center justify-center rounded-full border text-[11px]",
                    i < index ? "border-accent bg-accent text-accent-fg" : s === step ? "border-accent text-accent" : "border-line",
                  )}
                >
                  {i < index ? <Check className="size-3.5" /> : i + 1}
                </span>
                {t(`wizard.steps.${s}` as TKey)}
              </li>
            );
          })}
        </ol>
        <button type="button" onClick={finish} className="mt-auto inline-flex items-center gap-2 text-[13px] text-muted hover:text-fg">
          <X className="size-4" /> {t("wizard.skip")}
        </button>
      </aside>

      {/* Content */}
      <main className="relative flex min-w-0 flex-1 flex-col overflow-y-auto px-14 py-14">
        <div key={step} className="gv-page mx-auto w-full max-w-2xl flex-1">
          {step === "welcome" && (
            <>
              <Hero title={t("wizard.welcomeTitle")} text={t("wizard.welcomeText")}>
                <img src={logo} alt="" className="mb-8 size-24 rounded-3xl shadow-gv" />
              </Hero>
              {overview && backups.length > 0 && (
                <div className="rounded-xl border border-accent/40 bg-accent/8 p-5">
                  <p className="flex items-center gap-2 text-sm font-semibold">
                    <History className="size-4 text-accent" /> {t("wizard.restoreTitle")}
                  </p>
                  <p className="mt-1 mb-4 text-xs leading-relaxed text-fg-2">{t("wizard.restoreText")}</p>
                  <BackupList overview={{ ...overview, backups }} onChanged={reload} compact />
                </div>
              )}
            </>
          )}

          {step === "sources" && (
            <>
              <Hero title={t("wizard.sourcesTitle")} text={t("wizard.sourcesHint")} />
              <div className="grid grid-cols-2 gap-3">
                {SOURCES.map((p) => (
                  <label
                    key={p}
                    className={cn(
                      "flex cursor-pointer items-center gap-3 rounded-xl border px-4 py-3.5",
                      enabled(p) ? "border-accent/40 bg-accent/8" : "border-line text-fg-2",
                    )}
                  >
                    <input type="checkbox" checked={enabled(p)} onChange={(e) => toggle(p, e.target.checked)} className="size-4.5 accent-[var(--gv-accent)]" />
                    <PlatformBadge platform={p} />
                    <span className="flex-1 text-sm font-medium">{t(`platforms.${p}` as TKey)}</span>
                  </label>
                ))}
              </div>
              <label className="mt-5 flex cursor-pointer items-start gap-3 rounded-xl border border-line px-4 py-3.5">
                <input
                  type="checkbox"
                  checked={values.onlineMetadata}
                  onChange={(e) => set("onlineMetadata", e.target.checked)}
                  className="mt-0.5 size-4.5 accent-[var(--gv-accent)]"
                />
                <span className="text-sm">
                  <span className="font-medium">{t("settings.onlineMetadata")}</span>
                  <span className="mt-0.5 block text-xs text-muted">{t("settings.onlineMetadataHint")}</span>
                </span>
              </label>
            </>
          )}

          {step === "libraries" && (
            <>
              <Hero title={t("wizard.librariesTitle")} text={t("wizard.librariesHint")} />
              <div
                className={cn(
                  "rounded-xl border px-5 py-4 text-sm",
                  info?.steamRoot ? "border-success/30 bg-success/8 text-fg" : "border-warning/30 bg-warning/10 text-warning",
                )}
              >
                {info?.steamRoot ? t("wizard.steamFound", { path: info.steamRoot }) : t("wizard.steamMissing")}
              </div>
              <ul className="mt-3 space-y-2">
                {values.steamExtraLibraries.map((p) => (
                  <li key={p} className="flex items-center gap-3 rounded-lg border border-line px-4 py-2.5 text-[13px]">
                    <span className="flex-1 truncate font-mono text-xs">{p}</span>
                    <button
                      type="button"
                      aria-label={t("common.remove")}
                      onClick={() => set("steamExtraLibraries", values.steamExtraLibraries.filter((x) => x !== p))}
                      className="text-muted hover:text-fg"
                    >
                      <X className="size-4" />
                    </button>
                  </li>
                ))}
              </ul>
              <Button
                className="mt-4"
                icon={<FolderPlus className="size-4" />}
                onClick={async () => {
                  const dir = await pickFolder();
                  if (dir && !values.steamExtraLibraries.includes(dir)) set("steamExtraLibraries", [...values.steamExtraLibraries, dir]);
                }}
              >
                {t("wizard.addLibrary")}
              </Button>
            </>
          )}

          {step === "appearance" && (
            <>
              <Hero title={t("wizard.appearanceTitle")} />
              <div className="grid grid-cols-3 gap-3">
                {(
                  [
                    ["dark", <Moon key="d" />],
                    ["light", <Sun key="l" />],
                    ["system", <Monitor key="s" />],
                  ] as Array<[Theme, ReactNode]>
                ).map(([v, icon]) => (
                  <button
                    key={v}
                    type="button"
                    onClick={() => set("theme", v)}
                    className={cn(
                      "flex flex-col items-center gap-2 rounded-xl border px-4 py-5 text-sm [&>svg]:size-5",
                      values.theme === v ? "border-accent bg-accent/10 text-fg" : "border-line text-fg-2 hover:border-line-strong",
                    )}
                  >
                    {icon}
                    {t(`settings.themes.${v}`)}
                  </button>
                ))}
              </div>
              <p className="mt-7 mb-3 text-[13px] font-medium text-fg-2">{t("settings.accent")}</p>
              <div className="flex gap-2.5">
                {ACCENTS.map((c) => (
                  <button
                    key={c}
                    type="button"
                    aria-label={c}
                    onClick={() => set("accentColor", c)}
                    className="flex size-9 items-center justify-center rounded-full transition-transform hover:scale-110"
                    style={{ background: c, boxShadow: values.accentColor.toUpperCase() === c ? `0 0 0 2px var(--gv-bg), 0 0 0 4px ${c}` : undefined }}
                  >
                    {values.accentColor.toUpperCase() === c && <Check className="size-4 text-white" />}
                  </button>
                ))}
              </div>
              <p className="mt-7 mb-3 text-[13px] font-medium text-fg-2">{t("settings.language")}</p>
              <div className="flex gap-2.5">
                {(["de", "en"] as Language[]).map((l) => (
                  <button
                    key={l}
                    type="button"
                    onClick={() => set("language", l)}
                    className={cn(
                      "rounded-lg border px-4 py-2 text-sm",
                      values.language === l ? "border-accent bg-accent/10" : "border-line text-fg-2 hover:border-line-strong",
                    )}
                  >
                    {l === "de" ? "Deutsch" : "English"}
                  </button>
                ))}
              </div>
            </>
          )}

          {step === "import" && (
            <>
              <Hero title={t("wizard.importTitle")} />
              <ImportPanel onImported={() => setStep("done")} listHeight="max-h-[40vh]" />
            </>
          )}

          {step === "done" && (
            <Hero title={t("wizard.doneTitle")} text={t("wizard.doneText")}>
              <div className="mb-8 flex size-20 items-center justify-center rounded-3xl bg-success/15 text-success">
                <Check className="size-10" />
              </div>
            </Hero>
          )}
        </div>

        <div className="mx-auto mt-10 flex w-full max-w-2xl items-center justify-between">
          {index > 0 && step !== "done" ? (
            <Button variant="ghost" icon={<ArrowLeft className="size-4" />} onClick={() => go(-1)}>
              {t("wizard.back")}
            </Button>
          ) : (
            <span />
          )}
          {step === "done" ? (
            <Button variant="primary" size="lg" onClick={finish}>
              {t("wizard.openDashboard")}
            </Button>
          ) : (
            <Button variant="primary" size="lg" onClick={() => go(1)}>
              {step === "welcome" ? t("wizard.start") : t("wizard.next")} <ArrowRight className="size-4.5" />
            </Button>
          )}
        </div>
      </main>
    </div>
  );
}

function Hero({ title, text, children }: { title: string; text?: string; children?: ReactNode }) {
  return (
    <div className="mb-8">
      {children}
      <h1 className="text-[32px] leading-tight font-bold tracking-tight">{title}</h1>
      {text && <p className="mt-3 max-w-xl text-[15px] leading-relaxed text-fg-2">{text}</p>}
    </div>
  );
}
