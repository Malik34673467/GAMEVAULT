// Settings: categories on the left, a search across everything, and the
// options of the chosen category on the right.

import { createContext, useContext, useEffect, useMemo, useState, type ReactNode } from "react";
import {
  Archive,
  Bell,
  Check,
  ClipboardCopy,
  Cpu,
  Download,
  FolderOpen,
  FolderPlus,
  Gamepad2,
  Keyboard,
  KeyRound,
  LibraryBig,
  Palette,
  Plug,
  RefreshCw,
  RotateCcw,
  Search,
  ShieldCheck,
  SlidersHorizontal,
  X,
} from "lucide-react";
import { useLanguage, useT, type TKey } from "../i18n";
import { api, fileUrl, hasBackend, pickFile, pickFolder } from "../lib/api";
import { UI_COLORS, UI_IMAGE_SLOTS } from "../lib/look";
import { errorMessage } from "../lib/errors";
import { cn, formatRelative } from "../lib/format";
import { DEFAULT_SETTINGS, useSettings } from "../stores/settings";
import { toast } from "../stores/toast";
import { useNav } from "../stores/nav";
import type { AppInfo, CardSize, IntegrationsInfo, Language, LibraryView, PlatformId, SettingKey, Settings, Theme } from "../types/api";
import { PlatformBadge } from "../components/games/PlatformBadge";
import { BackupSettings } from "../components/insights/Backups";
import { openDialog } from "../stores/dialogs";
import { useUpdate } from "../stores/update";
import { Button } from "../components/ui/Button";
import { Segmented, Select, TextInput, Toggle } from "../components/ui/Form";
import { ConfirmDialog } from "../components/ui/Modal";

const ACCENTS = ["#8B6CFF", "#5B8CFF", "#2EC4B6", "#3ECF8E", "#F5B547", "#FF7A59", "#F2555A", "#E86BD0"];

type CategoryId = "general" | "appearance" | "library" | "gaming" | "platforms" | "notifications" | "backups" | "pc" | "updates" | "privacy";

const CATEGORIES: Array<{ id: CategoryId; icon: ReactNode }> = [
  { id: "general", icon: <SlidersHorizontal /> },
  { id: "appearance", icon: <Palette /> },
  { id: "library", icon: <LibraryBig /> },
  { id: "gaming", icon: <Gamepad2 /> },
  { id: "platforms", icon: <Plug /> },
  { id: "notifications", icon: <Bell /> },
  { id: "backups", icon: <Archive /> },
  { id: "pc", icon: <Cpu /> },
  { id: "updates", icon: <Download /> },
  { id: "privacy", icon: <ShieldCheck /> },
];

/** The search text; rows that do not match it hide themselves. */
const SearchCtx = createContext<{ query: string; all: boolean }>({ query: "", all: true });

function matches(q: string, ...texts: Array<string | undefined>) {
  const needle = q.trim().toLowerCase();
  return !needle || texts.some((t) => t?.toLowerCase().includes(needle));
}

function Section({ title, children, hint }: { title: string; hint?: string; children: ReactNode }) {
  return (
    // Hidden automatically when the search leaves no row in it.
    <section className="rounded-xl border border-line bg-card [&:not(:has([data-row]))]:hidden">
      <div className="border-b border-line px-6 py-4">
        <h2 className="text-[15px] font-semibold">{title}</h2>
        {hint && <p className="mt-0.5 text-xs text-muted">{hint}</p>}
      </div>
      <div className="divide-y divide-line/70 px-6">{children}</div>
    </section>
  );
}

function Row({ label, hint, children }: { label: string; hint?: string; children: ReactNode }) {
  const { query, all } = useContext(SearchCtx);
  if (!all && !matches(query, label, hint)) return null;
  return (
    <div data-row className="flex items-center justify-between gap-8 py-4">
      <div className="min-w-0">
        <p className="text-sm font-medium">{label}</p>
        {hint && <p className="mt-0.5 text-xs leading-relaxed text-muted">{hint}</p>}
      </div>
      <div className="shrink-0">{children}</div>
    </div>
  );
}

/** A row whose control sits below the text (lists, inputs). */
function Block({ label, hint, children, keywords }: { label: string; hint?: string; children: ReactNode; keywords?: string }) {
  const { query, all } = useContext(SearchCtx);
  if (!all && !matches(query, label, hint, keywords)) return null;
  return (
    <div data-row className="py-4">
      <p className="text-sm font-medium">{label}</p>
      {hint && <p className="mt-0.5 text-xs leading-relaxed text-muted">{hint}</p>}
      <div className="mt-3">{children}</div>
    </div>
  );
}

/** Plain text that only shows when no search is active. */
function Note({ children, className }: { children: ReactNode; className?: string }) {
  const { query } = useContext(SearchCtx);
  if (query.trim()) return null;
  return (
    <div data-row className={cn("py-4 text-xs leading-relaxed text-muted", className)}>
      {children}
    </div>
  );
}

function useSet() {
  const setSetting = useSettings((s) => s.set);
  return <K extends SettingKey>(key: K, value: Settings[K]) => {
    setSetting(key, value).catch(toast.error);
  };
}

export function SettingsPage() {
  const t = useT();
  const [cat, setCat] = useState<CategoryId>("general");
  const [query, setQuery] = useState("");
  const [info, setInfo] = useState<AppInfo | null>(null);

  useEffect(() => {
    api.appInfo().then(setInfo).catch(toast.error);
  }, []);

  const searching = query.trim().length > 0;
  const shown = searching ? CATEGORIES : CATEGORIES.filter((c) => c.id === cat);

  return (
    <div className="mx-auto grid max-w-6xl grid-cols-1 gap-8 pb-12 md:grid-cols-[230px_1fr]">
      <aside className="md:sticky md:top-0 md:self-start">
        <h1 className="mb-4 text-[26px] font-bold tracking-tight">{t("settings.title")}</h1>
        <div className="relative mb-3">
          <Search className="pointer-events-none absolute top-1/2 left-3 size-4 -translate-y-1/2 text-muted" />
          <input
            value={query}
            onChange={(e) => setQuery(e.target.value)}
            placeholder={t("settings.search")}
            aria-label={t("settings.search")}
            className="h-9 w-full rounded-lg border border-line bg-bg-2 pr-8 pl-9 text-sm placeholder:text-muted focus:border-accent focus:outline-none"
          />
          {searching && (
            <button type="button" aria-label={t("search.clear")} onClick={() => setQuery("")} className="absolute top-1/2 right-2 -translate-y-1/2 text-muted hover:text-fg">
              <X className="size-4" />
            </button>
          )}
        </div>
        <nav className="flex gap-1 overflow-x-auto md:flex-col" aria-label={t("settings.title")}>
          {CATEGORIES.map((c) => (
            <button
              key={c.id}
              type="button"
              onClick={() => {
                setCat(c.id);
                setQuery("");
              }}
              aria-current={!searching && cat === c.id ? "page" : undefined}
              className={cn(
                "flex h-9 shrink-0 items-center gap-2.5 rounded-lg px-3 text-left text-sm font-medium transition-colors [&>svg]:size-4",
                !searching && cat === c.id ? "bg-accent/14 text-fg [&>svg]:text-accent" : "text-fg-2 hover:bg-elevated/70 hover:text-fg",
              )}
            >
              {c.icon}
              {t(`settings.cat.${c.id}` as TKey)}
            </button>
          ))}
        </nav>
      </aside>

      <div className="min-w-0 space-y-6">
        {shown.map((c) => (
          <CategoryView key={c.id} id={c.id} query={query} info={info} />
        ))}
        {searching && <p className="py-6 text-center text-sm text-muted">{t("settings.searchEnd")}</p>}
      </div>
    </div>
  );
}

