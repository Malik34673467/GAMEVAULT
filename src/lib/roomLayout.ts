// Where which deposit box is: plain numbers, so it can be tested without a graphics card.

export const ROWS = 3;
/** Boxes in one step along the corridor (both walls). */
export const PER_COLUMN = ROWS * 2;
export const PITCH = 1.04;
export const HALF_WIDTH = 2.55;
export const HEIGHT = 4.5;
const ROW_Y = [3.58, 2.22, 0.86];
const FIRST_Z = -1.9;
const MIN_COLUMNS = 6;

export interface Slot {
  x: number;
  y: number;
  z: number;
  /** -1 = left wall, 1 = right wall. */
  side: -1 | 1;
}

/** Left wall from top to bottom, then right wall, then one step further. */
export function slot(index: number): Slot {
  const column = Math.floor(index / PER_COLUMN);
  const place = index % PER_COLUMN;
  const side = place < ROWS ? -1 : 1;
  return { x: side * HALF_WIDTH, y: ROW_Y[place % ROWS]!, z: FIRST_Z - column * PITCH, side };
}

export const columnsFor = (games: number) => Math.max(MIN_COLUMNS, Math.ceil(games / PER_COLUMN));
/** The wall with the vault door. */
export const endZ = (columns: number) => FIRST_Z - (columns - 1) * PITCH - 1.7;
export const START_Z = 1.6;
/** So far one can walk. */
export const walkRange = (columns: number) => ({ near: START_Z, far: endZ(columns) + 3.3 });

/** Signs above the boxes: the first column of every initial letter. */
export function letterSigns(titles: string[]): Array<{ letter: string; index: number }> {
  const out: Array<{ letter: string; index: number }> = [];
  let last = "";
  let column = -1;
  titles.forEach((title, index) => {
    const c = title.trim().replace(/^(the|der|die|das)\s+/i, "").charAt(0).toUpperCase();
    const letter = /\p{L}/u.test(c) ? c.normalize("NFD").charAt(0) : "#";
    if (letter === last) return;
    last = letter;
    const at = Math.floor(index / PER_COLUMN) * 2 + (index % PER_COLUMN < ROWS ? 0 : 1);
    if (at === column) return;
    column = at;
    out.push({ letter, index });
  });
  return out;
}
