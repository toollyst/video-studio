import { anglesOf, forwardOf, rotated, turnOf } from "../angles.ts";
import type { Eye, Point, Sight } from "../bridge/messages.ts";
import { type Defaults, defaults } from "../defaults/defaults.ts";
import type { Spot } from "../move/plane.ts";

/** A look from anywhere, around a point that stays where it is. */
export type Around = { eye: Eye; middle: Point; far: number };

/**
 * What a hand does not go beyond: down to where the ground is below it, and so `far` away from the
 * middle of all that there is. From `near` enough all of it is just in the picture.
 */
export type Limits = {
  ground?: number | undefined;
  all?: { middle: Point; near: number; far: number } | undefined;
};

/**
 * What a hand does to where somebody looks from. With `late` it was done before the picture of
 * that moment was there, which is seen like this. What lay under the hand was of another one.
 */
export type Looks = {
  change: (from: Around, limits: Limits, late?: Sight) => Around;
  /** Whether it can go through the ground. */
  through: boolean;
};

/** What is nearer than 0.1 m cannot be seen, and neither can the ground when one is that low. */
const NEAREST = 0.12;
/** What is further away than this is not what somebody looks at. */
const FURTHEST = 100;

/** In whole micrometers, as the engine keeps them. A camera put here sees exactly the same. */
const tidy = (x: number) => Math.round(x * 1e6) / 1e6;

function at(middle: Point, far: number, [x = 0, y = 0]: number[], old: Eye): Around {
  const q = turnOf([x, y, 0]);
  const forward = forwardOf(q);
  const p = middle.map((m, i) => tidy(m - far * (forward[i] ?? 0))) as Point;
  return { eye: { ...old, p, q }, middle, far };
}

/** The place on the floor in the middle of the picture, when there is one near enough. */
export function floorIn({ p, q }: Eye): { place: Point; far: number } | undefined {
  const forward = forwardOf(q);
  const far = -p[1] / forward[1];
  if (!(far > 0 && far <= FURTHEST)) return undefined;
  return { place: [p[0] + far * forward[0], 0, p[2] + far * forward[2]], far };
}

/** Only what makes a view, and nothing that follows from it. */
export const eyeOf = ({ p, q, lens, sensor, brighter }: Eye) => ({
  ...{ p, q, lens, sensor },
  // Without it, it is as bright as its scene says.
  ...(brighter && { brighter }),
});

/** The same look from a place on the ground: level, and as high as somebody's eyes. */
export const standing = (eye: Eye, [x, y, z]: Point): Eye => {
  const q = turnOf([0, anglesOf(eye.q)[1], 0]);
  return { ...eye, p: [tidy(x), tidy(y + defaults.value.new.eyes), tidy(z)], q };
};

/** From here on it goes around what is in the middle now. */
export function around(eye: Eye): Around {
  const floor = floorIn(eye);
  const far = floor?.far ?? 5;
  return { eye: eyeOf(eye), middle: floor?.place ?? ahead(eye.p, eye.q, far), far };
}

/** So much of a way there, from 0 to 1, that all before it is `good` too. */
function most(good: (much: number) => boolean): number {
  if (good(1)) return 1;
  let [much, step] = [0, 0.5];
  for (; step > 0.001; step /= 2) if (good(much + step)) much += step;
  return much;
}

const ahead = (p: Point, q: Eye["q"], far: number) =>
  p.map((x, i) => tidy(x + far * (forwardOf(q)[i] ?? 0))) as Point;

/** How low it can go. Whoever is in the ground already is there on purpose. */
const lowest = ({ p }: Eye, { ground = Number.NEGATIVE_INFINITY }: Limits) =>
  // Where the ground is comes out a little differently every time, and one can be there already.
  p[1] > ground ? Math.min(ground + NEAREST, p[1]) : Number.NEGATIVE_INFINITY;

/**
 * What somebody turns around who holds this. Around a place that is far behind everything a little
 * turn would leave nothing in the picture, so then it is one on the way there. Whoever holds the
 * bare ground means what stands on it, so there it is no deeper than the middle of it all.
 */
export function pivotOf(eye: Eye, held: Point, { all, ground }: Limits): Point {
  if (!all) return held;
  const { p } = eye;
  const way = held.map((x, i) => x - (p[i] ?? 0));
  const most = Math.hypot(...p.map((x, i) => x - (all.middle[i] ?? 0))) + all.near;
  const deep = aheadOf(eye, all.middle) / aheadOf(eye, held);
  const isGround = ground !== undefined && held[1] < ground + 0.001;
  const much = Math.min(most / Math.hypot(...way), isGround && deep > 0 ? deep : 1, 1);
  return much < 1 ? (p.map((x, i) => x + much * (way[i] ?? 0)) as Point) : held;
}

/**
 * After the hand went so many points of the screen to the right and down. It goes around `held`,
 * which stays where it is in the picture, or around what is in the middle.
 */
