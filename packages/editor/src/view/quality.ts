import quality from "../../../../defaults/quality.json";
import type { Args, Draws, Level } from "../bridge/messages.ts";

/** Some numbers, and what they are called. */
export type Quality = { name: string; level: Level };

/**
 * The sets that the app comes with. They are only names for numbers, and which numbers is nothing
 * that the engine knows.
 */
const SETS: Record<string, Level> = quality.sets;
/** What files get until somebody chooses something else. */
export const FOR_FILES: Draws = quality.files;
/** What numbers are called that are in no set. */
export const OWN = "own";
export const NAMES = Object.keys(SETS);

/** What a screen begins with. */
export const usualQuality = (hasCard: boolean): Quality =>
  named(hasCard ? quality.screen : quality.screenWithoutCard) as Quality;

function named(name: string): Quality | undefined {
  const level = Object.hasOwn(SETS, name) ? SETS[name] : undefined;
  return level && { name, level };
}

/** From where to where each of the numbers goes. */
export const RANGES: Record<keyof Level, [from: number, to: number]> = {
  points: [0.1, 1],
  samples: [1, 4],
  ways: [0, 16],
  pictures: [1, 1024],
};

const KEY = "kopfkino.quality";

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

/** What the command makes of what is there, or why it cannot. */
export function changedQuality(is: Quality, asked: Args["view.quality"]): Quality | string {
  const { quality: name, ...numbers } = asked;
  const wrong = wrongIn(numbers);
  if (wrong) return wrong;
  const from = name === OWN ? { ...is, name } : name ? named(name) : is;
  if (!from) return `there is no quality "${name}", only ${[...NAMES, OWN].join(", ")}`;
  const given = Object.entries(numbers).filter(([, n]) => n !== undefined && n !== null);
  if (given.length === 0) return from;
  return { name: OWN, level: { ...from.level, ...Object.fromEntries(given) } };
}

/** What was chosen on this device, if anything was. */
export function chosenQuality(): Quality | undefined {
  try {
    const { name, level }: Quality = JSON.parse(localStorage.getItem(KEY) ?? "");
    if (name !== OWN) return named(name);
    const isWhole = Object.keys(RANGES).every(
      (one) => typeof level[one as keyof Level] === "number",
    );
    return isWhole && !wrongIn(level) ? { name, level } : undefined;
  } catch {
    return undefined;
  }
}

export function chooseQuality(quality: Quality): void {
  try {
    localStorage.setItem(KEY, JSON.stringify(quality));
  } catch {
    // Some browsers do not let a page keep anything. Then it is only so until it is closed.
  }
}