function CategoryView({ id, query, info }: { id: CategoryId; query: string; info: AppInfo | null }) {
  const t = useT();
  const title = t(`settings.cat.${id}` as TKey);
  const desc = t(`settings.catHint.${id}` as TKey);
  // A search for the category name shows the whole category.
  const all = !query.trim() || matches(query, title, desc);
  return (
    <SearchCtx.Provider value={{ query, all }}>
      <div className="space-y-6 [&:not(:has([data-row]))]:hidden">
        <header>
          <h2 className="flex items-center gap-2 text-[20px] font-bold tracking-tight">{title}</h2>
          <p className="mt-0.5 text-sm text-fg-2">{desc}</p>
        </header>
        {id === "general" && <GeneralCategory />}
        {id === "appearance" && <AppearanceCategory />}
        {id === "library" && <LibraryCategory />}
        {id === "gaming" && <GamingCategory />}
        {id === "platforms" && (
          <>
            <IntegrationsSection />
            <SteamAccountSection />
            <Section title={t("settings.epicCheck")}>
              <Row label={t("settings.epicCheck")} hint={t("settings.epicCheckHint")}>
                <EpicCheck />
              </Row>
            </Section>
          </>
        )}
        {id === "notifications" && <NotificationsSection />}
        {id === "backups" && <BackupSection />}
        {id === "pc" && <PcCategory />}
        {id === "updates" && <UpdatesSection version={info?.version ?? null} />}
        {id === "privacy" && <PrivacyCategory info={info} />}
      </div>
    </SearchCtx.Provider>
  );
}

// ----- Categories --------------------------------------------------------------

function GeneralCategory() {
  const t = useT();
  const values = useSettings((s) => s.values);
  const setSetting = useSettings((s) => s.set);
  const set = useSet();
  const [name, setName] = useState(values.profileName);

  const saveName = () => {
    const trimmed = name.trim();
    if (!trimmed || trimmed === values.profileName) {
      setName(values.profileName);
      return;
    }
    setSetting("profileName", trimmed)
      .then(() => toast.success(t("settings.saved")))
      .catch((e) => {
        setName(values.profileName);
        toast.error(e);
      });
  };

  return (
    <>
      <Section title={t("settings.profile")}>
        <Row label={t("settings.profileName")} hint={t("settings.profileHint")}>
          <TextInput
            value={name}
            maxLength={32}
            onChange={(e) => setName(e.target.value)}
            onBlur={saveName}
            onKeyDown={(e) => e.key === "Enter" && (e.target as HTMLInputElement).blur()}
            className="w-56"
          />
        </Row>
        <Row label={t("settings.language")} hint={t("settings.languageHint")}>
          <Select value={values.language ?? "de"} onChange={(e) => set("language", e.target.value as Language)} className="w-44">
            <option value="de">Deutsch</option>
            <option value="en">English</option>
          </Select>
        </Row>
        <Row label={t("settings.startPage")} hint={t("settings.startPageHint")}>
          <Segmented<Settings["startPage"]>
            label={t("settings.startPage")}
            value={values.startPage}
            onChange={(v) => set("startPage", v)}
            options={[
              { value: "home", label: t("settings.startPages.home") },
              { value: "library", label: t("settings.startPages.library") },
              { value: "last", label: t("settings.startPages.last") },
            ]}
          />
        </Row>
      </Section>
      <Section title={t("settings.desktop")}>
        <Row label={t("settings.closeToTray")} hint={t("settings.closeToTrayHint")}>
          <Toggle label={t("settings.closeToTray")} checked={values.closeToTray} onChange={(v) => set("closeToTray", v)} />
        </Row>
        <Row label={t("settings.startWithWindows")} hint={t("settings.startWithWindowsHint")}>
          <Toggle label={t("settings.startWithWindows")} checked={values.startWithWindows} onChange={(v) => set("startWithWindows", v)} />
        </Row>
        <Row label={t("settings.startMinimized")} hint={t("settings.startMinimizedHint")}>
          <Toggle label={t("settings.startMinimized")} checked={values.startMinimized} disabled={!values.startWithWindows} onChange={(v) => set("startMinimized", v)} />
        </Row>
        <Row label={t("settings.shortcut")} hint={t("settings.shortcutHint")}>
          <ShortcutInput value={values.globalShortcut} onChange={(v) => set("globalShortcut", v)} />
        </Row>
        <Row label={t("settings.quitNow")} hint={t("settings.quitNowHint")}>
          <Button size="sm" disabled={!hasBackend} onClick={() => api.appQuit().catch(toast.error)}>
            {t("settings.quitNow")}
          </Button>
        </Row>
      </Section>
      <Section title={t("settings.demoSection")}>
        <Row label={t("settings.demo")} hint={t("settings.demoHint")}>
          <Toggle label={t("settings.demo")} checked={values.demoMode} onChange={(v) => set("demoMode", v)} />
        </Row>
      </Section>
    </>
  );
}

