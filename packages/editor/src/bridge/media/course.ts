// Which samples of a film are heard when, as long as it plays.
import { SOFT } from "./queue.ts";

/** So many samples are in a second, of every film and of the sound device. */
export const RATE = 48_000;

/**
 * At the second `device` of the sound device the sample `from` of the film is heard, and then it
 * goes on `speed` times as fast, below zero backwards. What comes `again` and again begins with
 * the first one of these samples and ends before the second one. At `end` the film is over.
 */
export type Course = {
  film: string;
  /** `null` as long as nobody knows when it begins. */
  device: number | null;
  from: number;
  speed: number;
  again: [from: number, to: number] | null;
  end: number;
};

/**
 * So `many` samples in a row: the first one, and how far each is from the one before. Right after
 * a leap also where it would have gone on without one, and how many were heard since.
 */
export type Stretch = {
  first: number;
  step: number;
  many: number;
  leapt?: { first: number; since: number };
};

/** What is heard from so many samples after the beginning on, in stretches without a leap. */
export function stretches(course: Omit<Course, "device">, after: number, many: number): Stretch[] {
  const { from, speed: step, again, end } = course;
  const all: Stretch[] = [];
  for (let left = many, at = after; left > 0; ) {
    const passed = at * step;
    let [first, until] = [from + passed, Number.POSITIVE_INFINITY * Math.sign(step)];
    let leap: { since: number; back: number } | undefined;
    if (again) {
      const [a, b] = again;
      const long = b - a;
      // Whoever begins behind it comes to the end of the film first.
      const stop = step > 0 ? (from >= b ? end : b) : from <= a ? 0 : a;
      const over = (first - stop) * Math.sign(step);
      const turns = Math.floor(over / long);
      if (over < 0) until = stop;
      else {
        const into = over - turns * long;
        [first, until] = step > 0 ? [a + into, b] : [b - into, a];
        const before = turns > 0 ? until : stop;
        leap = { since: into / Math.abs(step), back: before - (step > 0 ? a : b) };
      }
    }
    // At least one, whatever is lost behind the point.
    const fits = Math.max(1, Math.ceil((until - first) / step - 1e-6));
    const now = Math.min(left, fits);
    // With these there is nothing between two samples. Whoever goes back hears the one before.
    if (Math.abs(step) === 1) first = Math.round(first) - (step < 0 ? 1 : 0);
    const leapt = leap &&
      leap.since < SOFT && { first: first + Math.round(leap.back), since: leap.since };
    all.push({ first, step, many: now, ...(leapt && { leapt }) });
    at += now;
    left -= now;
  }
  return all;
}

/** Whether both say the same, apart from what nobody hears. */
export function isSame(a: Course | undefined, b: Course | undefined): boolean {
  if (!a || !b) return a === b;
  const beginning = ({ device, from, speed }: Course) => (device ?? 0) - from / speed / RATE;
  return (
    a.film === b.film &&
    (a.device === null) === (b.device === null) &&
    a.speed === b.speed &&
    a.end === b.end &&
    String(a.again) === String(b.again) &&
    (a.again ? a.from === b.from : true) &&
    Math.abs(beginning(a) - beginning(b)) < CLOSE
  );
}

/** In seconds. What a device counts trembles more than that, and half a frame is longer. */
const CLOSE = 0.012;
