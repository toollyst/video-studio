/** Where the rows of a list are when some of them are unfolded and so have more below them. */

/** How high a row is, in CSS pixels. */
export const HIGH = 18;

/** What the row of all cameras is called among the unfolded ones. */
export const CAMERAS = "";
/** From where to where a line goes, for each one where somebody said so. */
export type Rooms = Record<string, readonly [low: number, high: number]>;
/** What it is called there. */
export const roomOf = (placement: string | null | undefined, field: string) =>
  `${placement ?? CAMERAS} ${field}`;

/** An unfolded row by its place among all, and how much is below it, in CSS pixels. */
export type Fold = { at: number; high: number };

/** How far down the row with this number begins. */
export const topOf = (folds: Fold[], n: number) =>
  folds.reduce((top, { at, high }) => (at < n ? top + high : top), n * HIGH);

/** The row at this height, which counts from the top of all, with what is unfolded below it. */
export function rowAt(folds: Fold[], y: number): number {
  let [n, top] = [0, 0];
  for (const { at, high } of [...folds].sort((a, b) => a.at - b.at)) {
    const its = top + (at - n + 1) * HIGH + high;
    if (y < its) break;
    [n, top] = [at + 1, its];
  }
  const next = folds.find(({ at }) => at >= n);
  const further = Math.floor((y - top) / HIGH);
  const first = Math.min(...folds.filter(({ at }) => at >= n).map(({ at }) => at));
  return Math.max(n + (next ? Math.min(further, first - n) : further), 0);
}

/** How many of `all` stand before the place between two rows that is nearest to this height. */
export function gapAt(folds: Fold[], y: number, all: number): number {
  const n = Math.min(rowAt(folds, y), all);
  const [from, to] = [topOf(folds, n), topOf(folds, n + 1)];
  return Math.min(y - from > (to - from) / 2 ? n + 1 : n, all);
}
