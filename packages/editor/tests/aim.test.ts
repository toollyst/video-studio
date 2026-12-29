import { describe, expect, test } from "vitest";
import {
  type Aimed,
  around,
  dollied,
  leaned,
  nearer,
  nudged,
  STOPS,
  type Start,
  saidOf,
  shifted,
  type Tool,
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
    ...{ p, q, lens, sensor, across: null },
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

  test("a turn takes what is seen along with the hand", () => {
    const from = start(AT, [0.5, 0.5]);
    const hit: Point = [0, 1.6, -5];
    const [x = 0, y = 0] = spotOf(sightOf(turned(from, [0.6, 0.55])), hit) ?? [];
    expect(x).toBeCloseTo(0.6, 2);
    expect(y).toBeCloseTo(0.55, 2);
    // Also when it leans.
    const leaning: Aimed = { ...AT, e: [0, 0, 30] };
    const [a = 0, b = 0] = spotOf(sightOf(turned(start(leaning), [0.55, 0.45])), hit) ?? [];
    expect(a).toBeCloseTo(0.55, 2);
    expect(b).toBeCloseTo(0.45, 2);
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

  test("keys go one step", () => {
    const go = (tool: Tool, right: number, up: number) => nudged(start(AT), tool, right, up);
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
