import { expect, test } from "vitest";
import { sayFilter } from "../src/values/Exposure.tsx";
import { nextLens } from "../src/values/Lens.tsx";
import { frameIn } from "../src/view/Guides.tsx";
import { ratioOf } from "../src/view/ratio.ts";

test("the next lens is a longer or a shorter one, and at the end there is none", () => {
  const all = [];
  for (let is: number | undefined = 8; is; is = nextLens(is, 1)) all.push(is);
  expect(all).toEqual([8, 18, 25, 35, 50, 75, 100]);
  expect(nextLens(100, 1)).toBeUndefined();
  expect(nextLens(18, -1)).toBeUndefined();
  expect(nextLens(40, -1)).toBe(35);
  expect(nextLens(400, -1)).toBe(100);
  // What a file has as 35 can be a little more.
  expect(nextLens(35 + 1e-9, 1)).toBe(50);
});

test("a ratio can be written as people write it", () => {
  for (const [text, ratio] of [
    ["16:9", 16 / 9],
    [" 2.39 ", 2.39],
    ["1920/800", 2.4],
    ["9 : 16", 9 / 16],
    ["1920x1080", 16 / 9],
    ["2.39:1", 2.39],
    [".5", 0.5],
    ["", undefined],
    ["wide", undefined],
    ["0", undefined],
    ["16:0", undefined],
    ["-2", undefined],
    ["100000:1", undefined],
  ] as const) {
    if (ratio === undefined) expect(ratioOf(text), text).toBeUndefined();
    else expect(ratioOf(text), text).toBeCloseTo(ratio, 9);
  }
});

test("a frame in a picture is as large as it can be, and in the middle", () => {
  expect(frameIn([1920, 1080], 1)).toEqual({ x: 420, y: 0, width: 1080, height: 1080 });
  expect(frameIn([1920, 1080], 16 / 9)).toEqual({ x: 0, y: 0, width: 1920, height: 1080 });
  const { x, y, width, height } = frameIn([1080, 1920], 2);
  expect([x, y, width, height]).toEqual([0, 690, 1080, 540]);
});

test("what the filter does is said, and also when no filter can help", () => {
  expect(sayFilter(9.444, true)).toBe("The filter takes 9.4 stops of light.");
  expect(sayFilter(1, false)).toBe("The filter takes 1 stop of light.");
  expect(sayFilter(0.01, true)).toBe("No filter is needed.");
  expect(sayFilter(-1.3, true)).toBe(
    "1.3 stops of light are missing: open the aperture or raise the ISO.",
  );
});
