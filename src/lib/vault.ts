// When the vault door shows up at the start.

const KEY = "gv.intro";

/** Known before the settings are loaded, so the very first picture is already right. */
export function introWanted(): boolean {
  try {
    return localStorage.getItem(KEY) !== "0";
  } catch {
    return true;
  }
}

export function rememberIntro(on: boolean) {
  try {
    localStorage.setItem(KEY, on ? "1" : "0");
  } catch {
    /* only a shortcut – the setting itself is stored in the database */
  }
}

export function motionReduced(): boolean {
  return (
    document.documentElement.dataset.reducedMotion === "true" ||
    (typeof matchMedia === "function" && matchMedia("(prefers-reduced-motion: reduce)").matches)
  );
}

/** `1.0.0` from a changelog in Markdown: the first few bullet points as plain text. */
export function changelogPoints(markdown: string | null | undefined, max = 5): string[] {
  if (!markdown) return [];
  const out: string[] = [];
  let sections = 0;
  for (const line of markdown.replace(/\r/g, "").split("\n")) {
    if (/^## /.test(line) && ++sections > 1) break;
    const m = /^\s{0,1}[-*•] +(.+)$/.exec(line);
    if (!m) continue;
    const text = m[1]!
      .replace(/\*\*(.+?)\*\*/g, "$1")
      .replace(/`(.+?)`/g, "$1")
      .replace(/\[(.+?)\]\(.+?\)/g, "$1")
      .trim();
    if (text) out.push(text);
    if (out.length >= max) break;
  }
  return out;
}

/** The part before the first colon or sentence end – enough for a list on the update screen. */
export function shortPoint(text: string): string {
  const head = /^(.{6,60}?)(?::|\.| – )\s/.exec(`${text} `);
  const s = head ? head[1]! : text;
  return s.length > 90 ? `${s.slice(0, 87).trimEnd()} …` : s;
}
