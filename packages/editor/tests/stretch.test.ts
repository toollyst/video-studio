import { expect, test } from "vitest";
import { nearestFrame, type Rate, startOf } from "../src/bridge/time.ts";
import {
  frameAt,
  leastOf,
  MOST,
  moved,
  type Sight,
  stepOf,
  stretched,
} from "../src/timeline/stretch.ts";

/** The same numbers every time. */
function dice(seed: number) {
  let is = seed;
  return () => {
    is = (is * 48_271) % 2_147_483_647;
    return is / 2_147_483_647;
  };
}
const RATES: Rate[] = [
  [24, 1],
  [30_000, 1001],
  [60, 1],
  [24_000, 1001],
];

test("what is under the mouse stays there, however wide it is", () => {
  const roll = dice(7);
  for (const rate of RATES) {
    const [whole, width] = [startOf(24 * 60 * 90, rate), 1200];
    let is: Sight = { left: 0, part: whole, whole };
    for (let n = 0; n < 2000; n++) {
      const x = roll();
      const under = is.left + x * is.part;
      const next = stretched(is, 0.5 + roll() * 1.5, x, leastOf(whole, width, rate));
      expect(next.left).toBeGreaterThanOrEqual(0);
      expect(next.left + next.part).toBeLessThanOrEqual(whole + 1);
      // At its ends there is nothing more to show.
      const isAtEnd = next.left === 0 || next.left === whole - next.part;
      if (!isAtEnd) {
        const off = ((under - next.left) / next.part - x) * width;
        expect(Math.abs(off)).toBeLessThan(0.01);
      }
      is = next;
    }
  }
});

test("a place is the frame that is drawn there, at ten widths", () => {
  const roll = dice(11);
  for (const rate of RATES) {
    const frames = 24 * 60 * 20;
    const whole = startOf(frames, rate);
    for (let wide = 0; wide < 10; wide++) {
      for (let n = 0; n < 1000; n++) {
        const frame = Math.floor(roll() * frames);
        const pixels = 1200 * 2 ** wide;
        // Half a pixel beside it, when a frame has more than that.
        const at = (startOf(frame, rate) / whole) * pixels + (roll() - 0.5) * 0.5;
        const isWide = pixels / frames > 1;
        const said = frameAt(at / pixels, whole, rate, 1 / pixels);
        expect(Math.abs(said - frame)).toBeLessThanOrEqual(
          isWide ? 0 : 0.5 * (frames / pixels) + 1,
        );
      }
    }
  }
});

test("all of a wide frame shows it, up to the mark of the next one", () => {
  const roll = dice(12);
  for (const rate of RATES) {
    const whole = startOf(240, rate);
    for (let n = 0; n < 500; n++) {
      const frame = Math.floor(roll() * 239);
      // From 8 to 80 pixels, and up to the last one of them.
      const wide = 8 + roll() * 72;
      const pixels = wide * 240;
      const at = (startOf(frame, rate) / whole) * pixels + roll() * (wide - 1.01);
      expect(frameAt(at / pixels, whole, rate, 1 / pixels)).toBe(frame);
    }
  }
});

test("it goes down to one frame, and never becomes wider than a browser can", () => {
  const rate: Rate = [24, 1];
  const short = startOf(240, rate);
  expect(leastOf(short, 1000, rate)).toBe(startOf(1, rate));
  expect(leastOf(startOf(1, rate) / 2, 1000, rate)).toBe(startOf(1, rate) / 2);
  const day = startOf(24 * 86_400, rate);
  expect((day / leastOf(day, 1000, rate)) * 1000).toBeLessThanOrEqual(MOST + 1);
  expect(moved({ part: 10, whole: 100 }, 95).left).toBe(90);
  expect(moved({ part: 10, whole: 100 }, -5).left).toBe(0);
});

test("the names on the ruler have room, and are round", () => {
  const rate: Rate = [30_000, 1001];
  const whole = startOf(30 * 3600 * 3, rate);
  const steps = new Set<number>();
  for (let pixels = 100; pixels < 40_000_000; pixels *= 1.3) {
    const step = stepOf(84 / pixels, whole, rate);
    steps.add(step);
    const wide = (startOf(step, rate) / whole) * pixels;
    // The nearest frame is half a frame off at most.
    expect(wide).toBeGreaterThan(84 - (startOf(1, rate) / whole) * pixels);
  }
  expect([...steps].sort((a, b) => a - b).slice(0, 7)).toEqual([1, 2, 5, 10, 30, 60, 150]);
  expect(nearestFrame(startOf(150, rate), rate)).toBe(150);
});
