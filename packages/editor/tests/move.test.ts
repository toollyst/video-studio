import { expect, test } from "vitest";
import type { Frame, Point, Refused, Sight, Where } from "../src/bridge/messages.ts";
import { going, together } from "../src/move/command.ts";
import { pathInWorld } from "../src/move/frame.ts";
import { hold, type Touched } from "../src/move/hand.ts";
import { meets, pieceOf, planeOf, type Spot, spotOf } from "../src/move/plane.ts";

/** The same numbers every time. */
let seed = 1;
const between = (from: number, to: number) => {
  seed = (seed * 48271) % 2147483647;
  return from + ((to - from) * seed) / 2147483647;
};
const place = (): Point => [between(-50, 50), between(1, 50), between(-50, 50)];
const dot = (a: Point, b: Point) => a[0] * b[0] + a[1] * b[1] + a[2] * b[2];
const far = (a: Point, b: Point) => Math.hypot(a[0] - b[0], a[1] - b[1], a[2] - b[2]);

/** A camera at `p` that is turned by `turn` and looks down by `down`, in radians. */
function sight(p: Point, turn: number, down: number): Sight {
  const [s, c, u, v] = [Math.sin(turn), Math.cos(turn), Math.sin(down), Math.cos(down)];
  const [wide, high] = [between(0.2, 1), between(0.1, 0.6)];
  const right: Point = [c * wide, 0, -s * wide];
  const up: Point = [-s * u * high, v * high, -c * u * high];
  const back: Point = [s * v, u, c * v];
  return {
    p,
    right,
    up,
    back,
    q: [0, 0, 0, 1],
    lens: 35,
    sensor: [36, 20],
    across: null,
    brighter: 0,
  };
}

test("what a hand holds stays under it, whatever the camera", () => {
  for (let round = 0; round < 1000; round++) {
    const down = round % 4 === 3 ? 0 : between(-1.5, 1.5);
    const from = sight(place(), between(-3, 3), down);
    const at: Spot = [between(0, 1), between(0, 1)];
    // Something that is seen there, up to more than five kilometers away.
    const ahead: Point = [-from.back[0], -from.back[1], -from.back[2]];
    const away = round % 5 === 0 ? 6000 : between(1, 90);
    const facing = { through: from.p.map((x, i) => x + away * (ahead[i] ?? 0)) as Point };
    const held = meets(from, { ...facing, normal: from.back }, at) as Point;
    const plane = planeOf(from, held, null);
    const way = held.map((x, i) => x - (from.p[i] ?? 0)) as Point;
    const flat = Math.abs(way[1]) < 0.1 * Math.hypot(...way) || Math.abs(from.back[1]) < 0.1;
    expect(plane).toEqual({ through: held, normal: flat ? from.back : [0, 1, 0] });
    expect(far(meets(from, plane, at) as Point, held)).toBeLessThan(1e-9);

    for (let step = 0; step < 5; step++) {
      const hand: Spot = [between(-0.2, 1.2), between(-0.2, 1.2)];
      const met = meets(from, plane, hand);
      if (!met) continue;
      expect(met.every(Number.isFinite)).toBe(true);
      const off = dot(met, plane.normal) - dot(held, plane.normal);
      expect(Math.abs(off)).toBeLessThan(1e-9);
      expect(far(met, from.p)).toBeLessThanOrEqual(20.001 * far(held, from.p));
      const seen = spotOf(from, met);
      if (!seen) continue;
      expect(Math.hypot(seen[0] - hand[0], seen[1] - hand[1])).toBeLessThan(1e-6);
    }
  }
});

test("nothing is met above the horizon, and a line ends in front of the camera", () => {
  const from = sight([0, 2, 0], 0, 0.5);
  const plane = planeOf(from, [0, 0, -3], null);
  expect(plane.normal).toEqual([0, 1, 0]);
  expect(meets(from, plane, [0.5, 0.5])).toBeDefined();
  const level = sight([0, 2, 0], 0, 0);
  for (const y of [0, 0.3, 0.5, 0.5000001]) {
    expect(meets(level, { through: [0, 0, -3], normal: [0, 1, 0] }, [0.5, y])).toBeUndefined();
  }
  expect(spotOf(level, [0, 2, 1])).toBeUndefined();
  expect(pieceOf(level, [0, 2, 1], [1, 2, 5])).toBeUndefined();
  const piece = pieceOf(level, [0.01, 2, -5], [0.01, 2, 5]) as [Spot, Spot];
  expect(piece.flat().every(Number.isFinite)).toBe(true);
  expect(pieceOf(level, [0.01, 2, 5], [0.01, 2, -5])).toEqual(piece.toReversed());
});

