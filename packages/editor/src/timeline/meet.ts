import type { Answers, Refused } from "../bridge/messages.ts";
import { nearestFrame, type Rate, startOf } from "../bridge/time.ts";

type Said = Exclude<Answers["timeline.rows"], Refused>;

/** Where something that a hand drags through the time comes to. */
export type Come = {
  /** Which of the moments that it brings along comes there. */
  ref: number;
  at: number;
  /** Whether that is one of the moments that it can meet, and no frame that is only near. */
  met: boolean;
};

/**
 * What a hand brings along by `by` comes to the nearest of `others` that is within `reach` of any
 * of its moments, and of two equally near ones to the first. When none is, its first moment comes
 * to the nearest frame.
 */
export function meet(
  by: number,
  its: number[],
  others: number[],
  reach: number,
  rate: Rate,
): Come | undefined {
  let [best, near]: [Come | undefined, number] = [undefined, reach];
  its.forEach((moment, ref) => {
    for (const at of others) {
      const far = Math.abs(moment + by - at);
      if (best ? far < near : far <= near) [best, near] = [{ ref, at, met: true }, far];
    }
  });
  const [first] = its;
  if (best || first === undefined) return best;
  return { ref: 0, at: startOf(nearestFrame(first + by, rate), rate), met: false };
}

/**
 * All moments that something dragged can meet: `now`, those at which shots begin and end, and
 * then the marks of the rows that are seen, without those of what moves along.
 */
export function othersIn(
  { rows, cameras, used }: Said,
  now: number,
  cuts: number[],
  along: string[],
  /** More of them that do not stand in the rows. */
  more: number[] = [],
): number[] {
  const marks = [...rows, ...(cameras ? [cameras] : [])].flatMap((row) => row.marks);
  const rest = marks.filter(({ placement }) => !along.includes(placement));
  const until = rest.flatMap(({ until }) => until ?? []);
  // The last moment that a shot shows is a flick before the next one begins.
  const ends = used.flatMap(({ from, to }) => [from, to + 1]);
  return [now, ...cuts, ...ends, ...rest.map(({ at }) => at), ...until, ...more];
}
