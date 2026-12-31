import { expect, test } from "vitest";
import type { Point, Sight } from "../src/bridge/messages.ts";
import { axisOf, handleAt, handlesAt, pullBy } from "../src/move/handles.ts";
import { type Spot, spotOf } from "../src/move/plane.ts";

/** The same numbers every time. */
let seed = 59;
const between = (from: number, to: number) => {
  seed = (seed * 48271) % 2147483647;
  return from + ((to - from) * seed) / 2147483647;
};
const dot = (a: Point, b: Point) => a[0] * b[0] + a[1] * b[1] + a[2] * b[2];
const add = (a: Point, b: Point): Point => [a[0] + b[0], a[1] + b[1], a[2] + b[2]];

/** A picture that is 1.78 times as wide as high and shows about 40° of the world, or a plan. */
function sight(p: Point, turn: number, down: number, isPlan: boolean): Sight {
  const [s, c, u, v] = [Math.sin(turn), Math.cos(turn), Math.sin(down), Math.cos(down)];
  const high = isPlan ? between(1, 40) : between(0.1, 0.6);
  const wide = high * 1.78;
  return {
    ...{
      p,
      q: [0, 0, 0, 1],
      lens: 35,
      sensor: [36, 20.25],
      across: isPlan ? wide * 2 : null,
      brighter: 0,
    },
    right: [c * wide, 0, -s * wide],
    up: [-s * u * high, v * high, -c * u * high],
    back: [s * v, u, c * v],
  };
}

test("nothing jumps, from wherever it is seen and wherever the hand goes", () => {
  const seen = { along: 0, arrows: 0, squares: 0 };
  for (let round = 0; round < 2000; round++) {
    const isPlan = round % 10 === 0;
    // Every tenth one looks nearly along an axis.
    const [turn, down] =
      round % 10 < 2 ? [between(-0.1, 0.1), 1.5] : [between(-3, 3), between(-1.5, 1.5)];
    const eye: Point = [between(-20, 20), between(-5, 20), between(-20, 20)];
    const from = sight(eye, turn, down, isPlan);
    const [aside, high, ahead] = [between(-0.8, 0.8), between(-0.8, 0.8), between(0.5, 60)];
    const deep = isPlan ? 1 : ahead;
    const at = from.p.map(
      (x, i) =>
        x +
        ((from.right[i] ?? 0) * aside + (from.up[i] ?? 0) * high) * deep -
        (from.back[i] ?? 0) * ahead,
    ) as Point;
    const handles = handlesAt(from, at, true);
    expect(handles.length).toBeGreaterThanOrEqual(3);
    const handle = handles[round % handles.length];
    if (!handle) continue;
    const { name, spots, isAlong } = handle;
    const [a, b] = [spots[0], spots[spots.length - (name.length > 1 ? 2 : 1)]] as [Spot, Spot];
    const start: Spot = [(a[0] + b[0]) / 2, (a[1] + b[1]) / 2];
    seen[isAlong ? "along" : name.length > 1 ? "squares" : "arrows"] += 1;
    expect(handleAt(handles, start, 1.78, 0.01)).toBeDefined();
    const pull = pullBy(from, at, handle, start);
    expect(Math.hypot(...(pull(start) as Point))).toBeLessThan(1e-9);

    const is = axisOf(name);
    const middle = spotOf(from, at) as Spot;
    const pressed = add(at, pullBy(from, at, handle, middle)(start) ?? [0, 0, 0]);
    const line: Spot = [(b[0] - a[0]) * 1.78, b[1] - a[1]];
    const long = Math.hypot(...line);
    line[0] /= long;
    line[1] /= long;
    const away = isPlan
      ? 2 * Math.hypot(...from.up)
      : Math.hypot(...at.map((x, i) => x - (eye[i] ?? 0)));
    let hand = start;
    for (let step = 0; step < 20; step++) {
      hand = [hand[0] + between(-0.2, 0.2), hand[1] + between(-0.2, 0.2)];
      const by = pull(hand);
      if (!by) {
        expect(name.length).toBe(2);
        continue;
      }
      expect(by.every(Number.isFinite)).toBe(true);
      const far = Math.hypot(...by);
      expect(far).toBeLessThanOrEqual(10.001 * away);
      if ("flat" in is) expect(Math.abs(dot(by, is.flat as Point))).toBeLessThan(1e-6 * far + 1e-9);
      else
        expect(Math.abs(Math.abs(dot(by, is.along as Point)) - far)).toBeLessThan(
          1e-9 * far + 1e-12,
        );
      const all = add(pressed, by).map((x, i) => x - (at[i] ?? 0));
      if (isAlong || Math.max(far, Math.hypot(...all)) > 9.99 * away) continue;
      // What was pressed is still under the hand, or as far along the picture of its axis.
      const now = spotOf(from, add(pressed, by));
      if (!now) continue;
      const off: Spot = [(now[0] - hand[0]) * 1.78, now[1] - hand[1]];
      if (name.length > 1) expect(Math.hypot(...off)).toBeLessThan(1e-6);
      else expect(Math.abs(off[0] * line[0] + off[1] * line[1])).toBeLessThan(1e-6);
    }
  }
  expect(Math.min(seen.along, seen.arrows, seen.squares)).toBeGreaterThan(100);
});

test("an arrow is as long however far away it is, and goes up with the hand from above too", () => {
  const long = (away: number) => {
    const from = sight([0, 0, 0], 0, 0, false);
    const [up] = handlesAt({ ...from, up: [0, 0.3, 0] }, [0, 0, -away], false);
    const [a, b] = up?.spots ?? [];
    return a && b ? a[1] - b[1] : 0;
  };
  expect(long(3)).toBeCloseTo(long(300), 9);
  expect(long(3)).toBeCloseTo((1 / 7) * 0.75, 9);
  const above = sight([0, 10, 0], 0, Math.PI / 2, true);
  expect(handlesAt(above, [0, 1, 0], false)).toEqual([]);
  const up = handlesAt(above, [0, 1, 0], true).find(({ name }) => name === "y");
  expect(up).toMatchObject({ name: "y", isAlong: true });
  const [, tip] = up?.spots ?? [];
  if (!up || !tip) throw new Error("no arrow");
  expect(pullBy(above, [0, 1, 0], up, tip)([tip[0], tip[1] - 0.1])?.[1]).toBeGreaterThan(0);
});
