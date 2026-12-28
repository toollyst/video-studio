import type { Point, Sight } from "../bridge/messages.ts";
import { LONG } from "./handles.ts";
import { meets, metersOf, type Spot, spotOf } from "./plane.ts";

export type Axis = "x" | "y" | "z";
/** What turns something around an axis. */
export type Ring = {
  is: "turn";
  name: Axis;
  /** The line of it, which goes around when it is closed. */
  spots: Spot[];
  isClosed: boolean;
  /** Around what it turns, as seen from the side to which it goes counterclockwise. */
  normal: Point;
  /** How large it is in the world, in meters. */
  radius: number;
};
/** What makes something larger: a small square beyond the tip of an arrow. */
export type Square = { is: "size"; name: Axis; at: Spot; along: Point };
export type Spin = Ring | Square;
/** What is turned and sized with them. */
export type Spins = {
  /** Around what each of its three angles turns it, when it is only one. */
  axes: Point[] | undefined;
  /** Those three angles. */
  angles: Point | undefined;
  /** Why turning it does not show. */
  why: string | undefined;
  /** Whether it has a size. */
  sizes: boolean;
  /** Around what several are turned together. Without it each turns around its own middle. */
  about: Point | undefined;
};
/** One of them that a hand took. */
export type Taken = Spins & {
  is: Spin;
  /** The middle of all of them. */
  at: Point;
  /** How many points of the screen the picture is high. */
  height: number;
};

const AXES: [Axis, Point][] = [
  ["x", [1, 0, 0]],
  ["y", [0, 1, 0]],
  ["z", [0, 0, 1]],
];
/** So large is a ring beside the arrow in it, alone and as one of three. */
const [ALONE, ONE_OF_THREE] = [0.7, 1.35];
/** So far out is a square. */
const OUT = 1.17;
const POINTS = 48;
/** Seen more from its edge than this many degrees, a ring is turned along the screen. */
const THIN = Math.sin((15 / 180) * Math.PI);
/** Nobody turns something faster than by so many degrees with one point of the screen. */
export const FASTEST = 5;
/** Nothing gets smaller than this at once, and so never nothing. */
export const SMALLEST = 0.01;

const dot = (a: Point, b: Point) => a[0] * b[0] + a[1] * b[1] + a[2] * b[2];
const cross = (a: Point, b: Point): Point => [
  a[1] * b[2] - a[2] * b[1],
  a[2] * b[0] - a[0] * b[2],
  a[0] * b[1] - a[1] * b[0],
];
const plus = (a: Point, b: Point, by = 1): Point => [
  a[0] + b[0] * by,
  a[1] + b[1] * by,
  a[2] + b[2] * by,
];
const unit = (a: Point): Point => {
  const long = Math.hypot(...a) || 1;
  return [a[0] / long, a[1] / long, a[2] / long];
};
const aspectOf = ({ right, up }: Sight) => Math.hypot(...right) / Math.hypot(...up);
/** From a point to whoever looks at it. */
const toEye = (sight: Sight, at: Point) =>
  unit(sight.across === null ? plus(sight.p, at, -1) : sight.back);

/** The two directions of a ring: to where it is the nearest to the eye, and a right angle on. */
function sidesOf(sight: Sight, at: Point, normal: Point): [near: Point, next: Point, flat: number] {
  const eye = toEye(sight, at);
  const flat = plus(eye, normal, -dot(eye, normal));
  const long = Math.hypot(...flat);
  const some: Point = Math.abs(normal[1]) < 0.9 ? [0, 1, 0] : [1, 0, 0];
  const near = unit(long > 1e-6 ? flat : cross(normal, some));
  return [near, cross(normal, near), long];
}

/**
 * The rings and squares around a point. `axes` are those of what is turned, which can lean, and
 * without `all` there is only the one that turns it to the side. `sizes` is whether it has a size.
 */
export function spinsAt(
  sight: Sight | undefined,
  at: Point,
  axes: Point[] | undefined,
  all: boolean,
  sizes: boolean,
): Spin[] {
  const middle = sight && spotOf(sight, at);
  if (!sight || !middle) return [];
  const arrow = metersOf(sight, at, LONG);
  const radius = arrow * (all ? ONE_OF_THREE : ALONE);
  const shown = AXES.map(([name, axis], n) => ({ name, axis, normal: axes?.[n] ?? axis }));
  const rings = shown.flatMap(({ name, normal }): Ring[] => {
    if (!all && name !== "y") return [];
    const [near, next, long] = sidesOf(sight, at, normal);
    // Of three only the halves that are in front, unless one is seen from above.
    const isClosed = !all || long < 0.35;
    const turn = isClosed ? 2 * Math.PI : Math.PI;
    const spots = Array.from({ length: POINTS + (isClosed ? 0 : 1) }, (_, n) => {
      const by = (n / POINTS) * turn - turn / 2;
      const to = plus(plus(at, near, Math.cos(by) * radius), next, Math.sin(by) * radius);
      return spotOf(sight, to);
    });
    if (!spots.every((spot) => spot !== undefined)) return [];
    return [{ is: "turn", name, spots, isClosed, normal, radius }];
  });
  if (!sizes) return rings;
  const squares = shown.flatMap(({ name, axis }): Square[] => {
    if (!all && name !== "y") return [];
    const tip = spotOf(sight, plus(at, axis, arrow * OUT));
    const aspect = aspectOf(sight);
    const far = tip && Math.hypot((tip[0] - middle[0]) * aspect, tip[1] - middle[1]);
    // Whoever looks along the arrow finds it beside the middle.
    const aside = (LONG * OUT) / Math.SQRT2;
    const isSeen = tip && far !== undefined && far >= LONG / 3;
    const spot: Spot = !isSeen ? [middle[0] + aside / aspect, middle[1] - aside] : tip;
    return [{ is: "size", name, at: spot, along: axis }];
  });
  return [...rings, ...squares];
}

