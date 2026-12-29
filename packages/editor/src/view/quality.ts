import type { Args } from "../bridge/messages.ts";

/** How many points the picture has on every side, of all that there is room for. */
export const QUALITIES = { full: 1, half: 0.5, quarter: 0.25 };
export type Quality = Args["view.quality"]["quality"];
const KEY = "kopfkino.quality";

/** What was chosen on this device, if anything was. */
export function chosenQuality(): Quality | undefined {
  try {
    const kept = localStorage.getItem(KEY) ?? "";
    return Object.hasOwn(QUALITIES, kept) ? (kept as Quality) : undefined;
  } catch {
    return undefined;
  }
}

export function chooseQuality(quality: Quality): void {
  try {
    localStorage.setItem(KEY, quality);
  } catch {
    // Some browsers do not let a page keep anything. Then it is only so until it is closed.
  }
}
