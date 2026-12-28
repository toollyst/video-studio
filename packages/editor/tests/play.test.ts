import { expect, test } from "vitest";
import type { FilmFrames } from "../src/bridge/messages.ts";
import { startOf } from "../src/bridge/time.ts";
import { ALL, faster, nextOf, partWith, shotStart } from "../src/timeline/play.ts";

const shots = [
  [0, 58],
  [58, 0],
  [58, 38],
].map(([first = 0, frames = 0], at) => {
  return { shot: `sh_${at}`, start: 0, first, frames, before: 0, jump: null };
});
const film: FilmFrames = {
  fps: [24, 1],
  length: 0,
  frames: 96,
  shots,
  goesOn: null,
  lastShotAuto: false,
};

test("each press makes it twice as fast, and the other way begins anew", () => {
  const presses = (rate: number, ways: (1 | -1)[]) =>
    ways.map((way) => {
      rate = faster(rate, way);
      return rate;
    });
  expect(presses(0, [1, 1, 1, 1, 1])).toEqual([1, 2, 4, 8, 8]);
  expect(presses(4, [-1, -1, -1, -1, -1, 1])).toEqual([-1, -2, -4, -8, -8, 1]);
  expect(presses(0.5, [1, 1])).toEqual([1, 2]);
});

test("it goes to where shots begin, and first of all to where this one does", () => {
  const goes = (n: number, by: number) => shotStart(film, n, by);
  expect([0, 10, 58, 70, 95].map((n) => goes(n, -1))).toEqual([0, 0, 0, 58, 58]);
  expect([0, 10, 58, 70, 95].map((n) => goes(n, 1))).toEqual([58, 58, 95, 95, 95]);
  expect([goes(95, -2), goes(0, 2), goes(95, -9), goes(0, 9)]).toEqual([0, 95, 0, 95]);
  expect(nextOf([30, 10, 20, 10], 20, 1)).toBe(30);
  expect(nextOf([30, 10, 20, 10], 20, -1)).toBe(10);
  expect(nextOf([], 20, -1)).toBeUndefined();
});

test("a part keeps its other end as long as that is on the right side", () => {
  const at = (n: number) => startOf(n, [24, 1]);
  const from = partWith(ALL, "from", 20, film);
  expect(from).toEqual({ from: at(20), to: null });
  const both = partWith(from, "to", 40, film);
  expect(both).toEqual({ from: at(20), to: at(40) });
  expect(partWith(both, "to", 20, film)).toEqual({ from: at(20), to: at(20) });
  expect(partWith(both, "to", 19, film)).toEqual({ from: null, to: at(19) });
  expect(partWith(both, "from", 41, film)).toEqual({ from: at(41), to: null });
});
