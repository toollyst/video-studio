import { readFileSync } from "node:fs";
import { expect, test } from "vitest";
import { flicks, lengthText, nearestFrame, type Rate, timecode } from "../src/bridge/time.ts";

const URL_ = new URL("../../../tests/values/timecodes.txt", import.meta.url);
const TABLE = readFileSync(URL_, "utf8").trim().split("\n");

/** `kino_math` goes through the same table. */
test("frames are called as the engine calls them, all day long", () => {
  let days = 0;
  for (const line of TABLE.filter((line) => !line.startsWith("#"))) {
    const [name = "", n = "", start, rate = "", day] = line.split(" ").reverse();
    const fps = rate.split("/").map(Number) as Rate;
    if (!day) {
      expect(timecode(Number(n), fps, start), line).toBe(name);
      continue;
    }
    days++;
    let hash = 0x811c9dc5;
    for (let frame = 0; frame < Number(n); frame++) {
      const text = `${timecode(frame, fps, start)}\n`;
      for (let at = 0; at < text.length; at++)
        hash = Math.imul(hash ^ text.charCodeAt(at), 0x01000193);
    }
    expect((hash >>> 0).toString(16).padStart(8, "0"), line).toBe(name);
  }
  expect(days).toBe(6);
}, 120_000);

test("a length is said in seconds and in frames", () => {
  expect(lengthText(flicks(4.5), [24, 1])).toBe("4.5 s · 108 f");
  expect(lengthText(flicks(2), [24, 1])).toBe("2 s · 48 f");
  expect(lengthText((24 * 705_600_000 * 1001) / 24_000, [24_000, 1001])).toBe("1.001 s · 24 f");
  expect(lengthText(0, [24, 1])).toBe("0 s · 0 f");
});

test("the frames of all shots are those of the film", () => {
  const frames = (seconds: number, count: number, rate: Rate) =>
    Array.from({ length: count }, (_, at) => {
      const text = lengthText(flicks(seconds), rate, at * flicks(seconds));
      return Number(/ (\d+) f$/.exec(text)?.[1]);
    });
  const sum = (all: number[]) => all.reduce((a, b) => a + b, 0);

  const two = frames(2, 20, [30_000, 1001]);
  expect([two[7], two[8], two[9], sum(two)]).toEqual([60, 59, 60, 1199]);
  const one = frames(1, 30, [24_000, 1001]);
  expect([one[19], one[20], one[21], sum(one)]).toEqual([24, 23, 24, 719]);
  // Also when they are shorter than a frame.
  for (const rate of [
    [24, 1],
    [30_000, 1001],
    [60_000, 1001],
    [7, 3],
  ] as Rate[])
    for (const seconds of [0.01, 0.3, 1, 2.5])
      expect(sum(frames(seconds, 500, rate))).toBe(nearestFrame(500 * flicks(seconds), rate));
});
