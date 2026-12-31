import { turnOf } from "../angles.ts";
import type { Eye, Point, Sight, Size } from "../bridge/messages.ts";
import { defaults } from "../defaults/defaults.ts";
import { levelIn, meets, type Spot } from "../move/plane.ts";

/**
 * What a plan shows: so many meters from left to right around a place, seen from so many degrees
 * beside straight down, and turned around it.
 */
export type Plan = { middle: Point; across: number; tilt: number; turn: number };

/** Nobody sees less than a centimeter or more than a hundred kilometers. */
export const [LEAST, MOST] = [0.01, 100_000];
/** Any lower, and there is no floor to be seen. */
export const LOWEST = 89;

const between = (least: number, x: number, most: number) => Math.min(Math.max(x, least), most);
const added = ([a, b, c]: Point, [x, y, z]: Point, times = 1): Point => [
  a + x * times,
  b + y * times,
  c + z * times,
];

export const eyeOf = ({ middle, across, tilt, turn }: Plan, cut?: number): Eye => ({
  p: middle,
  q: turnOf([tilt - 90, turn, 0]),
  lens: 35,
  sensor: [36, 20.25],
  across,
  ...(cut !== undefined && { cut }),
});

/** The same as the engine says it, for a picture of this shape. */
export function sightOf(plan: Plan, [width, height]: Size): Sight {
  const { across } = plan;
  const { p, q, lens, sensor } = eyeOf(plan);
  const [t, a] = [plan.tilt, plan.turn].map((degrees) => (degrees * Math.PI) / 180) as [
    number,
    number,
  ];
  const [side, high] = [across / 2, ((across / 2) * height) / width];
  const back: Point = [Math.sin(t) * Math.sin(a), Math.cos(t), Math.sin(t) * Math.cos(a)];
  const right: Point = [Math.cos(a) * side, 0, -Math.sin(a) * side];
  const up: Point = [
    -Math.cos(t) * Math.sin(a) * high,
    Math.sin(t) * high,
    -Math.cos(t) * Math.cos(a) * high,
  ];
  return { p, q, lens, sensor, across, brighter: null, right, up, back };
}

/** The place at the height of its middle that is seen at a point of it. */
function under(plan: Plan, shape: Size): (spot: Spot) => Point {
  const sight = sightOf(plan, shape);
  const plane = { through: plan.middle, normal: levelIn(sight) };
  return (spot) => meets(sight, plane, spot) ?? plan.middle;
}

/** After a hand drew it from one point to another. What was under the hand still is. */
export function drawn(plan: Plan, shape: Size, from: Spot, to: Spot): Plan {
  const at = under(plan, shape);
  return { ...plan, middle: added(added(plan.middle, at(from)), at(to), -1) };
}

/** So wide from now on. What is seen at `spot` stays there. */
export function zoomed(plan: Plan, shape: Size, across: number, spot: Spot = [0.5, 0.5]): Plan {
  const next = between(LEAST, across, MOST);
  const at = under(plan, shape)(spot);
  const middle = added(at, added(plan.middle, at, -1), next / plan.across);
  return { ...plan, across: next, middle };
}

/** After the wheel went so far. */
export const nearer = (plan: Plan, shape: Size, wheel: number, spot: Spot): Plan =>
  zoomed(plan, shape, plan.across * 1.001 ** wheel, spot);

/** After the hand went so many points of the screen to the right and down. */
export const turned = (plan: Plan, right: number, down: number): Plan => ({
  ...plan,
  tilt: between(0, plan.tilt - down * defaults.value.editor.hand.turn, LOWEST),
  turn: plan.turn - right * defaults.value.editor.hand.turn,
});

/** So many meters to the right and farther up in it. */
export function moved(plan: Plan, x: number, y: number): Plan {
  const a = (plan.turn * Math.PI) / 180;
  const [sin, cos] = [Math.sin(a), Math.cos(a)];
  return { ...plan, middle: added(plan.middle, [cos * x - sin * y, 0, -sin * x - cos * y]) };
}
