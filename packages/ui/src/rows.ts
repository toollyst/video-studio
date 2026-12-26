/** One of many lines. `depth` is in how many others it is, each of which stands above it. */
export type Row = { id: string; depth: number; text: string };

/** How high every line is, in pixels. A finger needs that much. */
export const HIGH = 24;
/** So many more are there above and below, so that nobody sees an empty line. */
const MORE = 10;

/** Which line each of them is in, or -1, the how manieth it is in there, and how many it has. */
export function familyOf(rows: Row[]) {
  const [parent, nth] = [new Int32Array(rows.length), new Int32Array(rows.length)];
  const kids = new Int32Array(rows.length + 1);
  const open: number[] = [];
  rows.forEach(({ depth }, at) => {
    open.length = Math.min(depth, open.length);
    const its = open.at(-1) ?? -1;
    parent[at] = its;
    nth[at] = kids[its + 1] = (kids[its + 1] ?? 0) + 1;
    open.push(at);
  });
  const kidsOf = (at: number) => kids[at + 1] ?? 0;
  const parentOf = (at: number) => parent[at] ?? -1;
  return { parentOf, kidsOf, nthOf: (at: number) => nth[at] ?? 0 };
}

/** The places of all lines that are not inside of a folded one. */
export function unfolded(rows: Row[], folded: ReadonlySet<string>): number[] {
  const seen: number[] = [];
  let inside = Number.POSITIVE_INFINITY;
  rows.forEach(({ id, depth }, at) => {
    if (depth > inside) return;
    inside = folded.has(id) ? depth : Number.POSITIVE_INFINITY;
    seen.push(at);
  });
  return seen;
}

/**
 * Which of `count` lines are made: those that are seen, and a few more. The others that are
 * asked for stay wherever they are, because the page only knows of what is there.
 */
export function made(count: number, top: number, high: number, others: number[]): number[] {
  const first = Math.max(0, Math.floor(top / HIGH) - MORE);
  const end = Math.min(count, Math.ceil((top + high) / HIGH) + MORE);
  const near = Array.from({ length: Math.max(0, end - first) }, (_, n) => first + n);
  const far = others.filter((at) => at >= 0 && at < count && (at < first || at >= end));
  return [...near, ...far].sort((a, b) => a - b);
}
