import type { Level } from "../bridge/messages.ts";

/** What numbers are called that are in no set. */
export const OWN = "own";
/** And as somebody sees it. */
export const MY_OWN = "My own";

/** From where to where each of the numbers goes. */
export const RANGES: Record<keyof Level, [from: number, to: number]> = {
  points: [0.1, 1],
  samples: [1, 4],
  ways: [0, 16],
  pictures: [1, 1024],
};

/** Says why these cannot be, when they cannot. */
export function wrongIn(level: Partial<Record<keyof Level, unknown>>): string | undefined {
  for (const [name, [from, to]] of Object.entries(RANGES)) {
    const is = level[name as keyof Level];
    if (is === undefined || is === null) continue;
    if (typeof is !== "number" || !(is >= from && is <= to))
      return `"${name}" goes from ${from} to ${to}`;
    if (name !== "points" && !Number.isInteger(is)) return `"${name}" is a whole number`;
  }
  // Every card can do these two.
  const { samples } = level;
  return samples === 2 || samples === 3 ? '"samples" is 1 or 4' : undefined;
}