/** What a hand meets at this point of the picture. */
function touched(from: Sight, spot: Spot, foot: Point | null, seen = true): Touched {
  const hits = seen ? [{ placement: "pl_1", at: [0, 0, 0] as Point }] : [];
  const moment = { ask: {}, when: { t: 0 }, shot: undefined, says: "" };
  const along = () => undefined;
  return {
    moment,
    spot,
    sight: from,
    hits,
    first: hits[0],
    placements: [],
    where: [],
    along,
    foot,
  };
}
const after = (p: Point, way: Point | undefined) => p.map((x, i) => x + (way?.[i] ?? 9e9)) as Point;
/** Where a camera sees something that is there. */
const seenAt = (from: Sight, p: Point) => spotOf(from, p) as Spot;
const apart = (a: Spot, b: Spot) => Math.hypot(a[0] - b[0], a[1] - b[1]);

test("what stands somewhere stays as high, up to the end of the floor and wherever it is taken", () => {
  for (const down of [0, 0.05, 0.4]) {
    // As high as eyes are, and near the ground.
    for (const high of [1.6, 0.2]) {
      const [from, foot] = [sight([0, high, 8], 0, down), [0.4, 0, 0] as Point];
      const horizon = seenAt(from, [0, high, -1e9])[1];
      for (const under of [0.001, 0.02, 0.1, 0.3]) {
        const at: Spot = [0.3, horizon + under];
        const there = after(foot, hold(touched(from, at, foot), "here", foot).by(at));
        expect(there[1]).toBe(0);
        expect(apart(seenAt(from, there), at)).toBeLessThan(1e-5);
      }
      // By its foot, by its middle, by its head and above the camera.
      for (const held of [0, 0.9, 1.7, 3]) {
        const at: Point = [0.4, held, 0.2];
        const spot = seenAt(from, at);
        const { by } = hold(touched(from, spot, foot), "drag", at);
        expect(by(spot)).toEqual([0, 0, 0]);
        const way = by([spot[0] + 0.1, spot[1] + 0.05]) as Point;
        expect(way[1]).toBe(0);
        // Nearer, because the hand went down.
        expect(way[2]).toBeGreaterThan(0);
        // Its foot goes as far in the picture as the hand.
        const off = apart(seenAt(from, after(foot, way)), seenAt(from, foot));
        if (held >= high) expect(off).toBeCloseTo(Math.hypot(0.1, 0.05), 4);
      }
      // Up in the sky it is as far away as before.
      const sky: Spot = [0.3, horizon - 0.1];
      const up = after(foot, hold(touched(from, sky, foot, false), "here", foot).by(sky));
      expect(apart(seenAt(from, up), sky)).toBeLessThan(1e-5);
      expect(dot(up, from.back)).toBeCloseTo(dot(foot, from.back), 4);
    }
  }
});

/** Nothing goes along with anything. */
const alone = () => undefined;

test("what goes along with something that is dragged too goes only as far as the hand", () => {
  const turned = {
    p: [5, 0, 0] as Point,
    axes: [
      [0, 0, -2],
      [0, 2, 0],
      [2, 0, 0],
    ] as Frame["axes"],
  };
  // The third is on the second, and that is on the first.
  const parents: Record<string, string> = {
    pl_1: "pl_0",
    pl_2: "pl_1",
    pl_5: "pl_6",
    pl_6: "pl_5",
  };
  const is = (n: number, moves = false) => ({ id: `pl_${n}`, p: [n, 0, 0] as Point, moves });
  const there = (within: Frame | null) => ({
    p: [1, 2, 3] as Point,
    middle: [1, 2, 3] as Point,
    top: 2,
    facing: [0, 0, 1] as Point,
    speed: 0,
    in: within,
  });
  const flat = {
    ...turned,
    axes: [
      [0, 0, 0],
      [0, 2, 0],
      [2, 0, 0],
    ] as Frame["axes"],
  };
  const refused: Refused = { refused: { code: "badValue", say: "it is broken" } };
  type Case = [
    chosen: ReturnType<typeof is>[],
    where: (Where | Refused)[],
    goes: string[],
    stays: string[],
  ];
  const cases: Case[] = [
    [[is(0), is(1)], [there(null), there(turned)], ["pl_0"], []],
    [[is(1, true), is(0, true)], [there(turned), there(null)], ["pl_0"], []],
    // Not all of a chain has to be chosen.
    [[is(2), is(0)], [there(turned), there(null)], ["pl_0"], []],
    [[is(2), is(1), is(3)], [there(turned), there(turned), there(null)], ["pl_1", "pl_3"], []],
    // What cannot go by itself is taken along, and what stays takes nothing.
    [[is(0), is(1)], [there(null), there(flat)], ["pl_0"], []],
    [[is(0), is(1)], [refused, there(turned)], ["pl_1"], ["it is broken"]],
    // Only a broken file goes around, and that ends too.
    [[is(5)], [there(null)], ["pl_5"], []],
  ];
  for (const how of ["drag", "whole", "here"] as const) {
    for (const [all, where, wanted, why] of cases) {
      const { goes, stays } = going(all, where, { t: 7 }, how, (id) => parents[id]);
      const { commands } = together("Move", goes, [0, 0, 5]);
      expect([
        commands.map(({ args }) => (args as { placement: string }).placement),
        stays,
      ]).toEqual([wanted, why]);
    }
  }
});

