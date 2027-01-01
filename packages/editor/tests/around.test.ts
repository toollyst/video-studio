import { expect, test } from "vitest";
import { forwardOf, rotated, turnOf } from "../src/angles.ts";
import type { Eye, Point, Sight } from "../src/bridge/messages.ts";
import type { Spot } from "../src/move/plane.ts";
import { spotOf } from "../src/move/plane.ts";
import {
  type Around,
  around,
  farFrom,
  fitted,
  nearer,
  notBelow,
  pivotOf,
  placeAt,
  slid,
  turned,
} from "../src/view/around.ts";

const [WIDE, HIGH] = [36 / 2 / 35, 20.25 / 2 / 35];
const sightOf = ({ p, q }: Eye): Sight => ({
  ...{ p, q, lens: 35, sensor: [36, 20.25], across: null, brighter: 0 },
  right: rotated(q, [WIDE, 0, 0]),
  up: rotated(q, [0, HIGH, 0]),
  back: rotated(q, [0, 0, 1]),
});
const eye = (p: Point, up = 0, side = 0): Eye => ({
  ...{ p, q: turnOf([up, side, 0]), lens: 35, sensor: [36, 20.25] },
});

/** Always the same numbers, from 0 to 1. */
function dice(seed: number) {
  let is = seed;
  return () => {
    is = (is * 1103515245 + 12345) % 2147483648;
    return is / 2147483648;
  };
}
const nextTo = (a: Point, b: Point, far = 1e-3) =>
  expect(Math.hypot(...a.map((x, i) => x - (b[i] ?? 0)))).toBeLessThan(far);

test("a turn goes there and back", () => {
  const any = dice(1);
  for (let i = 0; i < 1000; i++) {
    const q = turnOf([any() * 360, any() * 360, any() * 360]);
    const p: Point = [any(), any(), any()];
    nextTo(rotated(q, rotated(q, p), true), p, 1e-12);
    nextTo(rotated(q, [0, 0, -1]), forwardOf(q), 1e-12);
  }
});

test("what a hand holds stays where it is in the picture, whatever the hand does", () => {
  const any = dice(2);
  for (let i = 0; i < 5000; i++) {
    const from = around(eye([any() * 9, 1 + any() * 5, any() * 9], any() * 60 - 40, any() * 360));
    const before = sightOf(from.eye);
    const spot: Spot = [any(), any()];
    const deep = 1 + any() * 20;
    const held = before.p.map(
      (x, n) =>
        x +
        deep *
          ((2 * spot[0] - 1) * (before.right[n] ?? 0) +
            (1 - 2 * spot[1]) * (before.up[n] ?? 0) -
            (before.back[n] ?? 0)),
    ) as Point;
    const at = (is: Around) => spotOf(sightOf(is.eye), held) ?? [9, 9];
    const same = (is: Around, to: Spot) => {
      expect(at(is)[0]).toBeCloseTo(to[0], 3);
      expect(at(is)[1]).toBeCloseTo(to[1], 3);
      // What it goes around later is in the middle.
      nextTo((spotOf(sightOf(is.eye), is.middle) ?? [9, 9]) as unknown as Point, [0.5, 0.5, 0]);
    };
    same(turned(from, any() * 200 - 100, any() * 100 - 50, held), spot);
    same(nearer(from, any() * 2000 - 1000, held), spot);
    const to: Spot = [any(), any()];
    same(slid(from, before, [spot, to], deep), to);
  }
});

test("nobody gets through the ground without wanting it", () => {
  const any = dice(3);
  let is = around(eye([0, 1.6, 6]));
  const height = 0.4;
  for (let i = 0; i < 20_000; i++) {
    const kind = any();
    const sight = sightOf(is.eye);
    // Where the ground is comes out a little differently every time.
    const limits = { ground: height + (any() - 0.5) * 2e-5 };
    if (kind < 0.4) is = turned(is, any() * 200 - 100, any() * 300 - 150, undefined, limits);
    else if (kind < 0.7) is = nearer(is, any() * 600 - 300, undefined, limits);
    else
      is = slid(
        is,
        sight,
        [
          [any(), any()],
          [any(), any()],
        ],
        undefined,
        limits,
      );
    expect(is.eye.p[1]).toBeGreaterThan(height + 0.1);
  }
  const low = around(eye([0, 1.6, 6], -10));
  const under = turned(low, 0, -200);
  expect(under.eye.p[1]).toBeLessThan(0);
  // From there every way is open again.
  expect(turned(under, 0, 20, undefined, { ground: 0 }).eye.p).not.toEqual(under.eye.p);
});

