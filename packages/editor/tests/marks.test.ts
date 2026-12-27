import { expect, test } from "vitest";
import type { Size } from "../src/bridge/messages.ts";
import { spotOf } from "../src/move/plane.ts";
import { gridOf, LINES, labelsOf, longOf, type Name } from "../src/plan/marks.ts";
import { LEAST, LOWEST, type Plan, sightOf } from "../src/plan/plan.ts";

let seed = 511;
const between = (from: number, to: number) => {
  seed = (seed * 48271) % 2147483647;
  return from + ((to - from) * seed) / 2147483647;
};
const shape: Size = [1920, 1080];

test("the lines on the floor are few, and as far from each other as is said", () => {
  let seen = 0;
  for (let i = 0; i < 2000; i += 1) {
    const across = LEAST * 10 ** between(0, 7);
    const place = () => between(-1, 1) * Math.min(across * 20, 10_000);
    const tilt = i % 4 === 0 ? 0 : between(0, LOWEST);
    const middle: Plan["middle"] = [place(), place() / 20, place()];
    const plan: Plan = { middle, across, tilt, turn: i % 8 === 0 ? 0 : between(-180, 180) };
    const sight = sightOf(plan, shape);
    const grid = gridOf(plan, sight);
    expect(grid === undefined).toBe(tilt > 84);
    if (!grid) continue;
    seen += 1;
    const { step, lines } = grid;
    expect(lines.length).toBeLessThanOrEqual(LINES + 2);
    expect(lines.length).toBeGreaterThan(1);
    expect(Math.log10(step) % 1).toBeCloseTo(0, 9);
    if (plan.tilt || plan.turn) continue;
    // From straight above the lines are upright or level, and a step is a step on the screen.
    const upright = lines.filter(({ is: [a, b] }) => Math.abs(a[0] - b[0]) < 1e-6);
    const at = upright.map(({ is }) => is[0][0]);
    for (const [n, x] of at.slice(1).entries()) {
      expect((x - (at[n] ?? 0)) * across).toBeCloseTo(step, 6 - Math.log10(across));
    }
    // One goes through a place that is so many steps away from the middle of the scene.
    const n = Math.round(middle[0] / step);
    const spot = spotOf(sight, [n * step, 0, middle[2]]);
    if (spot && spot[0] > 0 && spot[0] < 1) {
      expect(Math.min(...at.map((x) => Math.abs(x - spot[0])))).toBeLessThan(1e-6);
    }
  }
  expect(seen).toBeGreaterThan(1500);
});

test("a length is said without a point", () => {
  const all = [0.001, 0.01, 0.1, 1, 10, 100, 1000, 10_000].map(longOf);
  expect(all).toEqual(["1 mm", "1 cm", "10 cm", "1 m", "10 m", "100 m", "1 km", "10 km"]);
});

test("no name lies over another one, and the first ones are always there", () => {
  const wide = (name: string) => name.length * 6;
  // To ask for each of these millions would take longer than all the rest.
  let [outside, over] = [0, 0];
  for (let round = 0; round < 200; round += 1) {
    const size: Size = [between(200, 1600), between(120, 900)];
    const names = Array.from({ length: 200 }, (_, i): Name => {
      const name = "n".repeat(Math.ceil(between(1, 14)));
      return { id: `${i}`, name, at: [between(0, size[0]), between(0, size[1])] };
    });
    // The first one is far enough from every side.
    names[0] = { id: "0", name: "chosen", at: [size[0] / 2, size[1] / 2] };
    const labels = labelsOf(names, wide, 14, size);
    expect(labels[0]?.id).toBe("0");
    expect(labels.length).toBeGreaterThan(5);
    const boxes = labels.map(({ name, x, y }) => [x, y - 7, x + wide(name), y + 7] as const);
    for (const [i, [a, b, c, d]] of boxes.entries()) {
      if (!(a >= 0 && b >= 0 && c <= size[0] && d <= size[1])) outside += 1;
      for (const [e, f, g, h] of boxes.slice(0, i)) {
        if (!(c <= e || g <= a || d <= f || h <= b)) over += 1;
      }
    }
  }
  expect([outside, over]).toEqual([0, 0]);
});
