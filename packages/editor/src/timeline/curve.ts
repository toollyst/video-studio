import type { Answers, Refused } from "../bridge/messages.ts";

type Said = Exclude<Answers["timeline.curves"], Refused>;
export type Lane = Said["lanes"][number];
export type LaneKey = Lane["keys"][number];
/** From the value at the bottom of a lane to that at its top. */
export type Range = readonly [low: number, high: number];

/** How high a lane is, in CSS pixels, and how much of that is free above and below its line. */
export const LANE = 56;
const FREE = 8;

/** What a lane is called where its room is kept. */
export const nameOf = ({ field }: Lane) => field ?? "speed";
/** How fast something is, is shown in km/h. */
const times = ({ kind }: Lane) => (kind === "speed" ? 3.6 : 1);
export const unitOf = ({ kind, unit }: Lane) => (kind === "speed" ? "km/h" : unit);
/** The numbers of a key as they are shown. */
export const shownOf = (lane: Lane, v: number[]) => v.map((x) => x * times(lane));
/** Back to what is written. */
export const writtenOf = (lane: Lane, x: number) => x / times(lane);

/** The room that a line and all of its keys need. */
export function rangeOf(lane: Lane): Range {
  if (lane.kind === "switch") return [0, 1];
  let [low, high] = [Number.POSITIVE_INFINITY, Number.NEGATIVE_INFINITY];
  const all = [...lane.lines.map(({ v }) => v), ...lane.keys.map(({ v }) => v)];
  for (const v of all) {
    for (const x of v) {
      low = Math.min(low, x);
      high = Math.max(high, x);
    }
  }
  [low, high] = [low * times(lane), high * times(lane)];
  if (lane.kind === "speed") low = 0;
  if (!(low <= high)) return [0, 1];
  // What is always the same is in the middle.
  const half = Math.max(Math.abs(high), 1) / 2;
  return high - low > half * 1e-6 ? [low, high] : [low - half, high + half];
}

/** How much one pixel is. */
export const perPixel = ([low, high]: Range) => (high - low) / (LANE - 2 * FREE);

/** How far down a value is, in CSS pixels. */
export const downOf = (range: Range, x: number) => FREE + (range[1] - x) / perPixel(range);

/** The nearest one that has no more digits than a hand can show at this size. */
export function round(x: number, pixel: number): number {
  const step = 10 ** Math.floor(Math.log10(pixel));
  // A division by a whole number has no digits left over, and a product has.
  const near = step < 1 ? Math.round(x * Math.round(1 / step)) / Math.round(1 / step) : x;
  return (step < 1 ? near : Math.round(x / step) * step) + 0;
}

/** With a wheel it gets wider or narrower, and what is so far down stays there. */
export function widened(range: Range, down: number, times: number): Range {
  const there = range[1] - (down - FREE) * perPixel(range);
  const to = [there - (there - range[0]) * times, there + (range[1] - there) * times] as const;
  return to[1] - to[0] > Math.max(Math.abs(there), 1e-3) * 1e-9 ? to : range;
}

type Drawn = { d: string; axis: string | undefined };
/** The line of each of its numbers, in a picture that is `LANE` high and a step of it a unit. */
export function pathsOf(lane: Lane, { each, v }: Lane["lines"][number], range: Range): Drawn[] {
  const all = Array.from({ length: each }, () => "");
  v.forEach((x, at) => {
    const step = Math.floor(at / each);
    // Nobody sees a tenth of a hundredth, and a picture has no room for what is endlessly high.
    const down = Math.min(Math.max(downOf(range, x * times(lane)), -1e5), 1e5).toFixed(2);
    all[at % each] += `${step ? "L" : "M"}${step} ${down}`;
  });
  // Those that lie on each other are one.
  const some = [...new Set(all)];
  return some.map((d) => ({ d, axis: some.length > 1 ? AXES[all.indexOf(d)] : undefined }));
}
export const AXES = ["x", "y", "z"];

/** What some of its numbers are, for people. */
export function wordsOf(lane: Lane, v: number[]): string {
  if (lane.kind === "switch") return v[0] ? "on" : "off";
  return [...new Set(v)].map((x) => String(Number(x.toFixed(3)) + 0)).join(" ");
}

/** Those of its numbers that a hand takes together, because they are the same. */
export function groupsOf(lane: Lane, key: LaneKey): number[][] {
  if (lane.kind === "color" || lane.kind === "switch") return [key.v.map((_, at) => at)];
  const groups = new Map<number, number[]>();
  key.v.forEach((x, at) => {
    groups.set(x, [...(groups.get(x) ?? []), at]);
  });
  return [...groups.values()];
}

/** No more places than that in a band of colors. */
const PLACES = 64;

/** A color for every part of the time, as a style. */
export function bandOf({ v }: Lane["lines"][number]): string {
  const count = v.length / 3;
  const step = Math.max(1, Math.ceil(count / PLACES));
  const color = (at: number) =>
    `rgb(${[0, 1, 2].map((i) => Math.round((v[at * 3 + i] ?? 0) * 255))})`;
  const all: string[] = [];
  for (let at = 0; at < count; at += step) {
    all.push(`${color(at)} ${((at / Math.max(count - 1, 1)) * 100).toFixed(2)}%`);
  }
  return `linear-gradient(to right, ${[...all, `${color(count - 1)} 100%`].join(", ")})`;
}

/**
 * Which key it is, also while it is somewhere else: none goes past another one. When there are
 * more or fewer of them, nobody can say so any more.
 */
export const idOf = (lane: Lane, { placement, n, among, side }: LaneKey) =>
  [placement, nameOf(lane), side ?? "", n, among].join(" ");

/** The keys of some lanes, as the commands about several take them. */
export function keysOf(all: { lane: Lane; key: LaneKey }[]): { field: string; at: number[] }[] {
  const fields = new Map<string, Set<number>>();
  for (const { lane, key } of all) {
    if (lane.field === null) continue;
    fields.set(lane.field, (fields.get(lane.field) ?? new Set()).add(key.own));
  }
  return [...fields].map(([field, at]) => ({ field, at: [...at] }));
}
