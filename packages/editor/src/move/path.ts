import type { Args, Held, Path, Point } from "../bridge/messages.ts";
import type { Touched } from "./hand.ts";

/** What is chosen of the path of something: the ids of its points. */
export type OnPath = { placement: string; points: string[] };
type Row = Path["points"][number];

/** Those that are still there, in the order of the path. `one` is the corner all of them are. */
export function chosenOn(
  on: OnPath | undefined,
  paths: Partial<Record<string, Path>>,
): (OnPath & { one: Row | undefined }) | undefined {
  const rows = on && paths[on.placement]?.points.filter(({ id }) => on.points.includes(id));
  const [first] = rows ?? [];
  if (!on || !rows || !first) return undefined;
  const same = rows.every(({ p }) => p.every((x, i) => x === first.p[i]));
  return {
    placement: on.placement,
    points: rows.map(({ id }) => id),
    one: same ? first : undefined,
  };
}

/** With `more` they come to what is chosen on the same path, or are taken away from that. */
export function choosing(on: OnPath | undefined, now: OnPath, more: boolean): OnPath {
  if (!more || on?.placement !== now.placement) return now;
  const there = now.points.every((id) => on.points.includes(id));
  const others = on.points.filter((id) => !now.points.includes(id));
  return { ...now, points: there ? others : [...others, ...now.points] };
}

/**
 * What a hand takes of a path. A chosen thing that is in front there is taken itself, instead of
 * the line, and instead of the point at which it is right now.
 */
export function heldOf({ path, hits, placements, where }: Touched): Held | undefined {
  if (path?.is !== "point" && path?.is !== "line") return path ?? undefined;
  const at = placements.findIndex(({ id }) => id === hits[0]?.placement);
  if (at < 0) return path;
  const now = where[at];
  const is = now && "middle" in now ? now.middle : undefined;
  const stands = is?.every((x, i) => Math.abs(x - (path.at[i] ?? 0)) < 1e-3);
  const other = placements[at]?.id !== path.placement;
  return path.is === "point" && (other || !stands) ? path : undefined;
}

const long = (a: Point) => Math.hypot(...a);
const times = (a: Point, by: number): Point => [a[0] * by, a[1] * by, a[2] * by];

/** The command for what a hand has of a path, by how far it goes, and what to say beside it. */
export type Bending = {
  name: "motion.movePoints" | "motion.insertPoint" | "motion.setPointShape";
  args: (by: Point) => object;
  says: string;
};

/**
 * `on` is what is chosen, which goes along with a chosen point. `id` is that of a new point.
 * With `alone` a handle leaves the one on the other side as it is, also when both are in line.
 */
export function bending(
  held: Held,
  path: Path | undefined,
  on: OnPath | undefined,
  id: string,
  alone: boolean,
): Bending {
  const { placement } = held;
  if (held.is === "line") {
    const { after, u } = held;
    const args = (by: Point): Args["motion.insertPoint"] => ({
      ...{ placement, after, u, by },
      point: id,
    });
    return { name: "motion.insertPoint", args, says: "Bends here" };
  }
  const rows = path?.points ?? [];
  const at = rows.findIndex(({ id }) => id === held.points[0]);
  const row = rows[at];
  if (held.is === "point") {
    const isChosen =
      on?.placement === placement && held.points.some((id) => on.points.includes(id));
    const points = [...new Set([...held.points, ...(isChosen ? on.points : [])])];
    const many = points.length > held.points.length;
    const one = row?.t == null ? "Bends here" : `Point ${at + 1} · keeps its time`;
    const says = many ? `${points.length} points · keep their times` : one;
    return { name: "motion.movePoints", args: (by) => ({ placement, points, by }), says };
  }
  const mine = held.is;
  const theirs = mine === "in" ? "out" : "in";
  const old: Point = row?.[mine] ?? [0, 0, 0];
  const other: Point = row?.[theirs] ?? [0, 0, 0];
  const both = old[0] * other[0] + old[1] * other[1] + old[2] * other[2];
  // Less than one degree is in line.
  const inLine = !alone && both < -0.99985 * long(old) * long(other);
  const args = (by: Point) => {
    const now: Point = [old[0] + by[0], old[1] + by[1], old[2] + by[2]];
    const follows = inLine && long(now) > 0 ? times(now, -long(other) / long(now)) : other;
    return { placement, point: held.points[0], shape: "free", [mine]: now, [theirs]: follows };
  };
  return { name: "motion.setPointShape", args, says: `Handle of point ${at + 1}` };
}
