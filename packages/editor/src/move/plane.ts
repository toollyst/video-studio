import type { Point, Sight } from "../bridge/messages.ts";

/** A point of the picture, from (0, 0) at the top left to (1, 1). */
export type Spot = [x: number, y: number];
/** Something flat that a hand moves things on. */
export type Plane = { through: Point; normal: Point };

/** Nothing nearer than this many meters is seen. */
const NEAR = 0.1;
/** Seen flatter than this, about 6°, something level says too little about where a hand is. */
const FLAT = 0.1;
/** So many times farther than what was touched, one point of the screen is a leap. */
const FAR = 20;

const dot = (a: Point, b: Point) => a[0] * b[0] + a[1] * b[1] + a[2] * b[2];
const added = (a: Point, b: Point, times = 1): Point => [
  a[0] + b[0] * times,
  a[1] + b[1] * times,
  a[2] + b[2] * times,
];

/** Whether nothing gets smaller with the distance, as in a plan. */
const isFlat = ({ across }: Sight) => across !== null;

/**
 * From where a point of the picture is seen, and in which direction. Its length means nothing.
 * In a plan that is the same one everywhere, and what is behind the beginning is seen too.
 */
function ray(sight: Sight, [x, y]: Spot): [Point, Point] {
  const { p, right, up, back } = sight;
  const beside = added(added([0, 0, 0], right, 2 * x - 1), up, 1 - 2 * y);
  return isFlat(sight)
    ? [added(p, beside), added([0, 0, 0], back, -1)]
    : [p, added(beside, back, -1)];
}

/** How far to the right, up and ahead of the camera something is. In a plan nothing is nearer. */
function from(sight: Sight, at: Point): Point {
  const { p, right, up, back } = sight;
  const way = added(at, p, -1);
  const ahead = isFlat(sight) ? 1 : -dot(way, back);
  return [dot(way, right) / dot(right, right), dot(way, up) / dot(up, up), ahead];
}

const spot = ([x, y, ahead]: Point): Spot => [(1 + x / ahead) / 2, (1 - y / ahead) / 2];

/** Where in the picture something is seen. Nothing when it is behind the camera or too near. */
export function spotOf(sight: Sight, at: Point): Spot | undefined {
  const is = from(sight, at);
  return is[2] >= NEAR ? spot(is) : undefined;
}

/** How many meters there take so much of the height of the picture. */
export function metersOf(sight: Sight, at: Point, part: number): number {
  return 2 * part * from(sight, at)[2] * Math.hypot(...sight.up);
}

/** The part of a straight line that is in front of the camera. */
export function pieceOf(sight: Sight, a: Point, b: Point): [Spot, Spot] | undefined {
  const [one, two] = [from(sight, a), from(sight, b)];
  if (one[2] < NEAR && two[2] < NEAR) return undefined;
  const cut = (is: Point, other: Point) =>
    is[2] >= NEAR ? is : added(is, added(other, is, -1), (NEAR - is[2]) / (other[2] - is[2]));
  return [spot(cut(one, two)), spot(cut(two, one))];
}

/**
 * What a hand moves something on that it holds at `held`, and by which point of it. What has a
 * `foot` stands on something and stays as high as it is, wherever it is taken and however low
 * the camera is. Anything else hangs in the air. It is moved level when the camera looks up or
 * down at it, and as in a flat picture when it looks straight ahead. In a plan it is always level,
 * unless that is seen from the side.
 */
export function planeOf(sight: Sight, held: Point, foot: Point | null): Plane {
  if (isFlat(sight)) return { through: held, normal: levelIn(sight) };
  const way = added(held, sight.p, -1);
  const steep = way[1] / Math.hypot(...way);
  const level: Point = [0, 1, 0];
  if (foot && foot[1] < sight.p[1]) {
    const through = steep < -FLAT || !spotOf(sight, foot) ? held : foot;
    return { through, normal: level };
  }
  const ahead = Math.abs(steep) < FLAT || Math.abs(sight.back[1]) < FLAT;
  return { through: held, normal: ahead ? sight.back : level };
}

/** Where a point of the picture is on it. Nothing above the horizon, and nothing very far. */
export function meets(
  sight: Sight,
  { through, normal }: Plane,
  at: Spot,
  most = FAR,
): Point | undefined {
  const [start, way] = ray(sight, at);
  const to = added(through, start, -1);
  const times = dot(to, normal) / dot(way, normal);
  if (isFlat(sight)) return Number.isFinite(times) ? added(start, way, times) : undefined;
  const far = times * Math.hypot(...way);
  if (!(times > 0 && far <= most * Math.hypot(...to))) return undefined;
  return added(start, way, times);
}

/** What a hand moves something on in a plan. */
export const levelIn = ({ back }: Sight): Point => (Math.abs(back[1]) < FLAT ? back : [0, 1, 0]);
