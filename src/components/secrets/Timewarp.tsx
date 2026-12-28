import { useEffect, useState } from "react";
import { useT } from "../../i18n";
import { motionReduced } from "../../lib/vault";
import "../../styles/crt.css";

const MS = 30_000;

/** Half a minute in front of an old green monitor. The app stays usable. */
export function Timewarp({ onClose }: { onClose: () => void }) {
  const t = useT();
  const calm = motionReduced();
  const lines = t("secrets.crt.boot").split("|");
  const [shown, setShown] = useState(calm ? 0 : 1);
  const [end, setEnd] = useState(false);

  useEffect(() => {
    const html = document.documentElement;
    html.dataset.crt = "true";
    const stop = setTimeout(() => setEnd(true), MS);
    const onKey = (e: KeyboardEvent) => e.key === "Escape" && setEnd(true);
    addEventListener("keydown", onKey);
    return () => {
      clearTimeout(stop);
      removeEventListener("keydown", onKey);
      delete html.dataset.crt;
    };
  }, []);
  useEffect(() => {
    if (!shown) return;
    const id = setTimeout(() => setShown((n) => (n > lines.length + 1 ? 0 : n + 1)), 330);
    return () => clearTimeout(id);
  }, [shown, lines.length]);
  useEffect(() => {
    if (!end) return;
    const id = setTimeout(onClose, calm ? 0 : 420);
    return () => clearTimeout(id);
  }, [end, calm, onClose]);

  return (
    <div aria-hidden className="crt-glass" data-end={end}>
      {shown > 0 && (
        <pre className="crt-boot">
          {lines.slice(0, shown).join("\n")}
          <span className="crt-cursor" />
        </pre>
      )}
    </div>
  );
}
