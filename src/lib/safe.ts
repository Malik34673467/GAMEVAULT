// The numbers behind the hidden safe-cracking game.

export const NUMBERS = 60;

/** Distance on the dial, whichever way round is shorter. */
export function dialDistance(a: number, b: number): number {
  const d = Math.abs(a - b) % NUMBERS;
  return Math.min(d, NUMBERS - d);
}

/** Three numbers that are not too close to each other (and not where the dial starts). */
export function newCombination(random: () => number = Math.random): [number, number, number] {
  const out: number[] = [];
  let before = 0;
  while (out.length < 3) {
    const n = Math.floor(random() * NUMBERS);
    if (dialDistance(n, before) < 10) continue;
    out.push(n);
    before = n;
  }
  return out as [number, number, number];
}

/** How strongly the lock trembles under the fingers: 0 far away, 1 on the number. */
export function tremble(value: number, target: number): number {
  const d = dialDistance(value, target);
  return d > 9 ? 0 : Math.pow(1 - d / 10, 2);
}
