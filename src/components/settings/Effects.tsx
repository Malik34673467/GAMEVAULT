// Settings → Animations & tips: everything that moves or pops up can be switched off here.

import { CloudRain, Clapperboard, Lock, LockKeyholeOpen, Moon, Palette, Play, type LucideIcon } from "lucide-react";
import { useT } from "../../i18n";
import { cn } from "../../lib/format";
import { playIntro } from "../../stores/intro";
import { openSecret, SECRETS, type Secret } from "../../stores/secrets";
import { useSettings } from "../../stores/settings";
import { startTour } from "../../stores/tour";
import type { SettingKey, Settings } from "../../types/api";
import { Button } from "../ui/Button";
import { Toggle } from "../ui/Form";
import { OwnTips, SeasonRow } from "./LookParts";
import { Block, Note, Row, Section, useSet } from "./parts";

type Switch = { [K in SettingKey]: Settings[K] extends boolean ? K : never }[SettingKey];

export function EffectsCategory() {
  const t = useT();
  const values = useSettings((s) => s.values);
  const set = useSet();
  const toggle = (key: Switch, label: string, hint: string) => (
    <Row label={label} hint={hint}>
      <Toggle label={label} checked={values[key]} onChange={(v) => set(key, v)} />
    </Row>
  );
  return (
    <>
      <Section title={t("settings.effects.start")}>
        <Row label={t("settings.effects.intro")} hint={t("settings.effects.introHint")}>
          <div className="flex items-center gap-3">
            <Button size="sm" variant="ghost" icon={<Play className="size-3.5" />} disabled={values.reducedMotion} onClick={playIntro}>
              {t("settings.effects.introPlay")}
            </Button>
            <Toggle label={t("settings.effects.intro")} checked={values.introAnimation} onChange={(v) => set("introAnimation", v)} />
          </div>
        </Row>
        {toggle("launchAnimation", t("settings.effects.launch"), t("settings.effects.launchHint"))}
      </Section>
      <Section title={t("settings.effects.play")}>
        {toggle("sessionCredits", t("settings.effects.credits"), t("settings.effects.creditsHint"))}
        {toggle("milestones", t("settings.effects.milestones"), t("settings.effects.milestonesHint"))}
      </Section>
      <Section title={t("settings.look.season")}>
        <SeasonRow />
      </Section>
      <Section title={t("settings.effects.tips")}>
        {toggle("loadingTips", t("settings.effects.tipsOn"), t("settings.effects.tipsHint"))}
        {values.loadingTips && (
          <Block label={t("settings.effects.ownTips")} hint={t("settings.effects.ownTipsHint")}>
            <OwnTips />
          </Block>
        )}
      </Section>
      <Section title={t("settings.effects.discover")}>
        <Row label={t("settings.effects.tour")} hint={t("settings.effects.tourHint")}>
          <Button size="sm" icon={<Play className="size-3.5" />} onClick={startTour}>
            {t("settings.effects.tourStart")}
          </Button>
        </Row>
        <Secrets />
      </Section>
      <Section title={t("settings.effects.all")}>
        {toggle("reducedMotion", t("settings.reducedMotion"), t("settings.reducedMotionHint"))}
        {values.reducedMotion && <Note>{t("settings.effects.reducedNote")}</Note>}
      </Section>
    </>
  );
}

const SECRET_ICONS: Record<Secret, LucideIcon> = { cracker: LockKeyholeOpen, disco: Palette, credits: Clapperboard, rain: CloudRain, owl: Moon };

/** Only says how many there are. What was found can be opened again. */
function Secrets() {
  const t = useT();
  const found = useSettings((s) => s.values.secretsFound);
  const n = SECRETS.filter((s) => found.includes(s)).length;
  return (
    <Block label={t("settings.effects.secrets")} hint={t("settings.effects.secretsHint", { n, total: SECRETS.length })}>
      <ul className="flex flex-wrap gap-2">
        {SECRETS.map((id) => {
          const known = found.includes(id);
          const Icon = known ? SECRET_ICONS[id] : Lock;
          const look = cn("flex h-9 items-center gap-2 rounded-lg border px-3 text-[13px]", known ? "border-accent/35 bg-accent/10" : "border-dashed border-line text-muted");
          return (
            <li key={id}>
              {known && id !== "owl" ? (
                <button type="button" onClick={() => openSecret(id)} className={cn(look, "transition-colors hover:bg-accent/20")}>
                  <Icon className="size-4 text-accent" />
                  {t(`secrets.names.${id}`)}
                </button>
              ) : (
                <span className={look}>
                  <Icon className={cn("size-4", known && "text-accent")} />
                  {known ? t(`secrets.names.${id}`) : t("secrets.hidden")}
                </span>
              )}
            </li>
          );
        })}
      </ul>
    </Block>
  );
}
