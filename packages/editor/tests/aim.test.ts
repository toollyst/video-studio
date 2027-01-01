import { describe, expect, test } from "vitest";
import {
  type Aimed,
  around,
  depthOf,
  dollied,
  leaned,
  type Mover,
  nearer,
  nudged,
  STOPS,
  type Start,
  saidOf,
  shifted,
  turned,
  turnOfAimed,
  zoomed,
} from "../src/aim/aim.ts";
import { anglesOf, forwardOf, turnOf } from "../src/angles.ts";
import type { Point, Sight, Turn } from "../src/bridge/messages.ts";
import { meets, type Spot, spotOf } from "../src/move/plane.ts";

/** Where a direction points after a turn. */
function after(q: Turn, [x, y, z]: Point): Point {
  const back = forwardOf(q).map((x) => -x) as Point;
  const [a, b, c, d] = q;
  const right: Point = [1 - 2 * (b * b + c * c), 2 * (a * b + c * d), 2 * (a * c - b * d)];
  const up: Point = [2 * (a * b - c * d), 1 - 2 * (a * a + c * c), 2 * (b * c + a * d)];
  return [0, 1, 2].map((i) => (right[i] ?? 0) * x + (up[i] ?? 0) * y + (back[i] ?? 0) * z) as Point;
}

function sightOf({ p, e, lens }: Aimed): Sight {
  const q = turnOf(e);
  const sensor: [number, number] = [36, 20.25];
  const [wide, high] = sensor.map((x) => x / 2 / lens) as Spot;
  return {
    ...{ p, q, lens, sensor, across: null, brighter: 0 },
    right: after(q, [wide, 0, 0]),
    up: after(q, [0, high, 0]),
    back: after(q, [0, 0, 1]),
  };
}

const start = (is: Aimed, spot: Spot = [0.5, 0.5], hit?: Point): Start => ({
  ...{ sight: sightOf(is), is, spot, hit },
});
const AT: Aimed = { p: [0, 1.6, 5], e: [0, 0, 0], lens: 35 };

/** Always the same numbers, from 0 to 1. */
function dice(seed: number) {
  let is = seed;
  return () => {
    is = (is * 1103515245 + 12345) % 2147483648;
    return is / 2147483648;
  };
}
/** How high its own right side points, which is nothing as long as it is level. */
const leans = (q: Turn) => Math.asin(after(q, [1, 0, 0])[1]) * (180 / Math.PI);

