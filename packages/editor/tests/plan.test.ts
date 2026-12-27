import { expect, test } from "vitest";
import type { Point, Size } from "../src/bridge/messages.ts";
import { levelIn, meets, type Spot, spotOf } from "../src/move/plane.ts";
import {
  drawn,
  eyeOf,
  LEAST,
  LOWEST,
  MOST,
  moved,
  nearer,
  type Plan,
  sightOf,
  turned,
  zoomed,
} from "../src/plan/plan.ts";

let seed = 51;
const between = (from: number, to: number) => {
  seed = (seed * 48271) % 2147483647;
  return from + ((to - from) * seed) / 2147483647;
};
const shape: Size = [1920, 1080];
const far = (a: readonly number[], b: readonly number[]) =>
  Math.hypot(...a.map((x, i) => x - (b[i] ?? 0)));

/** Plans of a centimeter up to a hundred kilometers, from straight above up to nearly flat. */
const plans = Array.from({ length: 500 }, (_, i): Plan => {
  const across = LEAST * 10 ** between(0, 7);
  const place = () => between(-1, 1) * Math.min(across * 100, 10_000);
  const tilt = i % 5 === 0 ? 0 : between(0, LOWEST);
  return { middle: [place(), place(), place()], across, tilt, turn: between(-180, 180) };
});
const spot = (): Spot => [between(0, 1), between(0, 1)];
/** What is seen there at the height of the middle of the plan. */
function at(plan: Plan, spot: Spot): Point {
  const sight = sightOf(plan, shape);
  const met = meets(sight, { through: plan.middle, normal: levelIn(sight) }, spot);
  if (!met) throw new Error("nothing is met in a plan");
  return met;
}

/** A direction turned by x, y, z and w. */
function turnedBy([x, y, z, w]: [number, number, number, number], v: Point): Point {
  const cross = (a: Point, b: Point): Point => [
    a[1] * b[2] - a[2] * b[1],
    a[2] * b[0] - a[0] * b[2],
    a[0] * b[1] - a[1] * b[0],
  ];
  const t = cross([x, y, z], v);
  const u = cross([x, y, z], t);
  return [0, 1, 2].map((i) => (v[i] ?? 0) + 2 * (w * (t[i] ?? 0) + (u[i] ?? 0))) as Point;
}

test("a plan is seen where the engine is told that it is", () => {
  for (const plan of plans) {
    const { q } = eyeOf(plan);
    const { right, up, back } = sightOf(plan, shape);
    const [side, high] = [plan.across / 2, (plan.across / 2) * (1080 / 1920)];
    const own = [right.map((x) => x / side), up.map((x) => x / high), back];
    for (const [i, axis] of (
      [
        [1, 0, 0],
        [0, 1, 0],
        [0, 0, 1],
      ] as Point[]
    ).entries()) {
      expect(far(turnedBy(q, axis), own[i] ?? [])).toBeLessThan(1e-9);
    }
  }
});

test("a place in a plan and the point where it is seen belong together", () => {
  for (const plan of plans) {
    const sight = sightOf(plan, shape);
    for (let i = 0; i < 4; i++) {
      const seen = spot();
      const back = spotOf(sight, at(plan, seen));
      // Not half a point of a picture that is a thousand of them wide.
      expect(far(back ?? [], seen)).toBeLessThan(0.0005);
      // However high something is, it is straight below or above when seen from above.
      if (plan.tilt > 0) continue;
      const [x, y, z] = at(plan, seen);
      expect(far(spotOf(sight, [x, y + 1e4, z]) ?? [], seen)).toBeLessThan(0.0005);
    }
  }
});

test("what a hand holds stays under it when it draws the plan or makes it wider", () => {
  for (const plan of plans) {
    const [from, to] = [spot(), spot()];
    const was = at(plan, from);
    const after = spotOf(sightOf(drawn(plan, shape, from, to), shape), was);
    expect(far(after ?? [], to)).toBeLessThan(0.0005);
    const wheel = between(-900, 900);
    const near = nearer(plan, shape, wheel, from);
    expect(far(spotOf(sightOf(near, shape), was) ?? [], from)).toBeLessThan(0.0005);
    expect(near.across).toBeCloseTo(
      Math.min(Math.max(plan.across * 1.001 ** wheel, LEAST), MOST),
      6,
    );
  }
});

test("a plan has ends, and goes to the right and up as it is seen", () => {
  const plan: Plan = { middle: [1, 2, 3], across: 10, tilt: 0, turn: 0 };
  expect(zoomed(plan, shape, 1e9)).toEqual({ ...plan, across: MOST });
  expect(zoomed(plan, shape, 0).across).toBe(LEAST);
  expect(turned(plan, 0, 100).tilt).toBe(0);
  expect(turned(plan, 0, -1000).tilt).toBe(LOWEST);
  expect(moved(plan, 2, 0.5).middle).toEqual([3, 2, 2.5]);
  for (const one of plans) {
    const to = moved(one, 0.1 * one.across, 0.1 * one.across);
    const [x, y] = spotOf(sightOf(one, shape), to.middle) as Spot;
    expect(x).toBeCloseTo(0.6, 3);
    const seenFrom = Math.cos((one.tilt * Math.PI) / 180);
    expect(y).toBeCloseTo(0.5 - 0.1 * seenFrom * (1920 / 1080), 3);
  }
});