function AppearanceCategory() {
  const t = useT();
  const values = useSettings((s) => s.values);
  const set = useSet();
  const customAccent = !ACCENTS.includes(values.accentColor.toUpperCase());
  return (
    <>
      <Section title={t("settings.appearance")}>
        <Row label={t("settings.theme")}>
          <Segmented<Theme>
            label={t("settings.theme")}
            value={values.theme}
            onChange={(v) => set("theme", v)}
            options={(["dark", "light", "amoled", "system"] as Theme[]).map((v) => ({ value: v, label: t(`settings.themes.${v}`) }))}
          />
        </Row>
        <Row label={t("settings.accent")}>
          <div className="flex items-center gap-2">
            {ACCENTS.map((c) => (
              <button
                key={c}
                type="button"
                aria-label={c}
                title={c}
                onClick={() => set("accentColor", c)}
                className="flex size-7 items-center justify-center rounded-full ring-offset-2 ring-offset-card transition-transform hover:scale-110"
                style={{ background: c, boxShadow: values.accentColor.toUpperCase() === c ? `0 0 0 2px var(--gv-card), 0 0 0 4px ${c}` : undefined }}
              >
                {values.accentColor.toUpperCase() === c && <Check className="size-3.5 text-white" />}
              </button>
            ))}
            <label
              title={t("settings.customAccent")}
              className={cn("relative flex size-7 cursor-pointer items-center justify-center overflow-hidden rounded-full border border-line-strong", customAccent && "ring-2 ring-accent ring-offset-2 ring-offset-card")}
              style={{ background: "conic-gradient(red, yellow, lime, aqua, blue, magenta, red)" }}
            >
              <input type="color" aria-label={t("settings.customAccent")} value={values.accentColor} onChange={(e) => set("accentColor", e.target.value.toUpperCase())} className="absolute inset-0 cursor-pointer opacity-0" />
            </label>
          </div>
        </Row>
        <Row label={t("settings.uiScale")} hint={t("settings.uiScaleHint")}>
          <Select value={values.uiScale} onChange={(e) => set("uiScale", Number(e.target.value))} className="w-32">
            {[80, 90, 100, 110, 125, 150].map((n) => (
              <option key={n} value={n}>
                {n} %
              </option>
            ))}
          </Select>
        </Row>
        <Row label={t("settings.density")} hint={t("settings.densityHint")}>
          <Segmented<"comfortable" | "compact">
            label={t("settings.density")}
            value={values.uiDensity}
            onChange={(v) => set("uiDensity", v)}
            options={[
              { value: "comfortable", label: t("settings.densities.comfortable") },
              { value: "compact", label: t("settings.densities.compact") },
            ]}
          />
        </Row>
        <Row label={t("settings.look.corners")}>
          <Segmented<"sharp" | "round" | "pill">
            label={t("settings.look.corners")}
            value={values.uiCorners}
            onChange={(v) => set("uiCorners", v)}
            options={(["sharp", "round", "pill"] as const).map((v) => ({ value: v, label: t(`settings.look.cornersOpt.${v}`) }))}
          />
        </Row>
        <Row label={t("settings.look.tint")} hint={t("settings.look.tintHint")}>
          <Toggle label={t("settings.look.tint")} checked={values.uiTint} onChange={(v) => set("uiTint", v)} />
        </Row>
        <Row label={t("settings.look.glass")} hint={t("settings.look.glassHint")}>
          <Toggle label={t("settings.look.glass")} checked={values.uiGlass} onChange={(v) => set("uiGlass", v)} />
        </Row>
        <Row label={t("settings.look.background")} hint={t("settings.look.backgroundHint")}>
          <div className="flex items-center gap-2">
            <Button
              size="sm"
              onClick={async () => {
                const f = await pickFile(t("settings.look.images"), ["png", "jpg", "jpeg", "webp", "gif", "bmp"]);
                if (!f) return;
                try {
                  await api.appearanceSetBackground(f);
                  await useSettings.getState().load();
                } catch (e) {
                  toast.error(e);
                }
              }}
            >
              {values.uiBackground ? t("settings.look.backgroundChange") : t("settings.look.backgroundPick")}
            </Button>
            {values.uiBackground && (
              <Button
                size="sm"
                variant="ghost"
                onClick={() =>
                  api
                    .appearanceSetBackground(null)
                    .then(() => useSettings.getState().load())
                    .catch(toast.error)
                }
              >
                {t("common.remove")}
              </Button>
            )}
          </div>
        </Row>
        {values.uiBackground && (
          <>
            <Row label={t("settings.look.dim")}>
              <input
                type="range"
                min={0}
                max={90}
                step={5}
                aria-label={t("settings.look.dim")}
                value={values.uiBackgroundDim}
                onChange={(e) => set("uiBackgroundDim", Number(e.target.value))}
                className="w-48 accent-[var(--gv-accent)]"
              />
            </Row>
            <Row label={t("settings.look.blur")}>
              <Toggle label={t("settings.look.blur")} checked={values.uiBackgroundBlur} onChange={(v) => set("uiBackgroundBlur", v)} />
            </Row>
          </>
        )}
        <Row label={t("settings.reducedMotion")} hint={t("settings.reducedMotionHint")}>
          <Toggle label={t("settings.reducedMotion")} checked={values.reducedMotion} onChange={(v) => set("reducedMotion", v)} />
        </Row>
        <Row label={t("settings.sidebarCollapsed")}>
          <Toggle label={t("settings.sidebarCollapsed")} checked={values.sidebarCollapsed} onChange={(v) => set("sidebarCollapsed", v)} />
        </Row>
      </Section>
      <Section title={t("settings.look.colorsTitle")} hint={t("settings.look.colorsHint")}>
        <div data-row className="grid grid-cols-1 gap-2 py-4 sm:grid-cols-2">
          {UI_COLORS.map((c) => {
            const own = values.uiColors?.[c.key];
            const shown = own ?? cssColor(c.vars[0]);
            return (
              <div key={c.key} className="flex items-center gap-3 rounded-lg border border-line bg-bg-2 px-3 py-2">
                <label className="relative size-7 shrink-0 cursor-pointer overflow-hidden rounded-md border border-line-strong" style={{ background: shown }}>
                  <input
                    type="color"
                    aria-label={t(`settings.look.color.${c.key}`)}
                    value={toHex(shown)}
                    onChange={(e) => set("uiColors", { ...values.uiColors, [c.key]: e.target.value.toUpperCase() })}
                    className="absolute inset-0 cursor-pointer opacity-0"
                  />
                </label>
                <span className="min-w-0 flex-1 truncate text-[13px]">{t(`settings.look.color.${c.key}`)}</span>
                {own && (
                  <button
                    type="button"
                    className="text-[11px] text-muted hover:text-fg"
                    onClick={() => {
                      const next = { ...values.uiColors };
                      delete next[c.key];
                      set("uiColors", next);
                    }}
                  >
                    {t("settings.look.resetOne")}
                  </button>
                )}
              </div>
            );
          })}
        </div>
        {Object.keys(values.uiColors ?? {}).length > 0 && (
          <div className="py-3">
            <Button size="sm" variant="ghost" onClick={() => set("uiColors", {})}>
              {t("settings.look.resetColors")}
            </Button>
          </div>
        )}
      </Section>
      <Section title={t("settings.look.imagesTitle")} hint={t("settings.look.imagesHint")}>
        {UI_IMAGE_SLOTS.map((slot) => {
          const path = values.uiImages?.[slot];
          const url = fileUrl(path ?? null);
          return (
            <Row key={slot} label={t(`settings.look.slot.${slot}`)}>
              <div className="flex items-center gap-2">
                {url && <span className="h-8 w-14 rounded border border-line bg-cover bg-center" style={{ backgroundImage: `url("${url}")` }} />}
                <Button
                  size="sm"
                  onClick={async () => {
                    const f = await pickFile(t("settings.look.images"), ["png", "jpg", "jpeg", "webp", "gif", "bmp"]);
                    if (!f) return;
                    try {
                      await api.appearanceSetImage(slot, f);
                      await useSettings.getState().load();
                    } catch (e) {
                      toast.error(e);
                    }
                  }}
                >
                  {path ? t("settings.look.backgroundChange") : t("settings.look.backgroundPick")}
                </Button>
                {path && (
                  <Button size="sm" variant="ghost" onClick={() => api.appearanceSetImage(slot, null).then(() => useSettings.getState().load()).catch(toast.error)}>
                    {t("common.remove")}
                  </Button>
                )}
              </div>
            </Row>
          );
        })}
        {Object.keys(values.uiImages ?? {}).length > 0 && (
          <Row label={t("settings.look.imageDim")}>
            <input
              type="range"
              min={0}
              max={90}
              step={5}
              aria-label={t("settings.look.imageDim")}
              value={values.uiImageDim}
              onChange={(e) => set("uiImageDim", Number(e.target.value))}
              className="w-48 accent-[var(--gv-accent)]"
            />
          </Row>
        )}
      </Section>
    </>
  );
}

