import type { Draws, Level } from "../bridge/messages.ts";

/** What numbers are called that are in no set. */
export const OWN = "own";
/** And as somebody sees it. */
export const MY_OWN = "My own";

/** From where to where each of the numbers goes. */
export const RANGES: Record<keyof Level, [from: number, to: number]> = {
  points: [0.1, 1],
  samples: [1, 4],
  ways: [0, 16],
  within: [0.01, 1],
  shadows: [0.25, 4],
  soft: [2, 64],
  lamps: [64, 8192],
  faint: [0.00001, 0.1],
  blur: [0, 256],
  widest: [0.001, 0.5],
  streaks: [0, 256],
  longest: [0.001, 0.5],
  pictures: [1, 1024],
};

/** What of it also counts for a picture that is not on screen. */
export const drawsOf = ({ points, pictures, ...draws }: Level): Draws => draws;

const WHOLE = ["samples", "ways", "blur", "streaks", "pictures"];

/** Says why these cannot be, when they cannot. */
export function wrongIn(level: Partial<Record<keyof Level, unknown>>): string | undefined {
  for (const [name, [from, to]] of Object.entries(RANGES)) {
    const is = level[name as keyof Level];
    if (is === undefined || is === null) continue;
    if (typeof is !== "number" || !(is >= from && is <= to))
      return `"${name}" goes from ${from} to ${to}`;
    if (WHOLE.includes(name) && !Number.isInteger(is)) return `"${name}" is a whole number`;
  }
  // Every card can do these two.
  const { samples } = level;
  return samples === 2 || samples === 3 ? '"samples" is 1 or 4' : undefined;
}
