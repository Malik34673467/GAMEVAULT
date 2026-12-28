// Layout of the 3D shelf (no React, so it can be tested).

export const BOX_GAP = 3;

/** Every box is a little different – always the same one for the same title. */
export function spine(title: string): { depth: number; lift: number } {
  let h = 7;
  for (let i = 0; i < title.length; i++) h = (h * 33 + title.charCodeAt(i)) >>> 0;
  return { depth: 31 + (h % 5) * 2, lift: ((h >>> 5) % 4) * 3 };
}

/** Puts the games on shelves of the given width, in order. */
export function fillShelves<T extends { title: string }>(games: T[], width: number): T[][] {
  const rows: T[][] = [];
  let row: T[] = [];
  let used = 0;
  for (const g of games) {
    const w = spine(g.title).depth + BOX_GAP;
    if (row.length > 0 && used + w > width) {
      rows.push(row);
      row = [];
      used = 0;
    }
    row.push(g);
    used += w;
  }
  if (row.length > 0) rows.push(row);
  return rows;
}