describe("aiming", () => {
  test("ten thousand drags leave the horizon level, and nothing leaps", () => {
    const any = dice(70);
    let is = AT;
    let steps = 0;
    for (let i = 0; i < 10_000; i++) {
      const kind = any();
      const spot: Spot = [any(), any()];
      const from = start(is, spot);
      const [x, y] = [any() - 0.5, any() - 0.5];
      let last = is;
      // In between it goes through every step of the hand.
      for (let part = 1; part <= 4; part++) {
        const to: Spot = [spot[0] + (x * part) / 4, spot[1] + (y * part) / 4];
        last = is;
        is =
          kind < 0.4
            ? turned(from, to)
            : kind < 0.7
              ? around(from, x * part * 100, y * part * 100)
              : kind < 0.85
                ? shifted(from, to)
                : nudged(from, "turn", x * 40 * part, y * 40 * part);
        const q = turnOfAimed(is);
        expect(Math.abs(leans(q))).toBeLessThan(1e-6);
        // What it says it does is what is seen, also straight up and down.
        const [a, b] = [forwardOf(q), forwardOf(turnOfAimed(last))];
        const far = Math.hypot(...a.map((x, i) => x - (b[i] ?? 0)));
        expect(far).toBeLessThan(2.1);
        steps++;
      }
      expect(Math.abs(is.e[0])).toBeLessThanOrEqual(90);
      expect(Math.abs(anglesOf(turnOfAimed(is))[2])).toBeLessThan(1e-6);
    }
    expect(steps).toBe(40_000);
  });

  test("what is under the hand stays under it when the camera goes to the side", () => {
    const any = dice(3);
    for (let i = 0; i < 500; i++) {
      const e: Point = [any() * 120 - 60, any() * 360 - 180, any() * 40 - 20];
      const is: Aimed = { p: [any() * 9, any() * 3, any() * 9], e, lens: 18 + any() * 100 };
      const spot: Spot = [any(), any()];
      const { sight } = start(is);
      const plane = { through: is.p.map((x, i) => x - 4 * (sight.back[i] ?? 0)) as Point };
      const hit = meets(sight, { ...plane, normal: sight.back }, spot) as Point;
      const to: Spot = [any() * 2 - 0.5, any() * 2 - 0.5];
      const seen = spotOf(sightOf(shifted(start(is, spot, hit), to)), hit) as Spot;
      expect(Math.hypot(seen[0] - to[0], seen[1] - to[1])).toBeLessThan(1e-5);
    }
  });

  test("what is pressed stays under the hand when the camera turns", () => {
    const any = dice(12);
    const near = (a: Spot, b: Spot) => Math.hypot(a[0] - b[0], a[1] - b[1]);
    const cases = Array.from({ length: 2000 }, (): [Point, number, Spot, Spot] => {
      const e: Point = [any() * 70 - 35, any() * 360 - 180, any() < 0.5 ? 0 : any() * 60 - 30];
      return [e, 24 + any() * 100, [any(), any()], [any(), any()]];
    });
    // The two of the report.
    cases.push([[5, -8, 0], 35, [0.3, 0.7], [0.3 - 90 / 487, 0.7 + 40 / 274]]);
    cases.push([[5, -8, 0], 35, [0.5, 0.6], [0.5 + 130 / 487, 0.6 - 50 / 274]]);
    for (const [e, lens, spot, to] of cases) {
      const from = start({ p: [1, 2, 8], e, lens }, spot);
      const { sight } = from;
      const plane = { through: from.is.p.map((x, i) => x - 4 * (sight.back[i] ?? 0)) as Point };
      const pressed = meets(sight, { ...plane, normal: sight.back }, spot) as Point;
      const is = turned(from, to);
      expect(near(spotOf(sightOf(is), pressed) as Spot, to)).toBeLessThan(1e-6);
      expect(is.e[2]).toBe(e[2]);
      // The shorter way around.
      expect(Math.abs(is.e[1] - e[1])).toBeLessThanOrEqual(180);
    }
    // Where nothing was dragged nothing changes.
    const { e } = turned(start(AT, [0.2, 0.9]), [0.2, 0.9]);
    expect(Math.hypot(...e)).toBeLessThan(1e-9);
  });

  test("near to straight up and down a small step of the hand is a small turn", () => {
    const any = dice(5);
    for (let i = 0; i < 300; i++) {
      const up = (any() < 0.5 ? -1 : 1) * (60 + any() * 30);
      const is: Aimed = { ...AT, e: [up, any() * 360 - 180, 0], lens: 24 };
      const spot: Spot = [any(), any()];
      const from = start(is, spot);
      const way: Spot = [any() * 1.2 - 0.1 - spot[0], any() * 1.2 - 0.1 - spot[1]];
      let last = is;
      for (let step = 1; step <= 400; step++) {
        const to: Spot = [spot[0] + (way[0] * step) / 400, spot[1] + (way[1] * step) / 400];
        const now = turned(from, to);
        const [a, b] = [forwardOf(turnOfAimed(now)), forwardOf(turnOfAimed(last))];
        expect(Math.hypot(...a.map((x, i) => x - (b[i] ?? 0)))).toBeLessThan(0.02);
        expect(Math.abs(now.e[0])).toBeLessThanOrEqual(90);
        last = now;
      }
    }
  });

  test("a thousand turns of the wheel do not go into a wall", () => {
    const any = dice(9);
    const hit: Point = [1, 1, -2];
    let is = AT;
    let inside = 0;
    const { back } = sightOf(AT);
    for (let i = 0; i < 1000; i++) {
      const by = -any() * 400;
      is = nearer(start(is, [0.6, 0.6], hit), by);
      if (is.p[2] < hit[2]) inside++;
      const ahead = is.p.reduce((sum, x, i) => sum + (x - (hit[i] ?? 0)) * (back[i] ?? 0), 0);
      expect(ahead).toBeGreaterThan(STOPS - 1e-5);
    }
    expect(inside).toBe(0);
    // Back again it goes away from it, and through it when that is what somebody wants.
    expect(nearer(start(is, [0.6, 0.6], hit), 500).p[2]).toBeGreaterThan(is.p[2]);
    expect(nearer(start(is, [0.6, 0.6], hit), -500, true).p[2]).toBeLessThan(hit[2]);
  });

  test("around something keeps it in the middle and as far away", () => {
    const hit: Point = [0, 1.6, 1];
    const is = around(start(AT, [0.5, 0.5], hit), 100, 40);
    const [x = 0, y = 0] = spotOf(sightOf(is), hit) ?? [];
    expect([x, y].every((at) => Math.abs(at - 0.5) < 1e-5)).toBe(true);
    expect(Math.hypot(...is.p.map((x, i) => x - (hit[i] ?? 0)))).toBeCloseTo(4, 5);
  });

  test("a lens and a lean have their ends", () => {
    expect(zoomed(start(AT), -1e6).lens).toBe(1000);
    expect(zoomed(start(AT), 1e6).lens).toBe(8);
    expect(zoomed(start(AT), 0).lens).toBe(35);
    // One that was made longer elsewhere stays so.
    expect(zoomed(start({ ...AT, lens: 2000 }), -5).lens).toBe(2000);
    expect(leaned(start(AT), 50).e).toEqual([0, 0, 10]);
    expect(leaned(start({ ...AT, e: [0, 0, 10] }), -49).e).toEqual([0, 0, 0]);
  });

  test("how far away it is counts along the way that it looks", () => {
    const { sight } = start(AT);
    const [x, y, z] = AT.p;
    expect(depthOf(sight, [x + 4, y - 1, z - 3])).toBeCloseTo(3, 9);
  });

  test("keys go one step", () => {
    const go = (tool: Mover, right: number, up: number) => nudged(start(AT), tool, right, up);
    expect(go("turn", 1, 0).e).toEqual([0, -1, 0]);
    expect(go("shift", 1, 1).p.map((x) => Number(x.toFixed(6)))).toEqual([0.1, 1.7, 5]);
    expect(go("nearer", 0, 1).p[2]).toBeLessThan(5);
    expect(go("lean", 1, 0).e[2]).toBe(-1);
  });

  test("it says how it stands", () => {
    expect(saidOf({ p: [0, 1.55, 0], e: [-3, 0, 0], lens: 35 }, 2.4)).toBe(
      "1.55 m high · 3° down · 2.4 m to the middle · 35 mm",
    );
    expect(saidOf({ ...AT, e: [0, 0, 5] })).toBe("1.6 m high · level ahead · 35 mm · leans 5°");
  });

  test("what is in the middle stays as large with every lens", () => {
    const any = dice(71);
    for (let i = 0; i < 1000; i++) {
      const e: Point = [any() * 160 - 80, any() * 360, any() * 20 - 10];
      const is: Aimed = { p: [any(), any(), any()], e, lens: 24 };
      const forward = forwardOf(turnOf(e));
      const far = 0.5 + any() * 50;
      const hit = is.p.map((x, at) => x + far * (forward[at] ?? 0)) as Point;
      const begun = start(is, [any(), any()], hit);
      const to = dollied(begun, (any() - 0.5) * 4000);
      const now = Math.hypot(...to.p.map((x, at) => x - (hit[at] ?? 0)));
      expect(Math.abs((to.lens * far) / (24 * now) - 1)).toBeLessThan(1e-4);
      expect(to.e).toEqual(e);
      expect(now).toBeGreaterThanOrEqual(STOPS - 1e-5);
      // It is behind the hand and never on the other side.
      const way = hit.reduce((sum, x, at) => sum + (x - (to.p[at] ?? 0)) * (forward[at] ?? 0), 0);
      expect(way).toBeGreaterThan(0);
    }
  });
});
test("away from something high it stops above the ground, and not when it may go through", () => {
  const up: Point = [0, 6, 0];
  for (const by of [200, 1000, 5000]) {
    const is = nearer(start(AT, [0.5, 0.1], up), by, false, 0);
    expect(is.p[1]).toBeGreaterThan(0.1);
    expect(is.p[2]).toBeGreaterThan(5);
    expect(nearer(start(AT, [0.5, 0.1], up), by, true, 0).p[1]).toBeLessThan(is.p[1] + 1e-6);
  }
  expect(nearer(start(AT, [0.5, 0.1], up), 5000, false, 0).p[1]).toBeCloseTo(0.11, 4);
  // One that is below it already can come and go.
  const low: Aimed = { ...AT, p: [0, -1, 5] };
  expect(nearer(start(low, [0.5, 0.1], up), 500, false, 0).p[1]).toBeLessThan(-1);
});
