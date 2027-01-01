import { expect, test } from "vitest";
import { type Course, isSame, RATE, stretches } from "../src/bridge/media/course.ts";
import { type FromLive, Playing } from "../src/bridge/media/live.ts";
import { Queue, SOFT } from "../src/bridge/media/queue.ts";

const course: Course = {
  ...{ film: "fi_1", device: 0, from: 0, speed: 1, again: null, end: 1000 },
};

/** Which sample is heard at each moment. */
const heard = (is: Partial<Course>, many: number, after = 0) =>
  stretches({ ...course, ...is }, after, many).flatMap(({ first, step, many }) =>
    Array.from({ length: many }, (_, n) => first + n * step),
  );

test("each moment has the sample that is heard then", () => {
  expect(heard({ from: 7 }, 3, 2)).toEqual([9, 10, 11]);
  expect(heard({ speed: 0.5 }, 4, 1)).toEqual([0.5, 1, 1.5, 2]);
  expect(heard({ from: 10, speed: -1 }, 4)).toEqual([9, 8, 7, 6]);
  expect(heard({ from: 10, speed: -2 }, 3)).toEqual([10, 8, 6]);
  // A frame does not always begin with a whole sample.
  expect(heard({ from: 1601.6 }, 2)).toEqual([1602, 1603]);
});

test("what comes again and again has no gap, from wherever it begins", () => {
  const again: [number, number] = [4, 7];
  expect(heard({ again, from: 4 }, 8)).toEqual([4, 5, 6, 4, 5, 6, 4, 5]);
  expect(heard({ again, from: 2 }, 7)).toEqual([2, 3, 4, 5, 6, 4, 5]);
  // From behind it goes to the end of the film first.
  expect(heard({ again, from: 8, end: 10 }, 5)).toEqual([8, 9, 4, 5, 6]);
  expect(heard({ again, from: 7, speed: -1 }, 7)).toEqual([6, 5, 4, 6, 5, 4, 6]);
  expect(heard({ again, from: 9, speed: -1 }, 7)).toEqual([8, 7, 6, 5, 4, 6, 5]);
  expect(heard({ again, from: 2, speed: -1 }, 4)).toEqual([1, 0, 6, 5]);
  // However it is cut into pieces, it is the same.
  const is = { again: [4, 11] as [number, number], from: 1, speed: 2, end: 20 };
  const all = heard(is, 200);
  const pieces = Array.from({ length: 20 }, (_, n) => heard(is, 10, n * 10)).flat();
  expect(pieces).toEqual(all);
});

test("what nobody hears is no change", () => {
  const plays: Course = { ...course, device: 5, from: RATE };
  expect(isSame(plays, { ...plays, device: 5.005 })).toBe(true);
  // It began a second earlier, and so it is where it was.
  expect(isSame(plays, { ...plays, device: 4, from: 0 })).toBe(true);
  for (const other of [{ device: 5.02 }, { device: null }, { speed: 2 }, { end: 9 }]) {
    expect(isSame(plays, { ...plays, ...other })).toBe(false);
  }
  expect(isSame(plays, { ...plays, again: [0, RATE] })).toBe(false);
  expect([isSame(plays, undefined), isSame(undefined, undefined)]).toEqual([false, true]);
});

test("where it begins anew, what was heard before goes on for a moment", () => {
  const leaps = (is: Partial<Course>, many: number, after = 0) =>
    stretches({ ...course, ...is }, after, many).map(({ leapt }) => leapt);
  const again: [number, number] = [1000, 3000];
  expect(leaps({ again, from: 1000 }, 5000)).toEqual([
    undefined,
    { first: 3000, since: 0 },
    { first: 3000, since: 0 },
  ]);
  // Also when a piece begins in the middle of that, and not later.
  expect(leaps({ again, from: 1000 }, 10, 2100)).toEqual([{ first: 3100, since: 100 }]);
  expect(leaps({ again, from: 1000 }, 10, 2000 + SOFT)).toEqual([undefined]);
  expect(leaps({ again, from: 3000, speed: -1 }, 2001)).toEqual([
    undefined,
    { first: 999, since: 0 },
  ]);
  // From behind the part it goes to the end of the film first.
  expect(leaps({ again, from: 4000, end: 5000 }, 1001)[1]).toEqual({ first: 5000, since: 0 });
});

