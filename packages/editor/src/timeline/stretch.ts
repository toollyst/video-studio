import { nearestFrame, type Rate, startOf } from "../bridge/time.ts";

/** Which part of a time is seen, in flicks: `part` from `left` on, of `whole`. */
export type Sight = { left: number; part: number; whole: number };

/** Nothing can be wider than that. Firefox ends at 17.9 million pixels, and others at 33.6. */
export const MOST = 16_000_000;
/** After so many pixels of a wheel or of two fingers it is `E` times as wide. */
const PIXELS = 400;
/** What one event can do at most, because one step of a wheel is a hundred pixels or more. */
const STEP = 100;

const within = (x: number, least: number, most: number) => Math.min(Math.max(x, least), most);

/** The least that can be seen at once in a place of this width: one frame. */
export function leastOf(whole: number, width: number, rate: Rate): number {
  return Math.min(Math.max(startOf(1, rate), (whole * width) / MOST), whole);
}

/** Makes it so many times as wide. What is at `x`, from 0 to 1 in its place, stays there. */
export function stretched(is: Sight, times: number, x: number, least: number): Sight {
  const part = within(is.part / times, least, is.whole);
  return moved({ ...is, part }, is.left + x * (is.part - part));
}

/** Goes to another beginning, as far as there is something. */
export const moved = (is: Omit<Sight, "left">, left: number): Sight => ({
  ...is,
  left: within(left, 0, is.whole - is.part),
});

/** How many times as wide it is after a wheel went so far, or two fingers. */
export const wheeled = (by: number) => Math.exp(-within(by, -STEP, STEP) / PIXELS);

/**
 * The frame that is at a place, from 0 to 1 in all of it. Each one goes from its own mark to the
 * next one. Nobody hits a mark more exactly than by `pixel`, which is just as large a part of all.
 */
export function frameAt(x: number, whole: number, rate: Rate, pixel: number): number {
  const near = nearestFrame(x * whole, rate);
  return Math.max(startOf(near, rate) > (x + pixel) * whole ? near - 1 : near, 0);
}

/** In an hour of names there are so many of these. */
const TIMES = [1, 2, 5, 10, 15, 30, 60, 120, 300, 600, 900, 1800, 3600, 7200, 18_000, 36_000];

/** How many frames are between two that are named, when each name needs `room` of all. */
export function stepOf(room: number, whole: number, rate: Rate): number {
  const names = Math.max(1, Math.round(rate[0] / rate[1]));
  const few = [1, 2, 5, 10].filter((frames) => frames < names);
  const all = [...few, ...TIMES.map((seconds) => seconds * names)];
  const frames = nearestFrame(room * whole, rate);
  const hours = 36_000 * names;
  return all.find((step) => step >= frames) ?? Math.ceil(frames / hours) * hours;
}
