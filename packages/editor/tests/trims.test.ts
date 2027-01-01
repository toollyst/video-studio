import { expect, test } from "vitest";
import type { FilmFrames } from "../src/bridge/messages.ts";
import {
  after,
  beginAt,
  cutsOf,
  edgeOf,
  frameOf,
  limitsOf,
  longerBy,
  placeOf,
  shownAt,
  sideAt,
} from "../src/timeline/trims.ts";

/** A film whose shots have so many frames. */
function film(...long: number[]): FilmFrames {
  let first = 0;
  const shots = long.map((frames, at) => {
    const is = { shot: "abcdefgh"[at] ?? "", start: 0, first, frames, before: 0 };
    first += frames;
    return is;
  });
  return { fps: [24, 1], length: 0, frames: first, shots } as unknown as FilmFrames;
}

test("a film is cut where a shot begins or ends, also at its own two ends", () => {
  const three = film(10, 20, 5);
  const all = cutsOf(three);
  expect(all).toEqual([
    { front: undefined, back: "a" },
    { front: "a", back: "b" },
    { front: "b", back: "c" },
    { front: "c", back: undefined },
  ]);
  expect(all.map((cut) => frameOf(three, cut))).toEqual([0, 10, 30, 35]);
  expect([0, 4, 5, 19, 20, 32, 33, 34].map((n) => placeOf(three, undefined, n))).toEqual([
    0, 0, 1, 1, 2, 2, 3, 3,
  ]);
  expect(placeOf(three, all[1], 34)).toBe(1);
  // One that is too short to be seen is no place to cut.
  expect(cutsOf(film(10, 0, 5))).toHaveLength(3);
  expect(cutsOf(film())).toEqual([]);
  expect(beginAt(film(), undefined, 0)).toBeUndefined();
});

test("one frame is left of each shot, and the frame that is shown belongs to what is trimmed", () => {
  const three = film(10, 20, 5);
  const [first, cut, , last] = cutsOf(three);
  if (!first || !cut || !last) throw new Error();
  expect(["front", "both", "back"].map((side) => limitsOf(three, cut, side as never))).toEqual([
    [-9, Number.POSITIVE_INFINITY],
    [-9, 19],
    [Number.NEGATIVE_INFINITY, 19],
  ]);
  expect(shownAt(three, cut, "front", -3)).toBe(6);
  expect(shownAt(three, cut, "back", -3)).toBe(10);
  expect(shownAt(three, cut, "both", -3)).toBe(7);
  expect([sideAt(first, "both"), sideAt(cut, "both"), sideAt(last, "both")]).toEqual([
    "back",
    "both",
    "front",
  ]);
  expect(edgeOf(cut, "both")).toEqual(["shot.roll", { front: "a", back: "b" }]);
  expect(edgeOf(first, "back")).toEqual(["shot.trim", { shot: "a", edge: "start" }]);
  expect(edgeOf(last, "front")).toEqual(["shot.trim", { shot: "c", edge: "end" }]);
  const long = (is: FilmFrames) => is.shots.map(({ first, frames }) => [first, frames]);
  for (const [side, now] of [
    [
      "front",
      [
        [0, 7],
        [7, 20],
        [27, 5],
      ],
    ],
    [
      "back",
      [
        [0, 10],
        [10, 23],
        [33, 5],
      ],
    ],
    [
      "both",
      [
        [0, 7],
        [7, 23],
        [30, 5],
      ],
    ],
  ] as const) {
    const then = after(three, cut, side, -3);
    expect(long(then)).toEqual(now);
    expect(then.frames).toBe(35 + longerBy(side, -3));
  }
});
