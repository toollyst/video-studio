import type { Point, Sight } from "../bridge/messages.ts";
import { meets, metersOf, pieceOf, type Spot, spotOf } from "./plane.ts";

/** Along which axes it moves something: one is an arrow, and two are a square. */
export type HandleName = "x" | "y" | "z" | "xy" | "yz" | "xz";
/** One of them as it is seen, whose size does not depend on how far away it is. */
export type Handle = {
  name: HandleName;
  /** An arrow from its first to its last point, or the corners of a square. */
  spots: Spot[];
  /** Whether somebody looks along it, so that only the way on the screen counts. */
  isAlong: boolean;
};

const AXES = { x: [1, 0, 0], y: [0, 1, 0], z: [0, 0, 1] } as const satisfies Record<string, Point>;
/** What is right across a square, which is its normal. */
const ACROSS = { yz: "x", xz: "y", xy: "z" } as const;

/** So long is an arrow beside the height of the picture, and where a square begins and ends. */
export const LONG = 1 / 7;
const SIDES = [0.35, 0.6] as const;
/** What is in the middle belongs to what stands there. */
const BEGINS = 0.25;
/** Whoever looks along an axis more exactly than by 5° does not see it. */
const ALONG = Math.sin((5 / 180) * Math.PI);
/** So many times farther than it is away nothing goes at once. */
const FAR = 10;
/** Where an axis is drawn that somebody looks along: to the right and up. */
const ASIDE = Math.SQRT1_2;

const dot = (a: Point, b: Point) => a[0] * b[0] + a[1] * b[1] + a[2] * b[2];
const times = (a: Point, by: number): Point => [a[0] * by, a[1] * by, a[2] * by];
const plus = (a: Point, b: Point, by = 1): Point => [
  a[0] + b[0] * by,
  a[1] + b[1] * by,
  a[2] + b[2] * by,
];
const aspectOf = ({ right, up }: Sight) => Math.hypot(...right) / Math.hypot(...up);

/** How much of a direction is across the way in which somebody looks at `at`, from 0 to 1. */
function acrossOf(sight: Sight, at: Point, axis: Point): number {
  const way = sight.across === null ? plus(at, sight.p, -1) : sight.back;
  const along = dot(way, axis) / Math.hypot(...way);
  return Math.sqrt(Math.max(0, 1 - along * along));
}

/**
 * Where the arrow for the height of something begins: on top of it, so that a hand still finds the
 * thing itself. What is too high for the picture has it in its middle.
 */
export function topOf(sight: Sight | undefined, middle: Point, top: number): Point {
  const at: Point = [middle[0], Math.max(top, middle[1]), middle[2]];
  const spot = sight && spotOf(sight, at);
  return spot && spot[1] > LONG && spot[1] < 1 ? at : middle;
}

/**
 * The arrows and squares at a point. Without `all` there is only the one for the height, as long
 * as nobody looks along it.
 */
export function handlesAt(sight: Sight | undefined, at: Point, all: boolean): Handle[] {
  const middle = sight && spotOf(sight, at);
  if (!sight || !middle) return [];
  const long = metersOf(sight, at, LONG);
  const arrow = (name: keyof typeof AXES): Handle[] => {
    const axis = AXES[name];
    if (acrossOf(sight, at, axis) < ALONG) {
      const to = (part: number): Spot => {
        const by = LONG * part * ASIDE;
        return [middle[0] + by / aspectOf(sight), middle[1] - by];
      };
      return [{ name, spots: [to(BEGINS), to(1)], isAlong: true }];
    }
    const spots = pieceOf(sight, plus(at, axis, long * BEGINS), plus(at, axis, long));
    return spots ? [{ name, spots, isAlong: false }] : [];
  };
  if (!all) return arrow("y").filter(({ isAlong }) => !isAlong);
  const square = (name: keyof typeof ACROSS): Handle[] => {
    // Seen from its edge nobody can take it.
    const normal = AXES[ACROSS[name]];
    if (Math.sqrt(1 - acrossOf(sight, at, normal) ** 2) < ALONG) return [];
    const [a, b] = [AXES[name[0] as "x"], AXES[name[1] as "x"]];
    const [near, far] = SIDES;
    const corners = [
      [near, near],
      [far, near],
      [far, far],
      [near, far],
    ] as const;
    const spots = corners.flatMap(([i, j]) => {
      const spot = spotOf(sight, plus(plus(at, a, i * long), b, j * long));
      return spot ? [spot] : [];
    });
    return spots.length === 4 ? [{ name, spots, isAlong: false }] : [];
  };
  return [
    ...(["xy", "yz", "xz"] as const).flatMap(square),
    ...(["x", "y", "z"] as const).flatMap(arrow),
  ];
}

