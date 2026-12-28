import { useState } from "react";
import { CalendarClock, ClipboardCopy } from "lucide-react";
import { useT } from "../../i18n";
import { api } from "../../lib/api";
import { useSettings } from "../../stores/settings";
import { toast } from "../../stores/toast";
import type { RemoteStatus, Settings } from "../../types/api";
import { TextInput, Toggle } from "../ui/Form";

/** Things Remote does by itself: one clipboard for both, and fixed hours. */
export function RemoteAutomatic({ onChanged }: { onChanged: (s: RemoteStatus) => void }) {
  const t = useT();
  const v = useSettings((s) => s.values);
  const [from, setFrom] = useState(v.remoteFrom);
  const [to, setTo] = useState(v.remoteTo);

  const save = async <K extends "remoteClipSync" | "remoteScheduleOn" | "remoteFrom" | "remoteTo">(key: K, value: Settings[K]) => {
    try {
      await useSettings.getState().set(key, value);
      onChanged(await api.remoteRefresh());
    } catch (e) {
      toast.error(e);
    }
  };
  // While typing the field is empty for a moment: only whole times are saved.
  const time = (key: "remoteFrom" | "remoteTo", set: (s: string) => void) => (e: React.ChangeEvent<HTMLInputElement>) => {
    set(e.target.value);
    if (/^\d\d:\d\d$/.test(e.target.value)) void save(key, e.target.value);
  };

  return (
    <section className="grid grid-cols-1 gap-3 md:grid-cols-2">
      <div className="flex items-start gap-3 rounded-xl border border-line bg-card p-5">
        <ClipboardCopy className="mt-0.5 size-5 shrink-0 text-accent" />
        <div className="min-w-0 flex-1">
          <p className="font-semibold">{t("remote.clip.title")}</p>
          <p className="mt-1 text-xs leading-relaxed text-fg-2">{t("remote.clip.text")}</p>
          <p className="mt-1 text-xs leading-relaxed text-muted">{t("remote.clip.note")}</p>
        </div>
        <Toggle label={t("remote.clip.title")} checked={v.remoteClipSync} onChange={(on) => void save("remoteClipSync", on)} />
      </div>
      <div className="flex items-start gap-3 rounded-xl border border-line bg-card p-5">
        <CalendarClock className="mt-0.5 size-5 shrink-0 text-accent" />
        <div className="min-w-0 flex-1">
          <p className="font-semibold">{t("remote.schedule.title")}</p>
          <p className="mt-1 text-xs leading-relaxed text-fg-2">{t("remote.schedule.text")}</p>
          {v.remoteScheduleOn && (
            <div className="mt-3 flex flex-wrap items-center gap-2 text-sm text-fg-2">
              <span>{t("remote.schedule.from")}</span>
              <TextInput type="time" aria-label={t("remote.schedule.from")} value={from} onChange={time("remoteFrom", setFrom)} className="w-32" />
              <span>{t("remote.schedule.to")}</span>
              <TextInput type="time" aria-label={t("remote.schedule.to")} value={to} onChange={time("remoteTo", setTo)} className="w-32" />
            </div>
          )}
        </div>
        <Toggle label={t("remote.schedule.title")} checked={v.remoteScheduleOn} onChange={(on) => void save("remoteScheduleOn", on)} />
      </div>
    </section>
  );
}
