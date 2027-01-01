import type { FilmFrames } from "../bridge/messages.ts";
import { startOf } from "../bridge/time.ts";
import { defaults } from "../defaults/defaults.ts";

/** The part of a film that comes again and again. `null` is where the film begins or ends. */
export type Part = { from: number | null; to: number | null };
export const ALL: Part = { from: null, to: null };
/** Says both ends, also one that is not there, so that nobody asks for it. */
export const bothOf = ({ from, to }: Part) => ({ from: from ?? undefined, to: to ?? undefined });

/** How fast it plays after somebody pressed so once more: 1, 2, 4 times and so on, either way. */
export function faster(rate: number, way: 1 | -1): number {
  const is = rate * way;
  const { editor, work } = defaults.value;
  return way * (is < 1 ? 1 : Math.min(is * 2, editor.fastest, work.play.fastest));
}

/** The frame where a shot begins that is so many before or after frame `n`. */
export function shotStart({ shots, frames }: FilmFrames, n: number, by: number): number {
  const starts = shots.filter((shot) => shot.frames > 0).map(({ first }) => first);
  // Behind the last one is the end of the film.
  return nextOf([...starts, frames - 1], n, by) ?? n;
}

/** The one that is so many after `n`, or before it when `by` is below 0. The last one is enough. */
export function nextOf(all: number[], n: number, by: number): number | undefined {
  const row = [...new Set(all)].sort((a, b) => a - b);
  const there = by < 0 ? row.filter((is) => is < n).reverse() : row.filter((is) => is > n);
  return there[Math.min(Math.abs(by), there.length) - 1];
}

/** The part when frame `n` is its first or its last one. The other end goes when it is behind. */
export function partWith(part: Part, end: keyof Part, n: number, frames: FilmFrames): Part {
  const t = startOf(n, frames.fps);
  const { from, to }: Part = { ...part, [end]: t };
  if (from === null || to === null || from <= to) return { from, to };
  return end === "from" ? { from: t, to: null } : { from: null, to: t };
}
