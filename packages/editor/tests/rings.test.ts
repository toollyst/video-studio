import { expect, test } from "vitest";
import type { Point, Sight } from "../src/bridge/messages.ts";
import { type Spot, spotOf } from "../src/move/plane.ts";
import {
  FASTEST,
  growWith,
  inParts,
  inSteps,
  type Ring,
  SMALLEST,
  spinAt,
  spinsAt,
  turnWith,
} from "../src/move/rings.ts";

/** The same numbers every time. */
let seed = 61;
const between = (from: number, to: number) => {
  seed = (seed * 48271) % 2147483647;
  return from + ((to - from) * seed) / 2147483647;
};
const HEIGHT = 500;
const ASPECT = 1.78;

/** Somebody at `p` who looks at `at`, or a plan from above it. */
function sight(p: Point, at: Point, isPlan = false): Sight {
  const way = isPlan ? [0, 1, 0.0001] : [p[0] - at[0], p[1] - at[1], p[2] - at[2]];
  const long = Math.hypot(...way);
  const [x, y, z] = way.map((one) => one / long) as Point;
  const flat = Math.hypot(x, z) || 1;
  const high = 0.35;
  const right: Point = [(z / flat) * high * ASPECT, 0, (-x / flat) * high * ASPECT];
  const up: Point = [(-x * y * high) / flat, flat * high, (-z * y * high) / flat];
  const more = { q: [0, 0, 0, 1], lens: 35, sensor: [36, 20.25], back: [x, y, z] as Point };
  return { ...more, p, right, up, across: isPlan ? 20 : null } as Sight;
}
const somewhere = (): [Sight, Point] => {
  const at: Point = [between(-5, 5), between(0, 3), between(-5, 5)];
  const [turn, down, far] = [between(-3, 3), between(0.05, 1.45), between(3, 40)];
  const eye: Point = [
    at[0] + Math.sin(turn) * Math.cos(down) * far,
    at[1] + Math.sin(down) * far,
    at[2] + Math.cos(turn) * Math.cos(down) * far,
  ];
  return [sight(eye, at), at];
};
const ringOf = (from: Sight, at: Point, name = "y") => {
  const all = spinsAt(from, at, undefined, name !== "y", true);
  return all.find((one) => one.is === "turn" && one.name === name) as Ring;
};
/** Where a hand is that goes along the ring for y by so many degrees. */
const onRing = (from: Sight, at: Point, radius: number, degrees: number) => {
  const by = (degrees / 180) * Math.PI;
  return spotOf(from, [
    at[0] + Math.cos(by) * radius,
    at[1],
    at[2] - Math.sin(by) * radius,
  ]) as Spot;
};

test("a hand that goes along a ring turns it exactly so far, and more than once around", () => {
  let [most, seen] = [0, 0];
  for (let round = 0; round < 200; round++) {
    const [from, at] = somewhere();
    const ring = ringOf(from, at);
    // Seen from its edge a hand cannot go along it.
    if (Math.abs(from.back[1]) < 0.3) continue;
    seen++;
    const [begin, sign] = [between(0, 360), round % 2 ? 1 : -1];
    const start = onRing(from, at, ring.radius, begin);
    for (const wanted of [90, 900]) {
      const by = turnWith(from, { is: ring, at, height: HEIGHT }, start);
      let is = 0;
      for (let far = 3; far <= wanted; far += 3)
        is = by(onRing(from, at, ring.radius * between(0.8, 1.3), begin + sign * far));
      is = by(onRing(from, at, ring.radius, begin + sign * wanted));
      most = Math.max(most, Math.abs(is - sign * wanted));
    }
  }
  expect(seen).toBeGreaterThan(120);
  expect(most).toBeLessThan(0.1);
});