/** Which one a press takes, the last one first. `near` is a part of the height of the picture. */
export function handleAt(
  handles: Handle[],
  spot: Spot,
  aspect: number,
  near: number,
): Handle | undefined {
  const on = ([x, y]: Spot): Spot => [x * aspect, y];
  const [x, y] = on(spot);
  return handles.findLast(({ spots }) => {
    const all = spots.map(on);
    const [a, b] = all;
    if (!a || !b) return false;
    if (all.length > 2) {
      // On the same side of all four edges.
      const sides = all.map((from, at) => {
        const to = all[(at + 1) % all.length] ?? from;
        return (to[0] - from[0]) * (y - from[1]) - (to[1] - from[1]) * (x - from[0]);
      });
      return sides.every((side) => side >= 0) || sides.every((side) => side <= 0);
    }
    const [dx, dy] = [b[0] - a[0], b[1] - a[1]];
    const part = ((x - a[0]) * dx + (y - a[1]) * dy) / (dx * dx + dy * dy || 1);
    const to = Math.min(1, Math.max(0, part));
    return Math.hypot(x - a[0] - to * dx, y - a[1] - to * dy) <= near;
  });
}

/** Along what it goes, or what it stays as far along as it is. */
export function axisOf(name: HandleName): { along: Point } | { flat: Point } {
  if (name.length > 1) return { flat: [...AXES[ACROSS[name as "xy"]]] };
  return { along: [...AXES[name as "x"]] };
}

/**
 * How far something at `at` goes with a hand that took a handle of it at `from`. Along an axis it
 * is where the picture of that axis comes nearest to the hand, and never behind the camera.
 */
export function pullBy(sight: Sight, at: Point, { name, isAlong }: Handle, from: Spot) {
  const is = axisOf(name);
  const away =
    sight.across === null ? Math.hypot(...plus(at, sight.p, -1)) : metersOf(sight, at, 1);
  const most = FAR * away;
  if ("flat" in is) {
    const plane = { through: at, normal: is.flat };
    const start = meets(sight, plane, from, FAR);
    return (to: Spot): Point | undefined => {
      const now = meets(sight, plane, to, FAR);
      const way = start && now && plus(now, start, -1);
      return way && Math.hypot(...way) <= most ? way : undefined;
    };
  }
  const { along } = is;
  // In heights of the picture: to the right, and up.
  const aspect = aspectOf(sight);
  const middle = spotOf(sight, at) ?? from;
  const beside = ([x, y]: Spot): Spot => [(x - middle[0]) * aspect, middle[1] - y];
  const within = (meters: number) => Math.min(most, Math.max(-most, meters));
  let far = ([x, y]: Spot) => metersOf(sight, at, (x + y) * ASIDE);
  if (!isAlong) {
    const high = Math.hypot(...sight.up);
    const ahead = sight.across === null ? -dot(plus(at, sight.p, -1), sight.back) : 1;
    // How it goes on the screen at first, and how much farther away it gets with each meter.
    const deeper = sight.across === null ? -dot(along, sight.back) : 0;
    const [x, y] = [(middle[0] * 2 - 1) * aspect * high, (1 - middle[1] * 2) * high];
    const across = dot(along, sight.right) / Math.hypot(...sight.right) - x * deeper;
    const up = dot(along, sight.up) / high - y * deeper;
    const quick = Math.hypot(across, up);
    far = ([x, y]) => {
      // Twice, because half of its height is 1.
      const on = (2 * high * (x * across + y * up)) / quick;
      const left = quick - on * deeper;
      // There it would be as far away as anything can be.
      return left > 0 ? within((on * ahead) / left) : Math.sign(on) * most;
    };
  }
  const start = far(beside(from));
  return (to: Spot): Point | undefined => {
    const by = within(far(beside(to)) - start);
    return Number.isFinite(by) ? times(along, by) : undefined;
  };
}
