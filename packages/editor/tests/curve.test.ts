import { expect, test } from "vitest";
import {
  downOf,
  groupsOf,
  idOf,
  keysOf,
  LANE,
  type Lane,
  type LaneKey,
  pathsOf,
  perPixel,
  rangeOf,
  round,
  widened,
} from "../src/timeline/curve.ts";
import { type Fold, gapAt, HIGH, rowAt, topOf } from "../src/timeline/folds.ts";

const key = (own: number, v: number[], more: Partial<LaneKey> = {}): LaneKey => ({
  ...{ placement: "pl_a", shot: null, at: own, t: own, own, n: own, among: 3, v, shape: "auto" },
  ...{ in: null, out: null, slow: 1, point: null, side: null, pace: null, most: null },
  marker: null,
  ...more,
});
const lane = (v: number[], each = 1, more: Partial<Lane> = {}): Lane => ({
  ...{ field: "at.s", kind: each > 1 ? "numbers" : "number", unit: "", keys: [], of: 0 },
  lines: [{ placement: "pl_a", shot: null, from: 0, to: 10, each, v }],
  ...more,
});

test("a row is where the unfolded ones above it leave room, and is found there again", () => {
  const all: Fold[][] = [
    [],
    [{ at: 0, high: 100 }],
    [
      { at: 3, high: 40 },
      { at: 1, high: 78 },
    ],
  ];
  for (const folds of all) {
    for (let n = 0; n < 8; n++) {
      const [top, next] = [topOf(folds, n), topOf(folds, n + 1)];
      expect(next - top).toBe(HIGH + (folds.find(({ at }) => at === n)?.high ?? 0));
      for (const y of [top, (top + next) / 2, next - 1]) expect(rowAt(folds, y)).toBe(n);
      expect(gapAt(folds, top + 1, 8)).toBe(n);
      expect(gapAt(folds, next - 1, 8)).toBe(n + 1);
    }
    expect(gapAt(folds, 1e6, 8)).toBe(8);
    expect(gapAt(folds, -50, 8)).toBe(0);
  }
});

test("a lane has room for its line and its keys, and for one that never changes", () => {
  expect(rangeOf(lane([1, 2, 3], 1, { keys: [key(0, [5])] }))).toEqual([1, 5]);
  expect(rangeOf(lane([1, 2], 1, { field: null, kind: "speed" }))).toEqual([0, 7.2]);
  expect(rangeOf(lane([4, 4]))).toEqual([2, 6]);
  expect(rangeOf(lane([0, 0]))).toEqual([-0.5, 0.5]);
  expect(rangeOf(lane([]))).toEqual([0, 1]);
  const range = [1, 5] as const;
  expect(downOf(range, 1) - downOf(range, 5)).toBeCloseTo(4 / perPixel(range));
  expect(downOf(range, 5)).toBeGreaterThan(0);
  expect(downOf(range, 1)).toBeLessThan(LANE);
});

test("a wheel leaves the value under it where it is", () => {
  const range = [1, 5] as const;
  for (const y of [0, 20, LANE]) {
    const there = range[1] - (y - downOf(range, 5)) * perPixel(range);
    const wide = widened(range, y, 3);
    expect(wide[1] - wide[0]).toBeCloseTo(12);
    expect(downOf(wide, there)).toBeCloseTo(y);
  }
  // It does not get so narrow that all of it is one number.
  expect(widened([1, 1 + 1e-9], 20, 0.001)).toEqual([1, 1 + 1e-9]);
});

test("a hand gives numbers that somebody would write", () => {
  expect(round(1.23456, 0.034)).toBe(1.23);
  expect(round(0.30000000000000004, 0.1)).toBe(0.3);
  expect(round(1234.5, 30)).toBe(1230);
  expect(round(7.4, 1)).toBe(7);
  expect(Object.is(round(-0.001, 0.1), 0)).toBe(true);
});

test("numbers that are the same are one line and one key", () => {
  const same = lane([1, 1, 1, 2, 2, 2], 3);
  expect(pathsOf(same, same.lines[0] as Lane["lines"][number], [1, 2])).toHaveLength(1);
  const other = lane([1, 1, 1, 2, 3, 2], 3);
  const paths = pathsOf(other, other.lines[0] as Lane["lines"][number], [1, 3]);
  expect(paths.map(({ axis }) => axis)).toEqual(["x", "y"]);
  expect(groupsOf(other, key(0, [2, 3, 2]))).toEqual([[0, 2], [1]]);
  expect(groupsOf({ ...other, kind: "color" }, key(0, [1, 0, 0]))).toEqual([[0, 1, 2]]);
});

test("a key stays the same one wherever it goes, until there are more or fewer of them", () => {
  const is = lane([1]);
  const one = key(5, [1], { n: 1 });
  expect(idOf(is, { ...one, own: 9, at: 9, v: [3] })).toBe(idOf(is, one));
  expect(idOf(is, { ...one, among: 4 })).not.toBe(idOf(is, one));
  const speed = { ...is, field: null };
  const picked = [
    { lane: is, key: one },
    { lane: is, key: key(9, [1]) },
    { lane: is, key: one },
    { lane: speed, key: one },
  ];
  expect(keysOf(picked)).toEqual([{ field: "at.s", at: [5, 9] }]);
});
