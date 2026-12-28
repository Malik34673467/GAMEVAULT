import { useEffect, useRef, useState } from "react";
import { fileUrl } from "../../lib/api";
import { useSettings } from "../../stores/settings";
import { useMayMove } from "../../stores/windowState";

export const isVideo = (path: string | null | undefined) => /\.(mp4|webm)$/i.test(path ?? "");

/** Own picture or video behind the whole app (Settings → Appearance). */
export function Backdrop() {
  const bg = useSettings((s) => s.values.uiBackground);
  const blur = useSettings((s) => s.values.uiBackgroundBlur);
  const url = fileUrl(bg);
  if (!url) return null;
  if (isVideo(bg)) return <VideoBackdrop key={url} url={url} blur={blur} />;
  return <div aria-hidden className="gv-backdrop" data-blur={String(blur)} style={{ backgroundImage: `url("${url.replace(/"/g, "%22")}")` }} />;
}

/** Silent and endless. It stands still while a game runs, nobody looks or motion is reduced. */
function VideoBackdrop({ url, blur }: { url: string; blur: boolean }) {
  const video = useRef<HTMLVideoElement>(null);
  const reduced = useSettings((s) => s.values.reducedMotion);
  const move = useMayMove() && !reduced;
  const [ready, setReady] = useState(false);
  useEffect(() => {
    const v = video.current;
    if (!v) return;
    if (move) void v.play().catch(() => undefined);
    else v.pause();
  }, [move, ready]);
  return (
    <div aria-hidden className="gv-backdrop" data-blur={String(blur)}>
      <video ref={video} src={url} muted loop playsInline preload="auto" onLoadedData={() => setReady(true)} data-loaded={ready} className="gv-img absolute inset-0 size-full object-cover" />
    </div>
  );
}
