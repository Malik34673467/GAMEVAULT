import { memo, useState } from "react";
import { fileUrl } from "../../lib/api";
import { cn, hueFor, initials } from "../../lib/format";

/**
 * Vertical 2:3 cover. Real artwork keeps its aspect ratio (object-cover crops,
 * never stretches). Without artwork a generated placeholder is shown.
 */
export const GameCover = memo(function GameCover(props: {
  title: string;
  path: string | null;
  className?: string;
  rounded?: string;
  showTitle?: boolean;
}) {
  const url = fileUrl(props.path);
  const [loaded, setLoaded] = useState(false);
  const [failed, setFailed] = useState(false);
  const hue = hueFor(props.title);

  return (
    <div
      className={cn("relative aspect-[2/3] w-full overflow-hidden bg-card", props.rounded ?? "rounded-xl", props.className)}
    >
      {(!url || failed || !loaded) && (
        <div
          className="absolute inset-0 flex flex-col justify-between p-[0.8em]"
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
      {url && !failed && (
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
