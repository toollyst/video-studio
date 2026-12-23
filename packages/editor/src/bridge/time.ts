/** Time is counted in flicks: whole numbers that every common frame rate divides. */
export const FLICKS_PER_SECOND = 705_600_000;

export function flicks(seconds: number): number {
  return Math.round(seconds * FLICKS_PER_SECOND);
}

type Rate = [frames: number, seconds: number];

const oneFrame = ([frames, seconds]: Rate) => (FLICKS_PER_SECOND * seconds) / frames;

/** The first whole flick of frame `n`, exactly the one that the engine counts. */
export function startOf(n: number, [frames, seconds]: Rate): number {
  // The products are bigger than what an ordinary number holds.
  const [all, rate] = [BigInt(n) * BigInt(FLICKS_PER_SECOND) * BigInt(seconds), BigInt(frames)];
  return Number((all + rate - 1n) / rate);
}

/** The frame that begins nearest to a moment, and of two equally near ones the later. */
export function nearestFrame(flicks: number, rate: Rate): number {
  return Math.round(flicks / oneFrame(rate));
}