/** The same number on both sides, so many times. */
const loud = (many: number, is = 1) => new Float32Array(many * 2).fill(is);
function take(queue: Queue, now: number, many: number): number[] {
  const [left, right] = [new Float32Array(many), new Float32Array(many)];
  queue.take(now, left, right);
  expect(left).toEqual(right);
  return [...left];
}

test("pieces follow each other without a seam", () => {
  const queue = new Queue();
  expect(take(queue, 0, 100)).toEqual(Array(100).fill(0));
  queue.put(1000, loud(1000), 100);
  queue.put(2000, loud(1000, 0.5), 200);
  const all = take(queue, 100, 2900);
  // Silent until its moment, and then it gets loud softly.
  expect(all.slice(0, 900)).toEqual(Array(900).fill(0));
  const rises = all.slice(900, 900 + SOFT);
  expect(rises).toEqual(rises.toSorted((a, b) => a - b));
  expect(all.slice(900 + SOFT, 1900)).toEqual(Array(1000 - SOFT).fill(1));
  expect(all.slice(1900)).toEqual(Array(1000).fill(0.5));
  expect(queue.missing).toBe(0);
  take(queue, 3000, 10);
  expect(queue.missing).toBe(10);
});

test("a change comes instead of what waited, and never clicks", () => {
  const queue = new Queue();
  queue.put(0, loud(5000), 0);
  take(queue, 0, 1000);
  queue.put(1500, loud(1000, -1), 1000);
  const all = take(queue, 1000, 1500);
  expect(all.slice(0, 500)).toEqual(Array(500).fill(1));
  expect(all.slice(500 + SOFT)).toEqual(Array(1000 - SOFT).fill(-1));
  const leaps = all.slice(1).map((is, n) => Math.abs(is - (all[n] ?? 0)));
  expect(Math.max(...leaps)).toBeLessThan(2.1 / SOFT);
  // What was there for later is gone.
  expect(take(queue, 2500, 100)).toEqual(Array(100).fill(0));
});

test("what comes too late is left out, and the rest is at its place", () => {
  const queue = new Queue();
  const counts = Float32Array.from({ length: 4000 }, (_, n) => n >> 1);
  queue.put(0, counts, 1000);
  expect(take(queue, 1000, 1000).slice(SOFT)).toEqual(
    Array.from({ length: 1000 - SOFT }, (_, n) => 1000 + SOFT + n),
  );
  queue.put(0, loud(100), 2000);
  expect(take(queue, 2000, 5)).toEqual([0, 0, 0, 0, 0]);
});

test("it stops softly, goes on for hours, and then nothing is missing", () => {
  const queue = new Queue();
  const hours = RATE * 3600 * 20;
  for (let at = hours; at < hours + RATE * 12; at += RATE / 4) {
    queue.put(at, loud(RATE / 4), at);
    expect(Math.min(...take(queue, at, RATE / 4).slice(SOFT))).toBe(1);
  }
  const end = hours + RATE * 12;
  queue.put(end, loud(RATE), end);
  queue.stop(end);
  const all = take(queue, end, 1000);
  expect(all.slice(0, SOFT)).toEqual(all.slice(0, SOFT).toSorted((a, b) => b - a));
  expect(all.slice(SOFT)).toEqual(Array(1000 - SOFT).fill(0));
  expect(queue.missing).toBe(0);
});

