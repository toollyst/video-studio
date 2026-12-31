import { expect, test } from "vitest";
import { type Rate, startOf } from "../src/bridge/time.ts";
import { meet, othersIn } from "../src/timeline/meet.ts";

const RATE: Rate = [24, 1];
const FRAME = startOf(1, RATE);

test("what is near is met, and otherwise the nearest frame", () => {
  let seed = 88;
  const random = (below: number) => {
    seed = (seed * 48_271) % 2_147_483_647;
    return seed % below;
  };
  // 8 pixels of a film of a minute in a place of 1,200 of them.
  const reach = (8 / 1200) * startOf(1440, RATE);
  for (let n = 0; n < 200; n++) {
    const others = [1, 2, 3].map(() => random(startOf(1440, RATE)));
    const goal = others[random(3)] ?? 0;
    const its = [random(startOf(1440, RATE))];
    const by = goal - (its[0] ?? 0) + random(2 * reach) - reach;
    const is = meet(by, its, others, reach, RATE);
    const far = (at: number) => Math.abs((its[0] ?? 0) + by - at);
    expect(is?.met).toBe(true);
    expect(far(is?.at ?? 0)).toBe(Math.min(...others.map(far)));
  }
  expect(meet(FRAME * 0.4, [FRAME], [FRAME * 5], FRAME, RATE)).toEqual({
    ...{ ref: 0, at: FRAME, met: false },
  });
  expect(meet(1, [], [1], 9, RATE)).toBeUndefined();
});

test("any moment of what is dragged can meet another one, and the first of two near ones", () => {
  const its = [0, 10 * FRAME, 30 * FRAME];
  // The last of them comes nearest.
  const is = meet(2 * FRAME, its, [5 * FRAME, 32.5 * FRAME], 4 * FRAME, RATE);
  expect(is).toEqual({ ref: 2, at: 32.5 * FRAME, met: true });
  expect(meet(0, [10], [12, 8, 12], 4, RATE)).toEqual({ ref: 0, at: 12, met: true });
});

test("nothing meets what goes along with it", () => {
  const mark = (placement: string, at: number, until: number | null = null) => ({
    ...{ at, until, placement, shot: null, t: at, point: null, n: null, passes: false },
  });
  const row = (placement: string, ...marks: ReturnType<typeof mark>[]) => ({
    ...{ placement, scene: "", bars: [], ends: null, marks, of: marks.length },
  });
  const said = {
    rows: [row("a", mark("a", 1, 2)), row("b", mark("b", 3, 4), mark("b", 5))],
    cameras: { bars: [], marks: [mark("c", 6)], of: 1 },
    ...{ first: 0, all: 2, more: 0, found: [], used: [{ shot: "", from: 10, to: 19 }] },
  };
  expect(othersIn(said, 0, [7], ["a"])).toEqual([0, 7, 10, 20, 3, 5, 6, 4]);
  expect(othersIn(said, 0, [], ["b", "c"])).toEqual([0, 10, 20, 1, 2]);
});
