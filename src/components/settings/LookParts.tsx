// Pickers for the look: font, app icon, background (picture or video) and season.

import { useEffect, useState } from "react";
import { Check, Film } from "lucide-react";
import { useT, type TKey } from "../../i18n";
import { api, fileUrl, hasBackend, pickFile } from "../../lib/api";
import { cn } from "../../lib/format";
import { APP_ICONS, logoUrl } from "../../lib/logo";
import { UI_FONTS } from "../../lib/look";
import { useSettings } from "../../stores/settings";
import { toast } from "../../stores/toast";
import type { Season } from "../../types/api";
import { isVideo } from "../layout/Backdrop";
import { Button } from "../ui/Button";
import { Select, Toggle } from "../ui/Form";
import { Block, Row, useSet } from "./parts";

export const PICTURE_TYPES = ["png", "jpg", "jpeg", "webp", "gif", "bmp"];
export const VIDEO_TYPES = ["mp4", "m4v", "webm"];

/** Every font is written in itself. */
export function FontBlock() {
  const t = useT();
  const font = useSettings((s) => s.values.uiFont);
  const set = useSet();
  return (
    <Block label={t("settings.look.font")} hint={t("settings.look.fontHint")} keywords="font schriftart typeface">
      <div role="radiogroup" aria-label={t("settings.look.font")} className="grid grid-cols-2 gap-2 sm:grid-cols-4">
        {UI_FONTS.map((f) => (
          <button
            key={f}
            type="button"
            role="radio"
            aria-checked={font === f}
            data-font={f}
            onClick={() => set("uiFont", f)}
            className={cn(
              "flex flex-col items-start rounded-xl border px-3.5 py-3 text-left transition-colors",
              font === f ? "border-accent bg-accent/12" : "border-line bg-bg-2 hover:border-line-strong",
            )}
          >
            <span className="text-[24px] leading-7 font-semibold">Aa1</span>
            <span className="mt-1 text-[13px] font-medium">{t(`settings.look.fonts.${f}`)}</span>
          </button>
        ))}
      </div>
    </Block>
  );
}

/** The vault logo in ten colours. */
export function IconBlock() {
  const t = useT();
  const icon = useSettings((s) => s.values.appIcon);
  const set = useSet();
  return (
    <Block label={t("settings.look.icon")} hint={t("settings.look.iconHint")} keywords="logo symbol taskleiste taskbar">
      <div role="radiogroup" aria-label={t("settings.look.icon")} className="flex flex-wrap gap-2.5">
        {APP_ICONS.map((i) => (
          <button
            key={i}
            type="button"
            role="radio"
            aria-checked={icon === i}
            aria-label={t(`settings.look.icons.${i}`)}
            title={t(`settings.look.icons.${i}`)}
            onClick={() => set("appIcon", i)}
            className={cn("relative rounded-2xl p-1 transition-transform duration-150 hover:scale-105", icon === i && "ring-2 ring-accent")}
          >
            <img src={logoUrl(i)} alt="" className="size-13 rounded-xl" draggable={false} />
            {icon === i && (
              <span className="absolute -right-1 -bottom-1 flex size-5 items-center justify-center rounded-full bg-accent text-accent-fg">
                <Check className="size-3" strokeWidth={3} />
              </span>
            )}
          </button>
        ))}
      </div>
    </Block>
  );
}

/** Loads the first picture of a video. False: the window cannot play it. */
function playable(url: string): Promise<boolean> {
  return new Promise((done) => {
    const v = document.createElement("video");
    const end = (ok: boolean) => {
      v.removeAttribute("src");
      v.load();
      done(ok);
    };
    v.muted = true;
    v.preload = "auto";
    v.onloadeddata = () => end(v.videoWidth > 0);
    v.onerror = () => end(false);
    v.src = url;
    setTimeout(() => done(true), 8000); // a slow drive is no reason to say no
  });
}