/** Current value of a theme colour (for the colour pickers). */
function cssColor(name: string): string {
  return getComputedStyle(document.documentElement).getPropertyValue(name).trim() || "#000000";
}

/** <input type=color> only takes #rrggbb. */
function toHex(c: string): string {
  if (/^#[0-9a-f]{6}$/i.test(c)) return c;
  if (/^#[0-9a-f]{3}$/i.test(c)) return "#" + c.slice(1).split("").map((x) => x + x).join("");
  const m = c.match(/rgba?\((\d+)[ ,]+(\d+)[ ,]+(\d+)/);
  if (m) return "#" + [m[1], m[2], m[3]].map((x) => Number(x).toString(16).padStart(2, "0")).join("");
  return "#000000";
}

function LibraryCategory() {
  const t = useT();
  const values = useSettings((s) => s.values);
  const set = useSet();
  return (
    <Section title={t("settings.library")}>
      <Row label={t("settings.defaultView")}>
        <Segmented<LibraryView>
          label={t("settings.defaultView")}
          value={values.libraryView}
          onChange={(v) => set("libraryView", v)}
          options={[
            { value: "grid", label: t("library.gridView") },
            { value: "list", label: t("library.listView") },
          ]}
        />
      </Row>
      <Row label={t("settings.cardSize")}>
        <Segmented<CardSize>
          label={t("settings.cardSize")}
          value={values.cardSize}
          onChange={(v) => set("cardSize", v)}
          options={(["small", "medium", "large"] as CardSize[]).map((v) => ({ value: v, label: t(`library.sizes.${v}`) }))}
        />
      </Row>
      <Row label={t("settings.showPlaytime")}>
        <Toggle label={t("settings.showPlaytime")} checked={values.showPlaytimeOnCards} onChange={(v) => set("showPlaytimeOnCards", v)} />
      </Row>
      <Row label={t("settings.showStatus")}>
        <Toggle label={t("settings.showStatus")} checked={values.showStatusOnCards} onChange={(v) => set("showStatusOnCards", v)} />
      </Row>
      <Row label={t("settings.showPlatform")}>
        <Toggle label={t("settings.showPlatform")} checked={values.showPlatformOnCards} onChange={(v) => set("showPlatformOnCards", v)} />
      </Row>
    </Section>
  );
}

function GamingCategory() {
  const t = useT();
  const values = useSettings((s) => s.values);
  const set = useSet();
  const [input, setInput] = useState("");
  const add = () => {
    const v = input.trim();
    setInput("");
    if (!v || values.processExclusions.some((x) => x.toLowerCase() === v.toLowerCase())) return;
    set("processExclusions", [...values.processExclusions, v]);
  };
  return (
    <>
      <Section title={t("settings.whilePlaying")}>
        <Row label={t("settings.minimizeOnLaunch")} hint={t("settings.minimizeOnLaunchHint")}>
          <Toggle label={t("settings.minimizeOnLaunch")} checked={values.minimizeOnLaunch} onChange={(v) => set("minimizeOnLaunch", v)} />
        </Row>
        <Row label={t("settings.quietWhileGaming")} hint={t("settings.quietWhileGamingHint")}>
          <Toggle label={t("settings.quietWhileGaming")} checked={values.quietWhileGaming} onChange={(v) => set("quietWhileGaming", v)} />
        </Row>
        <Row label={t("settings.playReminder")} hint={t("settings.playReminderHint")}>
          <Select value={values.playReminderMinutes} onChange={(e) => set("playReminderMinutes", Number(e.target.value))} className="w-40">
            <option value={0}>{t("settings.off")}</option>
            {[60, 90, 120, 180, 240].map((m) => (
              <option key={m} value={m}>
                {m < 120 ? t("settings.minutesN", { n: m }) : t("settings.hoursN", { n: m / 60 })}
              </option>
            ))}
          </Select>
        </Row>
      </Section>
      <Section title={t("settings.tracking")}>
        <Row label={t("settings.trackingEnabled")} hint={t("settings.trackingHint")}>
          <Toggle label={t("settings.trackingEnabled")} checked={values.trackingEnabled} onChange={(v) => set("trackingEnabled", v)} />
        </Row>
        <Block label={t("settings.exclusions")} hint={t("settings.exclusionsHint")}>
          <div className="flex flex-wrap items-center gap-1.5">
            <ChipList mono items={values.processExclusions} onRemove={(p) => set("processExclusions", values.processExclusions.filter((x) => x !== p))} />
            <input
              value={input}
              onChange={(e) => setInput(e.target.value)}
              onKeyDown={(e) => e.key === "Enter" && add()}
              onBlur={add}
              maxLength={100}
              spellCheck={false}
              placeholder={t("settings.addExclusion")}
              className="h-7 w-40 rounded-lg border border-dashed border-line bg-transparent px-2.5 font-mono text-xs placeholder:font-sans placeholder:text-muted focus:border-accent focus:outline-none"
            />
          </div>
        </Block>
      </Section>
    </>
  );
}

function PcCategory() {
  const t = useT();
  const values = useSettings((s) => s.values);
  const set = useSet();
  const navigate = useNav((s) => s.navigate);
  const [remoteBusy, setRemoteBusy] = useState(false);
  const [dlFolder, setDlFolder] = useState("");
  useEffect(() => {
    api.downloadsFolder().then(setDlFolder).catch(() => undefined);
  }, [values.downloadDir]);
  const setRemote = async (on: boolean) => {
    setRemoteBusy(true);
    try {
      await api.remoteSetEnabled(on);
      await useSettings.getState().load();
    } catch (e) {
      toast.error(e);
    } finally {
      setRemoteBusy(false);
    }
  };
  const setPort = async (port: number) => {
    await set("remotePort", port);
    // A running server moves to the new port.
    if (values.remoteEnabled) {
      await api.remoteSetEnabled(false).catch(() => undefined);
      await setRemote(true);
    }
  };
  const open = (page: "hardware" | "storage" | "guardian" | "automation" | "downloads" | "remote") => (
    <Button size="sm" variant="ghost" onClick={() => navigate(page)}>
      {t("settings.openPage")}
    </Button>
  );
  return (
    <>
      <Section title={t("nav.hardware")}>
        <Row label={t("hw.interval")} hint={t("settings.hwIntervalHint")}>
          <Select value={values.hwIntervalSec} onChange={(e) => set("hwIntervalSec", Number(e.target.value))} className="w-32">
            {[1, 2, 5, 10].map((s) => (
              <option key={s} value={s}>
                {t("hw.everySec", { n: s })}
              </option>
            ))}
          </Select>
        </Row>
        <Row label={t("settings.tempAlert")} hint={t("settings.tempAlertHint")}>
          <div className="flex items-center gap-2">
            <Select value={values.tempLimitC} onChange={(e) => set("tempLimitC", Number(e.target.value))} className="w-28" disabled={!values.tempAlert}>
              {[70, 75, 80, 85, 90, 95].map((c) => (
                <option key={c} value={c}>
                  {c} °C
                </option>
              ))}
            </Select>
            <Toggle label={t("settings.tempAlert")} checked={values.tempAlert} onChange={(v) => set("tempAlert", v)} />
          </div>
        </Row>
        <Row label={t("hw.historyRecord")} hint={t("hw.historyHint")}>
          <Toggle label={t("hw.historyRecord")} checked={values.hwHistory} onChange={(v) => set("hwHistory", v)} />
        </Row>
        <Row label={t("hw.retention")}>
          <Select value={values.hwRetentionDays} onChange={(e) => set("hwRetentionDays", Number(e.target.value))} className="w-32" disabled={!values.hwHistory}>
            {[3, 7, 14, 30, 90].map((d) => (
              <option key={d} value={d}>
                {t("hw.days", { n: d })}
              </option>
            ))}
          </Select>
        </Row>
        <Row label={t("settings.hardwarePage")}>{open("hardware")}</Row>
      </Section>
      <Section title={t("nav.storage")}>
        <Row label={t("storage.alerts")} hint={t("storage.alertsHint")}>
          <Toggle label={t("storage.alerts")} checked={values.storageAlerts} onChange={(v) => set("storageAlerts", v)} />
        </Row>
        <Row label={t("storage.minFree")}>
          <div className="flex items-center gap-2 text-sm">
            <Select value={values.storageMinFreeGb} onChange={(e) => set("storageMinFreeGb", Number(e.target.value))} className="w-28" disabled={!values.storageAlerts}>
              {[5, 10, 20, 50, 100, 200].map((n) => (
                <option key={n} value={n}>
                  {n} GB
                </option>
              ))}
            </Select>
            <span className="text-muted">{t("storage.minFreePct")}</span>
            <Select value={values.storageMinFreePct} onChange={(e) => set("storageMinFreePct", Number(e.target.value))} className="w-24" disabled={!values.storageAlerts}>
              {[5, 10, 15, 20, 25].map((n) => (
                <option key={n} value={n}>
                  {n} %
                </option>
              ))}
            </Select>
          </div>
        </Row>
        <Row label={t("settings.storagePage")}>{open("storage")}</Row>
      </Section>
      <Section title={t("nav.guardian")}>
        <Row label={t("settings.guardianAuto")} hint={t("settings.guardianAutoHint")}>
          <Select value={values.guardianAutoScan} onChange={(e) => set("guardianAutoScan", e.target.value as Settings["guardianAutoScan"])} className="w-40">
            <option value="off">{t("settings.off")}</option>
            <option value="daily">{t("settings.daily")}</option>
            <option value="weekly">{t("settings.weekly")}</option>
          </Select>
        </Row>
        <Row label={t("settings.guardianPage")}>{open("guardian")}</Row>
      </Section>
      <Section title={t("nav.automation")}>
        <Row label={t("settings.automationEnabled")} hint={t("settings.automationEnabledHint")}>
          <Toggle label={t("settings.automationEnabled")} checked={values.automationEnabled} onChange={(v) => set("automationEnabled", v)} />
        </Row>
        <Row label={t("settings.automationPage")}>{open("automation")}</Row>
      </Section>
      <Section title={t("nav.downloads")}>
        <Row label={t("downloads.folder")} hint={dlFolder}>
          <div className="flex gap-2">
            {values.downloadDir && (
              <Button size="sm" variant="ghost" onClick={() => set("downloadDir", null)}>
                {t("common.reset")}
              </Button>
            )}
            <Button
              size="sm"
              disabled={!hasBackend}
              onClick={async () => {
                const dir = await pickFolder();
                if (dir) await set("downloadDir", dir);
              }}
            >
              {t("common.browse")}
            </Button>
          </div>
        </Row>
        <Row label={t("settings.downloadParallel")} hint={t("settings.downloadParallelHint")}>
          <Select value={values.downloadParallel} onChange={(e) => set("downloadParallel", Number(e.target.value))} className="w-24">
            {[1, 2, 3, 4, 5].map((n) => (
              <option key={n} value={n}>
                {n}
              </option>
            ))}
          </Select>
        </Row>
        <Row label={t("settings.downloadLimit")} hint={t("settings.downloadLimitHint")}>
          <Select value={values.downloadLimitKbps} onChange={(e) => set("downloadLimitKbps", Number(e.target.value))} className="w-36">
            {[0, 1024, 2560, 5120, 10240, 25600, 51200].map((n) => (
              <option key={n} value={n}>
                {n === 0 ? t("downloads.unlimited") : `${(n / 1024).toFixed(n % 1024 ? 1 : 0)} MB/s`}
              </option>
            ))}
          </Select>
        </Row>
        <Row label={t("settings.downloadsPage")}>{open("downloads")}</Row>
      </Section>
      <Section title={t("nav.remote")}>
        <Row label={t("remote.enable")} hint={t("settings.remoteHint")}>
          <Toggle label={t("remote.enable")} checked={values.remoteEnabled} disabled={remoteBusy || !hasBackend} onChange={(v) => void setRemote(v)} />
        </Row>
        <Row label={t("settings.remotePort")} hint={t("settings.remotePortHint")}>
          <Select value={values.remotePort} onChange={(e) => void setPort(Number(e.target.value))} className="w-32" disabled={remoteBusy}>
            {[47820, 47830, 47840, 48820, 52820].map((n) => (
              <option key={n} value={n}>
                {n}
              </option>
            ))}
          </Select>
        </Row>
        <Row label={t("settings.mirrorAutoOpen")} hint={t("settings.mirrorAutoOpenHint")}>
          <Toggle label={t("settings.mirrorAutoOpen")} checked={values.mirrorAutoOpen} onChange={(v) => set("mirrorAutoOpen", v)} />
        </Row>
        <Row label={t("settings.remotePage")}>{open("remote")}</Row>
      </Section>
    </>
  );
}

function PrivacyCategory({ info }: { info: AppInfo | null }) {
  const t = useT();
  const values = useSettings((s) => s.values);
  const set = useSet();
  const [confirmReset, setConfirmReset] = useState(false);
  const [busy, setBusy] = useState(false);

  /** Resets everything that is a preference – not the profile, language or setup state. */
  const resetAll = async () => {
    setBusy(true);
    const keep: SettingKey[] = ["language", "profileName", "setupCompleted", "lastPage", "steamUserId", "trayHintShown", "searchHistory", "featuredGameId"];
    try {
      for (const k of Object.keys(DEFAULT_SETTINGS) as SettingKey[]) {
        if (!keep.includes(k)) await useSettings.getState().reset(k);
      }
      toast.success(t("settings.resetDone"));
    } catch (e) {
      toast.error(e);
    } finally {
      setBusy(false);
      setConfirmReset(false);
    }
  };

  return (
    <>
      <Section title={t("settings.data")}>
        <Note className="flex items-start gap-3 text-[13px] text-fg-2">
          <ShieldCheck className="mt-0.5 size-4 shrink-0 text-success" />
          {t("settings.privacy")}
        </Note>
        <Row label={t("settings.dataDir")} hint={info?.dataDir}>
          <Button size="sm" icon={<FolderOpen className="size-4" />} disabled={!hasBackend} onClick={() => api.openAppFolder("data").catch(toast.error)}>
            {t("settings.openFolder")}
          </Button>
        </Row>
        <Row label={t("settings.logDir")} hint={info?.logDir}>
          <Button size="sm" icon={<FolderOpen className="size-4" />} disabled={!hasBackend} onClick={() => api.openAppFolder("logs").catch(toast.error)}>
            {t("settings.openFolder")}
          </Button>
        </Row>
        <Row label={t("settings.version")}>
          <span className="font-mono text-[13px] text-fg-2">{info ? `${info.version} · ${t("settings.schema")} v${info.schemaVersion ?? "?"}` : "…"}</span>
        </Row>
        <Row label={t("settings.diagnostics")} hint={t("settings.diagnosticsHint")}>
          <Button size="sm" icon={<ClipboardCopy className="size-4" />} onClick={() => void copyDiagnostics(info, values).then(() => toast.success(t("settings.diagnosticsCopied")))}>
            {t("settings.diagnosticsCopy")}
          </Button>
        </Row>
      </Section>
      <Section title={t("settings.resetSection")}>
        <Row label={t("settings.rerunSetup")} hint={t("settings.rerunSetupHint")}>
          <Button size="sm" icon={<RotateCcw className="size-4" />} onClick={() => set("setupCompleted", false)}>
            {t("settings.rerunSetup")}
          </Button>
        </Row>
        <Row label={t("settings.resetAll")} hint={t("settings.resetAllHint")}>
          <Button size="sm" variant="danger" icon={<RotateCcw className="size-4" />} onClick={() => setConfirmReset(true)}>
            {t("settings.resetAll")}
          </Button>
        </Row>
      </Section>
      <ConfirmDialog
        open={confirmReset}
        title={t("settings.resetAll")}
        text={t("settings.resetAllConfirm")}
        confirmLabel={t("settings.resetAll")}
        danger
        busy={busy}
        onConfirm={() => void resetAll()}
        onClose={() => setConfirmReset(false)}
      />
    </>
  );
}

// ----- Shared pieces -------------------------------------------------------------

function ChipList(props: { items: string[]; onRemove: (v: string) => void; mono?: boolean }) {
  const t = useT();
  return (
    <>
      {props.items.map((p) => (
        <span key={p} className={cn("inline-flex max-w-full items-center gap-1 rounded-lg border border-line bg-elevated py-0.5 pr-1 pl-2.5 text-xs", props.mono && "font-mono")}>
          <span className="truncate">{p}</span>
          <button type="button" aria-label={`${t("common.remove")}: ${p}`} onClick={() => props.onRemove(p)} className="rounded p-0.5 text-muted hover:text-fg">
            <X className="size-3" />
          </button>
        </span>
      ))}
    </>
  );
}

const SCANNABLE: PlatformId[] = ["steam", "epic", "ubisoft", "ea", "gog", "xbox", "battlenet"];

function IntegrationsSection() {
  const t = useT();
  const lang = useLanguage();
  const values = useSettings((s) => s.values);
  const setSetting = useSettings((s) => s.set);
  const [info, setInfo] = useState<IntegrationsInfo | null>(null);
  const { query, all } = useContext(SearchCtx);

  useEffect(() => {
    api.integrationsInfo().then(setInfo).catch(() => setInfo(null));
  }, []);

  const enabled = (p: PlatformId) => !values.disabledPlatforms.includes(p) && (p !== "steam" || values.steamEnabled);
  const toggle = (p: PlatformId, on: boolean) => {
    if (p === "steam" && on && !values.steamEnabled) void setSetting("steamEnabled", true).catch(toast.error);
    const next = on ? values.disabledPlatforms.filter((x) => x !== p) : [...values.disabledPlatforms.filter((x) => x !== p), p];
    setSetting("disabledPlatforms", next).catch(toast.error);
  };

  return (
    <Section title={t("settings.integrations")} hint={t("settings.integrationsHint")}>
      <Row label={t("settings.scanNow")} hint={t("settings.scanNowHint")}>
        <Button size="sm" icon={<RefreshCw className="size-4" />} onClick={() => openDialog({ kind: "import" })}>
          {t("settings.scanNow")}
        </Button>
      </Row>
      {SCANNABLE.filter((p) => all || matches(query, t(`platforms.${p}` as TKey), "launcher plattform platform")).map((p) => {
        const state = info?.states.find((s) => s.platformId === p);
        const caps = info?.adapters.find((a) => a.platformId === p)?.capabilities;
        const status = state?.status;
        return (
          <div key={p} data-row className="py-3.5">
            <div className="flex items-center justify-between gap-6">
              <div className="flex min-w-0 items-center gap-3">
                <PlatformBadge platform={p} />
                <div className="min-w-0">
                  <p className="text-sm font-semibold">{t(`platforms.${p}` as TKey)}</p>
                  <p className="mt-0.5 truncate text-xs text-muted">
                    {status ? t(`settings.platformStatus.${status}` as TKey) : t("settings.notScanned")}
                    {state?.lastScanAt ? ` · ${t("settings.lastScan")}: ${formatRelative(state.lastScanAt, lang)}` : ""} · {t("settings.gamesInLibrary", { n: state?.gameCount ?? 0 })}
                  </p>
                </div>
              </div>
              <Toggle label={t(`platforms.${p}` as TKey)} checked={enabled(p)} onChange={(v) => toggle(p, v)} />
            </div>
            {caps && (
              <div className="mt-2 ml-15 flex flex-wrap gap-1">
                {(Object.keys(caps) as Array<keyof typeof caps>).map((k) => (
                  <span key={k} className={cn("rounded-md border px-1.5 py-px text-[10.5px]", caps[k] ? "border-success/30 bg-success/10 text-success" : "border-line text-muted line-through")}>
                    {t(`settings.cap.${k}` as TKey)}
                  </span>
                ))}
              </div>
            )}
          </div>
        );
      })}
      <Block label={t("settings.extraLibraries")} hint={t("settings.extraLibrariesHint")}>
        <div className="flex flex-wrap items-center gap-1.5">
          <ChipList mono items={values.steamExtraLibraries} onRemove={(p) => setSetting("steamExtraLibraries", values.steamExtraLibraries.filter((x) => x !== p)).catch(toast.error)} />
          <Button
            size="sm"
            variant="ghost"
            icon={<FolderPlus className="size-4" />}
            onClick={async () => {
              const dir = await pickFolder();
              if (dir && !values.steamExtraLibraries.includes(dir)) setSetting("steamExtraLibraries", [...values.steamExtraLibraries, dir]).catch(toast.error);
            }}
          >
            {t("settings.addFolder")}
          </Button>
        </div>
      </Block>
      <Note>{t("settings.platformLimits")}</Note>
    </Section>
  );
}

function SteamAccountSection() {
  const t = useT();
  const values = useSettings((s) => s.values);
  const setSetting = useSettings((s) => s.set);
  const [info, setInfo] = useState<IntegrationsInfo | null>(null);
  const [key, setKey] = useState("");
  const [saving, setSaving] = useState(false);

  const reload = () => api.integrationsInfo().then(setInfo).catch(() => setInfo(null));
  useEffect(() => {
    void reload();
  }, []);

  const saveKey = async (value: string | null) => {
    setSaving(true);
    try {
      await api.steamSetApiKey(value);
      setKey("");
      toast.success(value ? t("settings.keySaved") : t("settings.keyRemoved"));
      await reload();
      if (value) void api.enrichStart();
    } catch (e) {
      toast.error(e);
    } finally {
      setSaving(false);
    }
  };

  return (
    <Section title={t("settings.steamAccount")}>
      <Row label={t("settings.onlineMetadata")} hint={t("settings.onlineMetadataHint")}>
        <Toggle
          label={t("settings.onlineMetadata")}
          checked={values.onlineMetadata}
          onChange={(v) =>
            setSetting("onlineMetadata", v)
              .then(() => {
                if (v) void api.enrichStart();
              })
              .catch(toast.error)
          }
        />
      </Row>
      <Row label={t("settings.steamUser")} hint={info?.steamUsers.length ? t("settings.steamUserHint") : t("settings.noSteamUser")}>
        {info && info.steamUsers.length > 1 ? (
          <Select value={values.steamUserId ?? info.steamUser?.steamId64 ?? ""} onChange={(e) => setSetting("steamUserId", e.target.value || null).catch(toast.error)} className="w-56">
            {info.steamUsers.map((u) => (
              <option key={u.steamId64} value={u.steamId64}>
                {u.personaName || u.steamId64}
              </option>
            ))}
          </Select>
        ) : (
          <span className="text-sm text-fg-2">{info?.steamUser?.personaName ?? "—"}</span>
        )}
      </Row>
      <Block label={t("settings.apiKey")} hint={t("settings.apiKeyHint")} keywords="api key schlüssel">
        {info?.steamApiKeySet && (
          <p className="mb-2 inline-flex items-center gap-1.5 text-xs text-success">
            <KeyRound className="size-3.5" /> {t("settings.keyStored")}
          </p>
        )}
        <div className="flex items-center gap-2">
          <TextInput
            type="password"
            autoComplete="off"
            spellCheck={false}
            value={key}
            onChange={(e) => setKey(e.target.value)}
            placeholder={info?.steamApiKeySet ? t("settings.apiKeyReplace") : t("settings.apiKeyPlaceholder")}
            className="flex-1 font-mono"
          />
          <Button size="sm" variant="primary" loading={saving} disabled={!key.trim()} onClick={() => void saveKey(key.trim())}>
            {t("common.save")}
          </Button>
          {info?.steamApiKeySet && (
            <Button size="sm" variant="ghost" disabled={saving} onClick={() => void saveKey(null)}>
              {t("common.remove")}
            </Button>
          )}
        </div>
        <p className="mt-2 text-[11.5px] leading-relaxed text-muted">{t("settings.apiKeySteps")}</p>
      </Block>
      <Row label={t("settings.achievementsAutoSync")} hint={t("settings.achievementsAutoSyncHint")}>
        <Toggle label={t("settings.achievementsAutoSync")} checked={values.achievementsAutoSync} onChange={(v) => setSetting("achievementsAutoSync", v).catch(toast.error)} />
      </Row>
    </Section>
  );
}

function BackupSection() {
  const t = useT();
  const values = useSettings((s) => s.values);
  const set = useSet();
  return (
    <>
      <Section title={t("backups.title")}>
        <Row label={t("backups.auto")} hint={t("backups.autoHint")}>
          <Toggle label={t("backups.auto")} checked={values.backupAuto} onChange={(v) => set("backupAuto", v)} />
        </Row>
        <Row label={t("backups.keep")} hint={t("backups.keepHint")}>
          <Select value={values.backupKeep} onChange={(e) => set("backupKeep", Number(e.target.value))} className="w-28">
            {[5, 10, 20, 30].map((n) => (
              <option key={n} value={n}>
                {n}
              </option>
            ))}
          </Select>
        </Row>
        <Row label={t("backups.folder")} hint={values.backupDir ?? t("backups.defaultFolder")}>
          <div className="flex gap-2">
            <Button
              size="sm"
              icon={<FolderPlus className="size-4" />}
              onClick={async () => {
                const dir = await pickFolder();
                if (dir) set("backupDir", dir);
              }}
            >
              {t("backups.chooseFolder")}
            </Button>
            {values.backupDir && (
              <Button size="sm" variant="ghost" onClick={() => set("backupDir", null)}>
                {t("common.reset")}
              </Button>
            )}
          </div>
        </Row>
        <BackupSettingsRow />
      </Section>
      <Section title={t("settings.saveBackupsSection")}>
        <Row label={t("settings.saveBackupAuto")} hint={t("settings.saveBackupAutoHint")}>
          <Toggle label={t("settings.saveBackupAuto")} checked={values.saveBackupAuto} onChange={(v) => set("saveBackupAuto", v)} />
        </Row>
        <Row label={t("settings.saveBackupKeep")} hint={t("settings.saveBackupKeepHint")}>
          <Select value={values.saveBackupKeep} onChange={(e) => set("saveBackupKeep", Number(e.target.value))} className="w-28">
            {[3, 5, 10, 20, 50].map((n) => (
              <option key={n} value={n}>
                {n}
              </option>
            ))}
          </Select>
        </Row>
      </Section>
    </>
  );
}

/** The save-game backup options (shared component) as a searchable row. */
function BackupSettingsRow() {
  const t = useT();
  const { query, all } = useContext(SearchCtx);
  if (!all && !matches(query, t("backups.title"), t("backups.explain"))) return null;
  return (
    <div data-row>
      <BackupSettings />
    </div>
  );
}

function NotificationsSection() {
  const t = useT();
  const values = useSettings((s) => s.values);
  const set = useSet();
  const items: { key: "notifyAchievements" | "notifySessionEnd" | "notifyUpdates" | "notifyBackups" | "notifyGuardian" | "notifyDownloads" | "notifyCrash" | "tempAlert"; label: TKey }[] = [
    { key: "notifyAchievements", label: "settings.notify.achievements" },
    { key: "notifySessionEnd", label: "settings.notify.sessionEnd" },
    { key: "notifyUpdates", label: "settings.notify.updates" },
    { key: "notifyBackups", label: "settings.notify.backups" },
    { key: "notifyGuardian", label: "settings.notify.guardian" },
    { key: "notifyDownloads", label: "settings.notify.downloads" },
    { key: "notifyCrash", label: "settings.notify.crash" },
    { key: "tempAlert", label: "settings.notify.temp" },
  ];
  return (
    <Section title={t("settings.notifications")}>
      {items.map((i) => (
        <Row key={i.key} label={t(i.label)}>
          <Toggle label={t(i.label)} checked={values[i.key]} onChange={(v) => set(i.key, v)} />
        </Row>
      ))}
      <Row label={t("settings.quietWhileGaming")} hint={t("settings.quietWhileGamingHint")}>
        <Toggle label={t("settings.quietWhileGaming")} checked={values.quietWhileGaming} onChange={(v) => set("quietWhileGaming", v)} />
      </Row>
      <Row label={t("settings.notify.test")} hint={t("settings.notify.testHint")}>
        <Button size="sm" icon={<Bell className="size-4" />} disabled={!hasBackend} onClick={() => api.shellTestNotification().catch(toast.error)}>
          {t("settings.notify.testButton")}
        </Button>
      </Row>
      <Note>{t("settings.notify.automationNote")}</Note>
    </Section>
  );
}

function UpdatesSection({ version }: { version: string | null }) {
  const t = useT();
  const lang = useLanguage();
  const values = useSettings((s) => s.values);
  const set = useSet();
  const { status, available, checking, lastResult, error, installing, progress, check, install } = useUpdate();
  const configured = status?.configured ?? false;
  const percent = progress?.total ? Math.round((progress.downloaded / progress.total) * 100) : 0;
  return (
    <Section title={t("settings.updates")}>
      <Row label={t("settings.currentVersion")}>
        <span className="font-mono text-[13px] text-fg-2">{status?.currentVersion ?? version ?? "…"}</span>
      </Row>
      {!configured && <Note className="text-warning">{t("settings.notConfigured")}</Note>}
      <Row label={t("settings.autoUpdate")} hint={t("settings.autoUpdateHint")}>
        <Toggle label={t("settings.autoUpdate")} checked={values.autoUpdateCheck} onChange={(v) => set("autoUpdateCheck", v)} />
      </Row>
      <Row label={t("settings.autoInstall")} hint={t("settings.autoInstallHint")}>
        <Toggle label={t("settings.autoInstall")} checked={values.autoInstallUpdates} disabled={!values.autoUpdateCheck} onChange={(v) => set("autoInstallUpdates", v)} />
      </Row>
      <Row
        label={t("settings.checkNow")}
        hint={
          error
            ? errorMessage(error, lang)
            : installing
              ? percent > 0 && percent < 100
                ? t("update.downloading", { percent })
                : t("update.installing")
              : lastResult === "available" && available
                ? t("settings.updateAvailable", { version: available.version })
                : lastResult === "upToDate"
                  ? t("settings.upToDate")
                  : undefined
        }
      >
        {available && lastResult === "available" ? (
          <Button size="sm" variant="primary" icon={<Download className="size-4" />} loading={installing} onClick={() => void install()}>
            {t("update.install")}
          </Button>
        ) : (
          <Button size="sm" icon={<RefreshCw className="size-4" />} loading={checking} disabled={!configured} onClick={() => void check(false)}>
            {t("settings.checkNow")}
          </Button>
        )}
      </Row>
    </Section>
  );
}

/** Copies versions and non-personal settings – no keys, paths or game names. */
async function copyDiagnostics(info: AppInfo | null, values: Settings) {
  const safe = {
    version: info?.version,
    schema: info?.schemaVersion,
    language: values.language,
    theme: values.theme,
    tracking: values.trackingEnabled,
    onlineMetadata: values.onlineMetadata,
    disabledPlatforms: values.disabledPlatforms,
    closeToTray: values.closeToTray,
    startWithWindows: values.startWithWindows,
    autoUpdateCheck: values.autoUpdateCheck,
    autoInstallUpdates: values.autoInstallUpdates,
    automationEnabled: values.automationEnabled,
    guardianAutoScan: values.guardianAutoScan,
    userAgent: navigator.userAgent,
  };
  const integrations = await api.integrationsInfo().catch(() => null);
  const states = integrations?.states.map((s) => `${s.platformId}: ${s.status ?? "-"}`).join(", ");
  const text = `GAMEVAULT diagnostics\n${JSON.stringify(safe, null, 2)}\nplatforms: ${states ?? "?"}\n`;
  await navigator.clipboard.writeText(text);
}

/** Captures a key combination like Ctrl+Shift+G. */
function ShortcutInput({ value, onChange }: { value: string | null; onChange: (v: string | null) => void }) {
  const t = useT();
  const [recording, setRecording] = useState(false);
  return (
    <div className="flex items-center gap-2">
      <button
        type="button"
        onClick={() => setRecording(true)}
        onBlur={() => setRecording(false)}
        onKeyDown={(e) => {
          if (!recording) return;
          e.preventDefault();
          if (e.key === "Escape") return setRecording(false);
          const key = /^[a-z0-9]$/i.test(e.key) ? e.key.toUpperCase() : /^F([1-9]|1[0-2])$/.test(e.key) ? e.key : null;
          if (!key) return;
          const mods = [e.ctrlKey && "Ctrl", e.altKey && "Alt", e.shiftKey && "Shift", e.metaKey && "Super"].filter(Boolean) as string[];
          if (!mods.some((m) => m !== "Shift")) return;
          setRecording(false);
          onChange([...mods, key].join("+"));
        }}
        className={cn("inline-flex h-8 min-w-36 items-center justify-center gap-2 rounded-lg border px-3 font-mono text-[12.5px]", recording ? "border-accent bg-accent/10 text-accent-2" : "border-line bg-bg-2")}
      >
        <Keyboard className="size-3.5" />
        {recording ? t("settings.shortcutPress") : value ?? t("settings.shortcutOff")}
      </button>
      {value && (
        <Button size="sm" variant="ghost" onClick={() => onChange(null)}>
          {t("settings.shortcutDisable")}
        </Button>
      )}
    </div>
  );
}

/** Shows whether the Epic launcher's catalog cache was found and which games it covers. */
function EpicCheck() {
  const t = useT();
  const [r, setR] = useState<Awaited<ReturnType<typeof api.epicCatalogStatus>> | null>(null);
  const [busy, setBusy] = useState(false);
  const run = () => {
    setBusy(true);
    api
      .epicCatalogStatus()
      .then(setR)
      .catch(toast.error)
      .finally(() => setBusy(false));
  };
  const found = useMemo(() => r?.caches.filter((c) => c.exists) ?? [], [r]);
  if (!r) {
    return (
      <Button size="sm" loading={busy} disabled={!hasBackend} onClick={run}>
        {t("settings.epicCheckButton")}
      </Button>
    );
  }
  return (
    <div className="max-w-md text-right text-[12px] text-fg-2">
      <p>{found.length ? t("settings.epicCacheFound", { items: found.reduce((s, c) => s + c.items, 0) }) : t("settings.epicCacheMissing")}</p>
      <p>{t("settings.epicMatched", { matched: r.matched, total: r.epicGames })}</p>
      {r.unmatched.length > 0 && <p className="text-muted">{t("settings.epicUnmatched", { titles: r.unmatched.join(", ") })}</p>}
      {r.unmatched.length > 0 && r.similar.length > 0 && <p className="mt-1 text-muted">{t("settings.epicSimilar", { titles: r.similar.join(", ") })}</p>}
      <button type="button" className="mt-1 text-accent hover:underline" onClick={run}>
        {t("settings.epicCheckAgain")}
      </button>
    </div>
  );
}