export function turned(
  { eye, middle, far }: Around,
  right: number,
  down: number,
  held = middle,
  limits: Limits = {},
): Around {
  const [x, y] = anglesOf(eye.q);
  const pixel = defaults.value.editor.hand.turn;
  const up = Math.min(Math.max(x - down * pixel, -89), 89) - x;
  const from = eye.p.map((p, i) => p - (held[i] ?? 0)) as Point;
  const own = rotated(turnOf([x, y, 0]), from, true);
  const to = (much: number) => {
    const q = turnOf([x + up * much, y - right * pixel, 0]);
    // Around the middle it stays just as far away, however often somebody turns.
    if (held === middle) return { q, p: ahead(middle, q, -far) };
    return { q, p: rotated(q, own).map((x, i) => tidy(x + (held[i] ?? 0))) as Point };
  };
  const low = lowest(eye, limits);
  const { p, q } = to(most((much) => to(much).p[1] >= low));
  const now = held === middle ? middle : ahead(p, q, far);
  return { eye: { ...eye, p, q }, middle: now, far };
}

/** After the wheel went so far, towards `to` or away from it. */
export function nearer(
  { eye, middle, far }: Around,
  wheel: number,
  to = middle,
  limits: Limits = {},
): Around {
  const way = to.map((x, i) => x - (eye.p[i] ?? 0)) as Point;
  const long = Math.hypot(...way);
  const next = Math.max(long * 1.001 ** wheel, Math.min(long, NEAREST));
  const by = long > 0 ? 1 - next / long : 0;
  const low = lowest(eye, limits);
  const p = eye.p.map((x, i) => tidy(x + by * (way[i] ?? 0))) as Point;
  p[1] = Math.max(p[1], low);
  const { all } = limits;
  const out = ({ p }: Pick<Eye, "p">) => Math.hypot(...p.map((x, i) => x - (all?.middle[i] ?? 0)));
  if (wheel > 0 && all && out({ p }) > Math.max(all.far, out(eye))) return { eye, middle, far };
  const less = Math.max(far * (1 - by), NEAREST);
  return { eye: { ...eye, p }, middle: ahead(p, eye.q, less), far: less };
}

/** How far ahead something is. */
export const aheadOf = ({ p, q }: Eye, at: Point) =>
  forwardOf(q).reduce((sum, x, i) => sum + x * ((at[i] ?? 0) - (p[i] ?? 0)), 0);

/** What is so many meters ahead, at a point of the picture. */
export const placeAt = ({ p, right, up, back }: Sight, [x, y]: Spot, far: number): Point =>
  p.map(
    (at, i) =>
      at + far * ((2 * x - 1) * (right[i] ?? 0) + (1 - 2 * y) * (up[i] ?? 0) - (back[i] ?? 0)),
  ) as Point;

/** After a hand drew the picture along by what is so far ahead, from one point of it to another. */
export function slid(
  { eye, middle, far }: Around,
  { right, up }: Sight,
  [from, to]: [Spot, Spot],
  deep = far,
  limits: Limits = {},
): Around {
  const [x, y] = [2 * deep * (from[0] - to[0]), 2 * deep * (to[1] - from[1])];
  const p = eye.p.map((at, i) => tidy(at + x * (right[i] ?? 0) + y * (up[i] ?? 0))) as Point;
  p[1] = Math.max(p[1], lowest(eye, limits));
  const by = p.map((at, i) => at - (eye.p[i] ?? 0));
  return { eye: { ...eye, p }, middle: middle.map((m, i) => m + (by[i] ?? 0)) as Point, far };
}

/** From so far away all is seen that is in a plan of this width, in the same direction. */
export const farFrom = (across: number, { right }: Sight) => across / (2 * Math.hypot(...right));

/** So that all of that is in the picture, in this direction. What is nearer is larger. */
export function fitted({ eye }: Around, middle: Point, far: number, q = eye.q): Around {
  const back = behind(far);
  return { eye: { ...eye, q, p: ahead(middle, q, -back) }, middle, far: back };
}

const behind = (far: number) => far * 1.2 + NEAREST;

/** In this direction, or from a little above when that would be from below the ground. */
export function notBelow(
  q: Eye["q"],
  middle: Point,
  far: number,
  { ground = Number.NEGATIVE_INFINITY }: Limits,
): Eye["q"] {
  if (ahead(middle, q, -behind(far))[1] >= ground + NEAREST) return q;
  const [down = 0] = defaults.value.editor.start.turn;
  return turnOf([down, anglesOf(q)[1], 0]);
}

let begun: { of: Defaults["editor"]["start"]; eye: Eye } | undefined;

/** Where a scene without a camera is seen from. It is the same object until that changes. */
export function beginning(): Eye {
  const of = defaults.value.editor.start;
  if (begun?.of !== of) {
    const { middle, far, turn, lens, sensor } = of;
    const old: Eye = { p: [0, 0, 0], q: [0, 0, 0, 1], lens, sensor: sensor as [number, number] };
    begun = { of, eye: at(middle as Point, far, turn, old).eye };
  }
  return begun.eye;
}
