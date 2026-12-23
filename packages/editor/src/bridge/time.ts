/** Time is counted in flicks: whole numbers that every common frame rate divides. */
export const FLICKS_PER_SECOND = 705_600_000;

export function flicks(seconds: number): number {
  return Math.round(seconds * FLICKS_PER_SECOND);
}

/** `[24000, 1001]` is 24000 frames in 1001 seconds. */
export type Rate = [frames: number, seconds: number];

const oneFrame = ([frames, seconds]: Rate) => (FLICKS_PER_SECOND * seconds) / frames;

/** The first whole flick of frame `n`, exactly the one that the engine counts. */
export function startOf(n: number, [frames, seconds]: Rate): number {
  // The products are bigger than what an ordinary number holds.
  const [all, rate] = [BigInt(n) * BigInt(FLICKS_PER_SECOND) * BigInt(seconds), BigInt(frames)];
  return Number((all + rate - 1n) / rate);
}

/** Frame `n` as people write it: hours, minutes, seconds and frames. None is left out. */
export function timecode(n: number, [frames, seconds]: Rate): string {
  const rate = Math.max(1, Math.round(frames / seconds));
  const all = [n / rate / 3600, (n / rate / 60) % 60, (n / rate) % 60, n % rate];
  return all.map((part) => String(Math.floor(part)).padStart(2, "0")).join(":");
}

/** The frame that begins nearest to a moment, and of two equally near ones the later. */
export function nearestFrame(flicks: number, rate: Rate): number {
  return Math.round(flicks / oneFrame(rate));
}

/** When frame `n` begins in microseconds, always counted from the beginning of the film. */
export function timestampOf(n: number, [frames, seconds]: Rate): number {
  const [all, rate] = [BigInt(n) * BigInt(seconds) * 1_000_000n, BigInt(frames)];
  return Number((2n * all + rate) / (2n * rate));
}

/**
 * The frames of a film that have to be there as a whole, so that a player can begin with them:
 * the first one of every shot, and one when there was none for two seconds.
 */
export function keyFrames(count: number, cuts: number[], [frames, seconds]: Rate): Set<number> {
  const most = Math.ceil((2 * frames) / seconds);
  const starts = [...new Set([0, ...cuts])].filter((n) => n < count).sort((a, b) => a - b);
  const keys = starts.flatMap((start, at) => {
    const length = (starts[at + 1] ?? count) - start;
    return Array.from({ length: Math.ceil(length / most) }, (_, n) => start + n * most);
  });
  return new Set(keys);
}