/** Which one a press takes. `near` is a part of the height of the picture. */
export function spinAt(all: Spin[], spot: Spot, aspect: number, near: number): Spin | undefined {
  const far = (a: Spot, b: Spot) => {
    const [dx, dy] = [(b[0] - a[0]) * aspect, b[1] - a[1]];
    const [x, y] = [(spot[0] - a[0]) * aspect, spot[1] - a[1]];
    const part = Math.min(1, Math.max(0, (x * dx + y * dy) / (dx * dx + dy * dy || 1)));
    return Math.hypot(x - part * dx, y - part * dy);
  };
  const farOf = (one: Spin) => {
    if (one.is === "size") return far(one.at, one.at) / 1.5;
    const { spots, isClosed } = one;
    const next = (at: number) => spots[(at + 1) % spots.length] as Spot;
    const pieces = isClosed ? spots : spots.slice(0, -1);
    return Math.min(...pieces.map((from, at) => far(from, next(at))));
  };
  const found = all.map((one) => [farOf(one), one] as const).filter(([far]) => far <= near);
  const isSize = found.find(([, one]) => one.is === "size");
  return (isSize ?? found.sort(([a], [b]) => a - b)[0])?.[1];
}

/** Any angle as the nearest way around. */
const nearest = (by: number) => by - 360 * Math.round(by / 360);

/**
 * By how many degrees something is turned with a hand that took a ring at `from`, more than once
 * around too. It has to hear of every place where the hand is.
 */
export function turnWith(
  sight: Sight,
  { is, at, height }: Pick<Taken, "is" | "at" | "height">,
  from: Spot,
) {
  const { normal, radius } = is as Ring;
  const [near, next] = sidesOf(sight, at, normal);
  const aspect = aspectOf(sight);
  /** The angle at which a place in the picture is, when it is on the plane of the ring. */
  const angle = (spot: Spot) => {
    const to = meets(sight, { through: at, normal }, spot);
    const way = to && plus(to, at, -1);
    return way && (Math.atan2(dot(way, next), dot(way, near)) * 180) / Math.PI;
  };
  let along: ((spot: Spot) => number) | undefined;
  if (Math.abs(dot(toEye(sight, at), normal)) < THIN) {
    const front = plus(at, near, radius);
    const [a, b] = [front, plus(front, next, radius / 100)].map((one) => spotOf(sight, one));
    const way = a && b && [(b[0] - a[0]) * aspect, b[1] - a[1]];
    const long = way ? Math.hypot(...(way as Spot)) : 0;
    if (way && long > 0) {
      const [x, y] = [(way[0] ?? 0) / long, (way[1] ?? 0) / long];
      const degrees = 180 / Math.PI / (long * 100);
      along = (spot) => (spot[0] * aspect * x + spot[1] * y) * degrees;
    }
  }
  const of = along ?? angle;
  let [last, hand, by] = [of(from), from, 0];
  return (spot: Spot): number => {
    const now = of(spot);
    const gone = Math.hypot((spot[0] - hand[0]) * aspect, spot[1] - hand[1]) * height;
    if (now === undefined) return by;
    if (last !== undefined) {
      const more = along ? now - last : nearest(now - last);
      const most = FASTEST * gone;
      by += Math.min(most, Math.max(-most, more));
    }
    [last, hand] = [now, spot];
    return by;
  };
}

/** How many times as large something gets with a hand that took a square of it at `from`. */
export function growWith(sight: Sight, { at }: Pick<Taken, "at">, from: Spot) {
  const aspect = aspectOf(sight);
  const middle = spotOf(sight, at) ?? from;
  const beside = ([x, y]: Spot) => [(x - middle[0]) * aspect, y - middle[1]] as const;
  const [x, y] = beside(from);
  const long = x * x + y * y;
  return (spot: Spot): number => {
    const [to, down] = beside(spot);
    const by = long > 0 ? (to * x + down * y) / long : 1;
    return Math.max(SMALLEST, Math.round(by * 1000) / 1000);
  };
}

/** So many degrees are a step, and such a part of its size. */
const [DEGREES, PART] = [15, 0.1];
/**
 * How far it goes in steps: by so much that an angle that is `is` comes to a whole one, or by a
 * whole one without that.
 */
export const inSteps = (by: number, is = 0) => Math.round((is + by) / DEGREES) * DEGREES - is;
export const inParts = (by: number) => Math.max(PART, Math.round(by / PART) / (1 / PART));
