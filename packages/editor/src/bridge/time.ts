/** Time is counted in flicks: whole numbers that every common frame rate divides. */
export const FLICKS_PER_SECOND = 705_600_000;

export function flicks(seconds: number): number {
  return Math.round(seconds * FLICKS_PER_SECOND);
}

type Rate = [frames: number, seconds: number];

const oneFrame = ([frames, seconds]: Rate) => (FLICKS_PER_SECOND * seconds) / frames;

/** The moment frame `n` begins, in flicks. */
export function startOf(n: number, rate: Rate): number {
  return n * oneFrame(rate);
}

/** The frame that begins nearest to a moment, and of two equally near ones the later. */
export function nearestFrame(flicks: number, rate: Rate): number {
  return Math.round(flicks / oneFrame(rate));
}