/** Whoever mixes, with a device made by hand. Every sample is its own number. */
function playing() {
  const says: FromLive[] = [];
  const lists: number[] = [];
  const queue = new Queue();
  let now = 0;
  let list = 0;
  const line = { onmessage: null, close: () => {} } as unknown as MessagePort;
  line.postMessage = (what: { at: number; samples: Float32Array } | "stop") => {
    if (what === "stop") queue.stop(now);
    else queue.put(what.at, what.samples, now);
  };
  const playing = new Playing(
    (is) => {
      list = is[0] ?? 0;
      return {
        set: (is) => {
          list = is[0] ?? 0;
        },
        needed: () => (list === 9 ? ["missing"] : []),
        give: () => lists.push(list),
        mix: (first, step, many) =>
          Float32Array.from({ length: many * 2 }, (_, n) => first + (n >> 1) * step + list / 4),
      };
    },
    (one) => says.push(one),
  );
  /** Lets the device go on, and gives what it played. */
  const goes = async (many: number) => {
    const all: number[] = [];
    for (let n = 0; n < many; n += 480) {
      all.push(...take(queue, now, 480));
      now += 480;
      line.onmessage?.({ data: { now, missing: 0 } } as MessageEvent);
      await new Promise((resolve) => setTimeout(resolve));
    }
    return all;
  };
  return { playing, says, line, goes, queue, now: () => now };
}

test("a film is ready before it begins, and nothing of its beginning is lost", async () => {
  const { playing: it, says, line, goes, queue } = playing();
  const begins: Course = { ...course, device: null, end: RATE * 60 };
  it.hear({ speaker: line });
  // What there is to hear can come later than that it plays.
  it.hear({ course: begins });
  await goes(480);
  expect(says).toEqual([]);
  it.hear({ list: new Uint8Array([1]) });
  await goes(480);
  expect(says).toEqual([{ ready: "fi_1" }]);
  // Nobody hears it before the film begins.
  expect(await goes(960)).toEqual(Array(960).fill(0));
  it.hear({ course: { ...begins, device: 2400 / RATE } });
  const all = await goes(RATE * 2);
  expect(all.slice(480 + SOFT, RATE)).toEqual(
    Array.from({ length: RATE - 480 - SOFT }, (_, n) => n + SOFT + 0.25),
  );
  expect(queue.missing).toBe(0);
});

test("a part that is heard again and again does not click", async () => {
  const { playing: it, line, goes } = playing();
  const again: [number, number] = [RATE, RATE * 1.5];
  const plays = { ...course, from: RATE, again, end: RATE * 60 };
  it.hear({ speaker: line, list: new Uint8Array([0]), course: plays });
  const all = (await goes(RATE * 2)).slice(RATE / 10);
  const steps = all.slice(1).map((is, n) => Math.abs(is - (all[n] ?? 0)));
  expect(Math.max(...steps)).toBeLessThan((RATE / 2 / SOFT) * 1.02);
});

test("a change is heard at the next moment that is not mixed yet", async () => {
  const { playing: it, line, goes, queue } = playing();
  it.hear({ speaker: line, list: new Uint8Array([1]), course: { ...course, end: RATE * 60 } });
  await goes(RATE);
  it.hear({ list: new Uint8Array([2]) });
  const all = await goes(RATE);
  const is = (n: number) => (all[n] ?? 0) - RATE - n;
  expect([is(0), is(960 - 1)]).toEqual([0.25, 0.25]);
  expect([is(960 + SOFT), is(RATE - 1)]).toEqual([0.5, 0.5]);
  // A file that nobody has is silent, and everything else goes on.
  it.hear({ list: new Uint8Array([9]) });
  expect((await goes(RATE)).at(-1)).toBe(RATE * 3 - 1 + 2.25);
  it.hear({ course: null });
  expect((await goes(RATE)).slice(480 + SOFT).every((is) => is === 0)).toBe(true);
  expect(queue.missing).toBe(0);
});
