import { readFileSync } from "node:fs";
import { expect, test } from "vitest";
import {
  countOf,
  flicks,
  inWords,
  lengthText,
  movedBy,
  nearestFrame,
  type Rate,
  startOf,
  timecode,
  timeText,
} from "../src/bridge/time.ts";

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

test("frames before 0 begin where the engine says", () => {
  const second = 705_600_000;
  expect([-24, -1, 0, 1].map((n) => startOf(n, [24, 1]))).toEqual([
    -second,
    -second / 24,
    0,
    second / 24,
  ]);
  // No whole number of flicks, so it is the first one that belongs to the frame.
  expect([-1, 1].map((n) => startOf(n, [11, 1]))).toEqual([-64_145_454, 64_145_455]);
});

test("what begins at 0 is called in frames, and says when it is none", () => {
  const cinema = countOf();
  expect(timeText(flicks(7.5), cinema)).toBe("00:00:07:12");
  expect(timeText(flicks(-0.5), cinema)).toBe("-00:00:00:12");
  expect(timeText(flicks(7.2), cinema)).toBe("00:00:07:05~");
  expect(timeText(flicks(1) + 1, cinema)).toBe("00:00:01:00");
  // The hour at which a film begins has nothing to do with it, but its drop frame has.
  const drop = countOf({ fps: [30_000, 1001], startTimecode: "01:00:00;00" });
  expect(timeText(startOf(17982, drop.rate), drop)).toBe("00:10:00;00");
  const hour = countOf({ fps: [25, 1], startTimecode: "01:00:00:00" });
  expect(timeText(flicks(1), hour)).toBe("00:00:01:00");
  // As far from the nearest frame as before.
  const [at, frame] = [flicks(1.234), 705_600_000 / 24];
  expect([-40, 0, 12].map((n) => movedBy(at, n, cinema) - at)).toEqual(
    [-40, 0, 12].map((n) => n * frame),
  );
});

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

test("how long something takes is said as somebody would", () => {
  const said = [0.2, 12, 60, 200, 3599.6, 7500].map(inWords);
  expect(said).toEqual(["1 s", "12 s", "1 min", "3 min 20 s", "1 h", "2 h 5 min"]);
});
