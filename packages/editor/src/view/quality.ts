import type { Args, Level } from "../bridge/messages.ts";
import { defaults } from "../defaults/defaults.ts";
import { OWN, RANGES, wrongIn } from "./levels.ts";

/** Some numbers, and what they are called. */
export type Quality = { name: string; level: Level };

/**
 * The sets that somebody has. They are only names for numbers, and which numbers is nothing that
 * the engine knows.
 */
const sets = () => defaults.value.quality.sets;
export const namesOfSets = () => Object.keys(sets());

/** What a screen begins with. */
export const usualQuality = (hasCard: boolean): Quality =>
  named(defaults.value.quality[hasCard ? "screen" : "screenWithoutCard"]) as Quality;

function named(name: string): Quality | undefined {
  const level = Object.hasOwn(sets(), name) ? sets()[name] : undefined;
  return level && { name, level };
}

/** One with a name is what that name stands for now, and nothing once nobody has it any more. */
export const asNow = (is: Quality | undefined) => (is && is.name !== OWN ? named(is.name) : is);

const KEY = "kopfkino.quality";

/** What the command makes of what is there, or why it cannot. */
export function changedQuality(is: Quality, asked: Args["view.quality"]): Quality | string {
  const { quality: name, ...numbers } = asked;
  const wrong = wrongIn(numbers);
  if (wrong) return wrong;
  const from = name === OWN ? { ...is, name } : name ? named(name) : is;
  if (!from) return `there is no quality "${name}", only ${[...namesOfSets(), OWN].join(", ")}`;
  const given = Object.entries(numbers).filter(([, n]) => n !== undefined && n !== null);
  if (given.length === 0) return from;
  return { name: OWN, level: { ...from.level, ...Object.fromEntries(given) } };
}

/** What was chosen on this device, if anything was. */
export function chosenQuality(): Quality | undefined {
  try {
    const { name, level }: Quality = JSON.parse(localStorage.getItem(KEY) ?? "");
    if (name !== OWN) return named(name);
    // It can be from before some of these were there.
    const whole = { ...(named(defaults.value.quality.screen) as Quality).level, ...level };
    const isWhole = Object.keys(RANGES).every(
      (one) => typeof whole[one as keyof Level] === "number",
    );
    return isWhole && !wrongIn(whole) ? { name, level: whole } : undefined;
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
