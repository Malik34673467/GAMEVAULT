import { useCallback, useEffect, useState } from "react";
import { ExternalLink } from "lucide-react";
import { useT } from "../../i18n";
import { api, onEvent } from "../../lib/api";
import { cn } from "../../lib/format";
import { useSettings } from "../../stores/settings";
import { toast } from "../../stores/toast";
import type { DiscordStatus } from "../../types/api";
import { Button } from "../ui/Button";
import { TextInput, Toggle } from "../ui/Form";
import { Block, Row, Section } from "./parts";

const TONE: Record<DiscordStatus["state"], string> = {
  off: "bg-muted",
  noId: "bg-warning",
  badId: "bg-danger",
  ready: "bg-success",
  shown: "bg-success",
  closed: "bg-warning",
  refused: "bg-danger",
};

/** "Playing …" in Discord. */
export function DiscordSection() {
  const t = useT();
  const on = useSettings((s) => s.values.discordEnabled);
  const saved = useSettings((s) => s.values.discordAppId);
  const setSetting = useSettings((s) => s.set);
  const [id, setId] = useState(saved ?? "");
  const [status, setStatus] = useState<DiscordStatus | null>(null);
  const [busy, setBusy] = useState(false);
  useEffect(() => setId(saved ?? ""), [saved]);

  const load = useCallback(() => api.discordStatus().then(setStatus).catch(() => undefined), []);
  useEffect(() => {
    // The setting is taken over in the background a moment later.
    const timer = setTimeout(load, 500);
    const stop = onEvent<DiscordStatus>("gv://discord", setStatus);
    return () => {
      clearTimeout(timer);
      void stop.then((f) => f());
    };
  }, [load, on, saved]);

  const digits = id.replace(/\D/g, "");
  const wrong = digits.length > 0 && (digits.length < 17 || digits.length > 20);
  const save = () => {
    if (wrong || digits === (saved ?? "")) return setId(wrong ? id : digits);
    setSetting("discordAppId", digits || null).catch(toast.error);
  };
  const test = async () => {
    setBusy(true);
    try {
      setStatus(await api.discordTest());
    } catch (e) {
      toast.error(e);
    } finally {
      setBusy(false);
    }
  };

  return (
    <Section title={t("settings.discord.title")}>
      <Row label={t("settings.discord.enabled")} hint={t("settings.discord.enabledHint")}>
        <Toggle label={t("settings.discord.enabled")} checked={on} onChange={(v) => void setSetting("discordEnabled", v).catch(toast.error)} />
      </Row>
      {on && (
        <>
          <Block label={t("settings.discord.appId")} hint={t("settings.discord.appIdHint")}>
            <TextInput
              value={id}
              inputMode="numeric"
              maxLength={24}
              spellCheck={false}
              placeholder={t("settings.discord.appIdPlaceholder")}
              aria-label={t("settings.discord.appId")}
              onChange={(e) => setId(e.target.value)}
              onBlur={save}
              onKeyDown={(e) => e.key === "Enter" && (e.target as HTMLInputElement).blur()}
              className={cn("w-64 font-mono", wrong && "border-danger")}
            />
            {wrong && <p className="mt-1.5 text-xs text-danger">{t("settings.discord.appIdWrong")}</p>}
            {!saved && (
              <div className="mt-4 rounded-xl border border-line bg-bg-2 p-4">
                <p className="text-[13px] font-semibold">{t("settings.discord.howTitle")}</p>
                <ol className="mt-2 list-decimal space-y-1 pl-5 text-[13px] leading-relaxed text-fg-2">
                  <li>{t("settings.discord.how1")}</li>
                  <li>{t("settings.discord.how2")}</li>
                  <li>{t("settings.discord.how3")}</li>
                </ol>
                <p className="mt-2 text-xs text-muted">{t("settings.discord.howNote")}</p>
                <Button size="sm" className="mt-3" icon={<ExternalLink className="size-3.5" />} onClick={() => api.discordPortal().catch(toast.error)}>
                  {t("settings.discord.portal")}
                </Button>
              </div>
            )}
          </Block>
          {saved && status && (
            <Row label={t("settings.discord.status")}>
              <div className="flex items-center gap-3">
                <span className="flex items-center gap-2 text-[13px] text-fg-2">
                  <span className={cn("size-2 shrink-0 rounded-full", TONE[status.state])} />
                  {status.state === "ready" && status.user
                    ? t("settings.discord.connected", { user: status.user })
                    : t(`settings.discord.state.${status.state}`, { game: status.game ?? "" })}
                </span>
                <Button size="sm" loading={busy} onClick={() => void test()}>
                  {t("settings.discord.test")}
                </Button>
              </div>
            </Row>
          )}
        </>
      )}
    </Section>
  );
}
