import { memo, useState } from "react";
import { fileUrl } from "../../lib/api";
import { cn, hueFor, initials } from "../../lib/format";

/**
 * Vertical 2:3 cover. Real artwork keeps its aspect ratio (object-cover crops,
 * never stretches). Without a cover, a wide store image (banner) is shown in
 * the middle of a blurred copy of itself; without any artwork a generated
 * placeholder is shown.
 */
export const GameCover = memo(function GameCover(props: {
  title: string;
  path: string | null;
  banner?: string | null;
  className?: string;
  rounded?: string;
  showTitle?: boolean;
  /** Labels lie over the corners: without a picture, the text makes room for them. */
  pillOnTop?: boolean;
  pillBelow?: boolean;
}) {
  const coverUrl = fileUrl(props.path);
  const bannerUrl = fileUrl(props.banner ?? null);
  const [loaded, setLoaded] = useState(false);
  const [failed, setFailed] = useState(false);
  const [bannerFailed, setBannerFailed] = useState(false);
  const hue = hueFor(props.title);
  const url = coverUrl && !failed ? coverUrl : null;

  if (!url && bannerUrl && !bannerFailed) {
    return (
      <div className={cn("relative aspect-[2/3] w-full overflow-hidden bg-card", props.rounded ?? "rounded-xl", props.className)}>
        <img src={bannerUrl} alt="" aria-hidden className="absolute inset-0 size-full scale-125 object-cover opacity-60 blur-xl" />
        <div className="absolute inset-0 bg-black/35" />
        <div className="absolute inset-0 flex flex-col items-center justify-center gap-[0.6em] p-[0.5em]">
          <img
            src={bannerUrl}
            alt={props.title}
            loading="lazy"
            decoding="async"
            draggable={false}
            onError={() => setBannerFailed(true)}
            className="w-full rounded-[0.3em] object-contain shadow-lg"
          />
          {props.showTitle !== false && (
            <span className="line-clamp-2 text-center text-[0.8em] leading-tight font-semibold text-white/90">{props.title}</span>
          )}
        </div>
      </div>
    );
  }

  return (
    <div
      className={cn("relative aspect-[2/3] w-full overflow-hidden bg-card", props.rounded ?? "rounded-xl", props.className)}
    >
      {(!url || failed || !loaded) && (
        <div
          className={cn("absolute inset-0 flex flex-col justify-between p-[0.8em]", props.pillOnTop && "pt-10", props.pillBelow && "pb-10")}
          style={{
            background: `linear-gradient(155deg, hsl(${hue} 42% 30%) 0%, hsl(${(hue + 40) % 360} 38% 16%) 60%, hsl(${(hue + 70) % 360} 30% 10%) 100%)`,
          }}
          aria-hidden={!!url && !failed}
        >
          <span className="text-[2.2em] leading-none font-bold tracking-tight text-white/85">{initials(props.title)}</span>
          {props.showTitle !== false && (
            <span className="line-clamp-3 text-[0.85em] leading-tight font-semibold text-white/90">{props.title}</span>
          )}
          <div className="pointer-events-none absolute inset-0 bg-[radial-gradient(circle_at_80%_10%,rgba(255,255,255,0.14),transparent_45%)]" />
        </div>
      )}
      {url && (
        <img
          src={url}
          alt={props.title}
          loading="lazy"
          decoding="async"
          draggable={false}
          data-loaded={loaded}
          onLoad={() => setLoaded(true)}
          onError={() => setFailed(true)}
          className="gv-img absolute inset-0 size-full object-cover"
        />
      )}
    </div>
  );
});