export function BackgroundRows() {
  const t = useT();
  const values = useSettings((s) => s.values);
  const set = useSet();
  const [busy, setBusy] = useState(false);
  const video = isVideo(values.uiBackground);
  const use = async (path: string | null) => {
    setBusy(true);
    try {
      const stored = await api.appearanceSetBackground(path);
      const url = fileUrl(stored);
      if (hasBackend && url && isVideo(stored) && !(await playable(url))) {
        await api.appearanceSetBackground(null);
        toast.warning(t("settings.look.videoUnplayable"));
      }
      await useSettings.getState().load();
    } catch (e) {
      toast.error(e);
    } finally {
      setBusy(false);
    }
  };
  return (
    <>
      <Row label={t("settings.look.background")} hint={t("settings.look.backgroundHint")}>
        <div className="flex items-center gap-2">
          {values.uiBackground && <Preview path={values.uiBackground} />}
          <Button
            size="sm"
            loading={busy}
            onClick={async () => {
              const f = await pickFile(t("settings.look.imagesAndVideos"), [...PICTURE_TYPES, ...VIDEO_TYPES]);
              if (f) await use(f);
            }}
          >
            {values.uiBackground ? t("settings.look.backgroundOther") : t("settings.look.backgroundPickBoth")}
          </Button>
          {values.uiBackground && (
            <Button size="sm" variant="ghost" disabled={busy} onClick={() => void use(null)}>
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
          <Row label={video ? t("settings.look.blurVideo") : t("settings.look.blur")} hint={video ? t("settings.look.videoHint") : undefined}>
            <Toggle label={t("settings.look.blur")} checked={values.uiBackgroundBlur} onChange={(v) => set("uiBackgroundBlur", v)} />
          </Row>
        </>
      )}
    </>
  );
}

function Preview({ path }: { path: string }) {
  const url = fileUrl(path);
  if (!url) return null;
  if (!isVideo(path)) return <span className="h-8 w-14 rounded border border-line bg-cover bg-center" style={{ backgroundImage: `url("${url.replace(/"/g, "%22")}")` }} />;
  return (
    <span className="relative h-8 w-14 overflow-hidden rounded border border-line">
      <video src={url} muted preload="metadata" className="size-full object-cover" />
      <Film className="absolute right-0.5 bottom-0.5 size-3 text-white drop-shadow" />
    </span>
  );
}

const SEASONS: Season[] = ["auto", "winter", "newyear", "halloween", "off"];

export function SeasonRow() {
  const t = useT();
  const season = useSettings((s) => s.values.season);
  const set = useSet();
  return (
    <Row label={t("settings.look.season")} hint={t("settings.look.seasonHint")}>
      <Select value={season} onChange={(e) => set("season", e.target.value as Season)} className="w-52">
        {SEASONS.map((s) => (
          <option key={s} value={s}>
            {t(`settings.look.seasons.${s}` as TKey)}
          </option>
        ))}
      </Select>
    </Row>
  );
}

/** Own loading tips. */
export function OwnTips() {
  const t = useT();
  const tips = useSettings((s) => s.values.ownTips);
  const set = useSet();
  const [text, setText] = useState("");
  useEffect(() => setText(""), [tips.length]);
  const add = () => {
    const v = text.trim().replace(/\s+/g, " ");
    if (!v || tips.includes(v)) return setText("");
    set("ownTips", [...tips, v]);
  };
  return (
    <div>
      {tips.length > 0 && (
        <ul className="mb-3 space-y-1.5">
          {tips.map((tip) => (
            <li key={tip} className="flex items-center justify-between gap-3 rounded-lg border border-line bg-bg-2 py-1.5 pr-1.5 pl-3 text-[13px]">
              <span className="min-w-0 break-words">{tip}</span>
              <Button size="sm" variant="ghost" onClick={() => set("ownTips", tips.filter((x) => x !== tip))}>
                {t("common.remove")}
              </Button>
            </li>
          ))}
        </ul>
      )}
      <form
        className="flex gap-2"
        onSubmit={(e) => {
          e.preventDefault();
          add();
        }}
      >
        <input
          value={text}
          onChange={(e) => setText(e.target.value)}
          maxLength={140}
          disabled={tips.length >= 50}
          placeholder={t("settings.effects.ownTipPlaceholder")}
          aria-label={t("settings.effects.ownTips")}
          className="h-9 min-w-0 flex-1 rounded-lg border border-line bg-bg-2 px-3 text-sm placeholder:text-muted focus:border-accent focus:outline-none"
        />
        <Button type="submit" disabled={!text.trim() || tips.length >= 50}>
          {t("common.add")}
        </Button>
      </form>
    </div>
  );
}
