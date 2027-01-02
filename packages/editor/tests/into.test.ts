import { expect, test } from "vitest";
import { startOf } from "../src/bridge/time.ts";
import { fourOf, type Source, sourceWith, unlike } from "../src/timeline/into.ts";
import { ALL } from "../src/timeline/play.ts";

const fps: [number, number] = [24, 1];
const at = (n: number) => startOf(n, fps);

test("what was chosen counts, and where nothing was it is what is seen", () => {
  const film = (from: number | null, to: number | null) => ({
    part: { from: from && at(from), to: to && at(to) },
    head: at(50),
    fps,
  });
  // The part of the scene, what is seen of it, and the part of the film. The last frame of that
  // is in it too.
  for (const [from, to, now, first, last, four] of [
    [24, 48, undefined, null, null, { from: 24, to: 48, t: 50 }],
    [24, 48, 30, null, null, { from: 24, to: 48, t: 50 }],
    [24, 48, 30, 10, null, { from: 24, to: 48, t: 10 }],
    [24, 48, 30, null, 19, { from: 24, to: 48, until: 20 }],
    [24, 48, 30, 10, 19, { from: 24, to: 48, t: 10, until: 20 }],
    [24, undefined, 30, 10, 19, { from: 24, t: 10, until: 20 }],
    [undefined, 48, 30, 10, 19, { to: 48, t: 10, until: 20 }],
    [undefined, undefined, 30, 10, 19, { from: 30, t: 10, until: 20 }],
    // Nobody knows then how long it is.
    [undefined, undefined, undefined, 10, 19, undefined],
    [24, undefined, 30, null, null, undefined],
    [undefined, 48, 30, 10, null, undefined],
    [undefined, undefined, 30, null, 19, undefined],
  ] as const) {
    const source: Source = {
      scene: "sc",
      ...(from !== undefined && { from: at(from) }),
      ...(to !== undefined && { to: at(to) }),
    };
    const seen = now === undefined ? undefined : at(now);
    const is = fourOf(source, seen, film(first, last));
    const wanted = four && Object.entries(four).map(([name, n]) => [name, at(n)]);
    expect(is, `${[from, to, now, first, last]}`).toEqual(wanted && Object.fromEntries(wanted));
  }
  expect(fourOf({ scene: "sc", from: 0, to: 1 }, 0, { part: ALL, head: 0, fps })).toBeDefined();
});

test("somebody is only asked when both parts are there and not as long", () => {
  const four = { from: at(1), to: at(25), t: at(10), until: at(34) };
  expect(unlike(four, fps)).toBeUndefined();
  expect(unlike({ ...four, until: at(58) }, fps)).toEqual([24, 48]);
  expect(unlike({ from: at(1), to: at(25), t: 0 }, fps)).toBeUndefined();
});

test("an end before the beginning begins another part", () => {
  const part = { scene: "sc", camera: "pl", from: at(10), to: at(20) };
  expect(sourceWith(part, "to", at(30))).toEqual({ ...part, to: at(30) });
  expect(sourceWith(part, "to", at(5))).toEqual({ scene: "sc", camera: "pl", to: at(5) });
  expect(sourceWith(part, "from", at(20))).toEqual({ scene: "sc", camera: "pl", from: at(20) });
});