test("nothing jumps, from wherever it is seen and wherever the hand goes", () => {
  let thin = 0;
  for (let round = 0; round < 2000; round++) {
    const [from, at] = somewhere();
    if (Math.abs(from.back[1]) < Math.sin(Math.PI / 12)) thin++;
    const ring = ringOf(from, at, ["y", "x", "z"][round % 3]);
    let hand = ring.spots[round % ring.spots.length] as Spot;
    const by = turnWith(from, { is: ring, at, height: HEIGHT }, hand);
    let last = 0;
    for (let step = 0; step < 5; step++) {
      // Also right through the middle, and far away.
      const next: Spot = [between(-0.2, 1.2), between(-0.2, 1.2)];
      const far = Math.hypot((next[0] - hand[0]) * ASPECT, next[1] - hand[1]) * HEIGHT;
      const is = by(next);
      expect(Number.isFinite(is)).toBe(true);
      expect(Math.abs(is - last)).toBeLessThanOrEqual(FASTEST * far + 1e-9);
      [hand, last] = [next, is];
    }
  }
  expect(thin).toBeGreaterThan(100);
});

test("a ring that is seen from its edge goes with the way on the screen", () => {
  const at: Point = [0, 1, 0];
  const from = sight([0, 1.2, 8], at);
  const ring = ringOf(from, at);
  const middle = spotOf(from, at) as Spot;
  const by = turnWith(from, { is: ring, at, height: HEIGHT }, middle);
  // Its front goes to the right with a hand that goes there, which turns it counterclockwise.
  const [a, b] = [by([middle[0] + 0.05, middle[1]]), by([middle[0] + 0.1, middle[1]])];
  expect(a).toBeGreaterThan(20);
  expect(b).toBeCloseTo(2 * a, 6);
  expect(by(middle)).toBeCloseTo(0, 6);
});

test("steps come to whole ones, and to them exactly", () => {
  for (let round = 0; round < 1000; round++) {
    const is = Math.round(between(-900, 900) * 100) / 100;
    const to = is + inSteps(between(-900, 900), is);
    expect(Math.abs(to / 15 - Math.round(to / 15))).toBeLessThan(1e-12);
    expect(Math.abs(inSteps(between(-900, 900)) % 15)).toBe(0);
  }
  expect([inParts(1.26), inParts(0.001), inParts(2)]).toEqual([1.3, 0.1, 2]);
});

test("a size is never nothing, and twice as far away is twice as large", () => {
  for (let round = 0; round < 2000; round++) {
    const [from, at] = somewhere();
    const all = spinsAt(from, at, undefined, round % 2 === 0, true);
    const squares = all.flatMap((one) => (one.is === "size" ? [one] : []));
    expect(squares).toHaveLength(round % 2 ? 1 : 3);
    const square = squares[round % squares.length];
    if (!square) continue;
    expect(spinAt(all, square.at, ASPECT, 7 / HEIGHT)?.is).toBe("size");
    const by = growWith(from, { at }, square.at);
    const middle = spotOf(from, at) as Spot;
    const [x, y] = [square.at[0] - middle[0], square.at[1] - middle[1]];
    expect(by([middle[0] + 2 * x, middle[1] + 2 * y])).toBe(2);
    expect(by(square.at)).toBe(1);
    const some = by([between(-2, 3), between(-2, 3)]);
    expect(some).toBeGreaterThanOrEqual(SMALLEST);
    expect(some).toBeLessThan(1000);
  }
});

test("a press takes the ring it is on, and nothing beside it", () => {
  const at: Point = [0, 1, 0];
  const from = sight([3, 4, 8], at);
  const all = spinsAt(from, at, undefined, true, true);
  for (const one of all) {
    if (one.is !== "turn") continue;
    const spot = one.spots[7] as Spot;
    expect(spinAt(all, spot, ASPECT, 7 / HEIGHT)).toBe(one);
  }
  expect(spinAt(all, [0.02, 0.02], ASPECT, 7 / HEIGHT)).toBeUndefined();
  expect(spinsAt(from, at, undefined, false, false)).toHaveLength(1);
});