test("what has no path never gets one by being dragged", () => {
  for (let round = 0; round < 1000; round++) {
    const all = [0, 1, 2, 3, 4].map((n) => ({ id: `pl_${n}`, p: place(), moves: n > 2 }));
    const where = all.map(({ p }) => ({
      p,
      middle: p,
      top: p[1],
      facing: [0, 0, 1] as Point,
      speed: 0,
      in: null,
    }));
    const [T, by] = [Math.floor(between(0, 1e9)), place()];
    const of = (how: "drag" | "whole" | "here") => {
      const { goes, stays } = going(all, where, { T }, how, alone);
      expect(stays).toEqual([]);
      const { commands } = together("Move", goes, by);
      expect(together("Move", goes, place()).commands.map(({ name }) => name)).toEqual(
        commands.map(({ name }) => name),
      );
      for (const [at, { args }] of commands.entries()) {
        const p = all[at]?.p.map((x, i) => x + (by[i] ?? 0));
        expect(args).toMatchObject({ placement: `pl_${at}`, p });
      }
      return commands.map(({ name }) => (name === "placement.move" ? "-" : "+")).join("");
    };
    expect([of("drag"), of("whole"), of("here")]).toEqual(["---++", "-----", "+++++"]);
  }
});

test("what cannot go with the others stays, and says why", () => {
  const say = "its path is calculated";
  const all = [
    { id: "pl_1", p: null, moves: false },
    { id: "pl_2", p: null, moves: true },
    { id: "pl_3", p: [0, 0, 0] as Point, moves: true },
  ];
  const p: Point = [1, 2, 3];
  const there = { p, middle: p, top: p[1], facing: [0, 0, 1] as Point, speed: 0, in: null };
  const refused: Refused = { refused: { code: "badValue", say } };
  const where = [there, refused, there];
  const { goes, stays } = going(all, where, { t: 7 }, "drag", alone);
  expect(stays).toEqual(["its position is not a fixed value", say]);
  expect(goes).toHaveLength(1);
  expect(goes[0]).toMatchObject({ name: "motion.setPointAt", args: { placement: "pl_3", t: 7 } });
});

test("what goes along with something turned, stretched and leaning goes where the hand goes", () => {
  const plus = (a: Point, b: Point): Point => [a[0] + b[0], a[1] + b[1], a[2] + b[2]];
  for (let round = 0; round < 1000; round++) {
    const axes: [Point, Point, Point] = [place(), place(), place()];
    const within = { p: place(), axes };
    // The path the engine says is as seen from there, and what is on screen is in the world.
    const inWorld = (p: Point) => {
      const points = [{ point: "pt_1", ease: null, p, middle: p, in: p, out: p }];
      const path = pathInWorld(within, { points, line: [p] } as never);
      expect(path.line).toEqual([path.points[0]?.p]);
      return path.line[0] as Point;
    };
    const [inside, by] = [place(), place()];
    const p = inWorld(inside);
    const all = [
      { id: "pl_1", p: inside, moves: false },
      { id: "pl_2", p: inside, moves: true },
    ];
    const where = all.map(() => ({
      p,
      middle: p,
      top: p[1],
      facing: [0, 0, 1] as Point,
      speed: 0,
      in: within,
    }));
    const { goes } = going(all, where, { t: 7 }, "drag", alone);
    const { commands } = together("Move", goes, by);
    expect(commands.map(({ name }) => name)).toEqual(["placement.move", "motion.setPointAt"]);
    for (const { args } of commands) {
      expect(far(inWorld((args as { p: Point }).p), plus(p, by))).toBeLessThan(1e-6);
    }
  }
  const axes: [Point, Point, Point] = [
    [1, 0, 0],
    [0, 0, 0],
    [0, 0, 1],
  ];
  const flat = { p: [0, 0, 0] as Point, axes };
  const p: Point = [1, 0, 2];
  const one = { p, middle: p, top: p[1], facing: [0, 0, 1] as Point, speed: 0, in: flat };
  const { goes, stays } = going(
    [{ id: "pl_1", p: [1, 2, 2], moves: false }],
    [one],
    { t: 0 },
    "drag",
    alone,
  );
  expect([goes, stays]).toEqual([[], ["what it goes along with has no size now"]]);
});