test("nobody turns around what is far behind everything", () => {
  const limits = { ground: 0, all: { middle: [0, 0.5, 0] as Point, near: 5, far: 50 } };
  const from = around(eye([0, 1.6, 6], -10));
  const far: Point = [-60, 0, -200];
  const pivot = pivotOf(from.eye, far, limits);
  // It is in the same direction, and below the hand all the same.
  const spot = (at: Point, is = from) => spotOf(sightOf(is.eye), at) ?? [];
  for (const i of [0, 1]) expect(spot(pivot)[i]).toBeCloseTo(spot(far)[i] ?? Number.NaN, 9);
  const is = turned(from, 0, 120, pivot, limits);
  for (const i of [0, 1]) expect(spot(pivot, is)[i]).toBeCloseTo(spot(far)[i] ?? Number.NaN, 4);
  const [x = 0, y = 0] = spot([0, 0.5, 0], is);
  expect(
    [x, y].every((one) => one > 0 && one < 1),
    `${x} ${y}`,
  ).toBe(true);
  // What is here stays what somebody holds.
  const near: Point = [1, 0, 2];
  expect(pivotOf(from.eye, near, limits)).toBe(near);
  expect(pivotOf(from.eye, far, {})).toBe(far);
});

test("the bare ground behind a thing turns the picture, and the thing stays in it", () => {
  const limits = { ground: 0, all: { middle: [0, 0.5, 0] as Point, near: 12, far: 120 } };
  const gone: string[] = [];
  for (const [height, up] of [
    [1.6, -5],
    [1.6, -10],
    [2.7, -20],
  ] as const) {
    const from = around(eye([0, height, 7], up));
    const see = sightOf(from.eye);
    for (const down of [40, 80, 120, 200, -60]) {
      for (const x of [0.2, 0.5, 0.8]) {
        const near = placeAt(see, [x, 0.6], 1);
        // Where that is on the ground, or as far as it can be seen.
        const drop = height - near[1];
        const far = Math.min(drop > 0 ? height / drop : 900, 900);
        const held = near.map((at, i) => (see.p[i] ?? 0) + far * (at - (see.p[i] ?? 0))) as Point;
        const is = turned(from, 0, down, pivotOf(from.eye, held, limits), limits);
        const spot = spotOf(sightOf(is.eye), [0, 0.5, 0]) ?? [];
        const isIn = spot.length === 2 && spot.every((one) => one > 0 && one < 1);
        if (!isIn) gone.push(`${height} m, ${up}, at ${x}, pulled by ${down}: ${spot}`);
      }
    }
  }
  expect(gone).toEqual([]);
});

test("whoever looks for all of it never ends below the ground", () => {
  const up = around(eye([0, 1.6, 6], 8, 30));
  const is = fitted(up, [0, 2, 0], 40, notBelow(up.eye.q, [0, 2, 0], 40, { ground: 0 }));
  expect(is.eye.p[1]).toBeGreaterThan(2);
  const [x = 0, y = 0] = spotOf(sightOf(is.eye), [0, 2, 0]) ?? [];
  expect([x, y]).toEqual([expect.closeTo(0.5, 4), expect.closeTo(0.5, 4)]);
  // From above it is seen in the same direction as before.
  const { q } = eye([0, 9, 6], -30, 30);
  expect(notBelow(q, [0, 2, 0], 40, { ground: 0 })).toBe(q);
});

test("the wheel stops where hardly anything is seen any more, and comes back from there", () => {
  const all = { middle: [0, 0, 0] as Point, near: 10, far: 100 };
  let is = around(eye([0, 1.6, 6], -10));
  for (let i = 0; i < 200; i++) is = nearer(is, 120, undefined, { all });
  const far = Math.hypot(...is.eye.p);
  expect(far).toBeGreaterThan(80);
  expect(far).toBeLessThan(120);
  expect(Math.hypot(...nearer(is, -120, undefined, { all }).eye.p)).toBeLessThan(far);
  // Whoever is further away than that already can still move.
  const gone = around(eye([0, 1.6, 600]));
  expect(nearer(gone, -120, undefined, { all }).eye.p[2]).toBeLessThan(600);
  expect(turned(gone, 50, 0, undefined, { all }).eye.p).not.toEqual(gone.eye.p);
});

test("all that is in a plan of some width is in the picture", () => {
  const from = around(eye([3, 2, 9], -20, 30));
  const sight = sightOf(from.eye);
  const is = fitted(from, [1, 2, 3], farFrom(10, sight));
  const now = sightOf(is.eye);
  for (const side of [-1, 1]) {
    const at = [1, 2, 3].map((x, i) => x + (side * 5 * (now.right[i] ?? 0)) / WIDE) as Point;
    const [x = 0, y = 0] = spotOf(now, at) ?? [];
    expect(x).toBeGreaterThan(0.02);
    expect(x).toBeLessThan(0.98);
    expect(y).toBeCloseTo(0.5, 3);
  }
});
