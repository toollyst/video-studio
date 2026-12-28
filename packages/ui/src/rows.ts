/** One of many lines. `depth` is in how many others it is, each of which stands above it. */
export type Row = {
  id: string;
  depth: number;
  text: string;
  /** Only stands above others: it is folded and opened, and nothing else happens to it. */
  isHead?: boolean;
  /** Whether it is seen, where it can be hidden. */
  seen?: boolean;
};
/** Where something is let go at a line: on it, or in the row before or after it. */
export type Side = "on" | "before" | "after";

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

/**
 * What a line is in and which one it comes after there, once it is put before or after another.
 * Nothing when the two do not stand under the same head.
 */
export function placeAt(
  rows: Row[],
  { parentOf }: Pick<ReturnType<typeof familyOf>, "parentOf">,
  one: number,
  at: number,
  side: Side,
): { parent: string | null; after: string | null } | undefined {
  const headOf = (of: number) => {
    let up = of;
    while (up >= 0 && !rows[up]?.isHead) up = parentOf(up);
    return up;
  };
  if (one < 0 || at < 0 || rows[at]?.isHead || headOf(one) !== headOf(at)) return undefined;
  const its = parentOf(at);
  let after = at;
  if (side === "before") {
    after--;
    while (after > its && (after === one || parentOf(after) !== its)) after--;
  }
  const parent = rows[its]?.isHead ? undefined : rows[its]?.id;
  return { parent: parent ?? null, after: after > its ? (rows[after]?.id ?? null) : null };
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
