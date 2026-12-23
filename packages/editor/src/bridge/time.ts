/** Time is counted in flicks: whole numbers that every common frame rate divides. */
export const FLICKS_PER_SECOND = 705_600_000;

export function flicks(seconds: number): number {
  return Math.round(seconds * FLICKS_PER_SECOND);
}
