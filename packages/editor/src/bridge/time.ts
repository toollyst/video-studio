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
  // Without its rest it goes towards 0, and that is the first whole one only below 0.
  return Number(all > 0n ? (all + rate - 1n) / rate : all / rate);
}

/**
 * What frame `n` is called in a film whose first one is called `start`, exactly as `Timecode` in
 * `kino_math` writes it: hours, minutes, seconds and frames. A start that there is not counts as 0.
 */
export function timecode(n: number, rate: Rate, start = ""): string {
  const names = Math.max(1, Math.round(rate[0] / rate[1]));
  const digits = Math.max(2, `${names - 1}`.length);
  const out = leftOut(rate);
  const [, ...parts] = /^(\d\d):(\d\d):(\d\d)[:;](\d\d+)$/.exec(start) ?? [];
  const [h = 0, m = 0, s = 0, f = 0] = parts.map(Number);
  let drop = start[8] === ";";
  const isThere = drop ? out > 0 && (m % 10 === 0 || s > 0 || f >= out) : true;
  const fits = m < 60 && s < 60 && f < names && (parts[3]?.length ?? 0) <= digits;
  let at = n;
  if (parts.length > 0 && isThere && fits) {
    const minutes = h * 60 + m;
    at += (minutes * 60 + s) * names + f - (drop ? out * (minutes - Math.floor(minutes / 10)) : 0);
  } else drop = false;
  let all = Math.abs(at);
  if (drop) {
    // The first of ten minutes has all of its names, and the others leave out `out` of them.
    const [ten, minute] = [600 * names - 9 * out, 60 * names - out];
    const minutes = Math.max(0, Math.floor(((all % ten) - 60 * names) / minute) + 1);
    all += out * (9 * Math.floor(all / ten) + minutes);
  }
  const seconds = Math.floor(all / names);
  const [hour, minute, second] = [seconds / 3600, (seconds / 60) % 60, seconds % 60].map((x) =>
    `${Math.floor(x)}`.padStart(2, "0"),
  );
  const frame = `${all % names}`.padStart(digits, "0");
  return `${at < 0 ? "-" : ""}${hour}:${minute}:${second}${drop ? ";" : ":"}${frame}`;
}

/** How the frames of what begins at 0 are counted: like those of a film, also with drop frame. */
export type Count = {
  rate: Rate;
  /** What 0 is called. */
  zero: string;
  /** What the first frame of the film is called. */
  start: string;
};
export const countOf = (film?: { fps: Rate; startTimecode: string }): Count => ({
  rate: film?.fps ?? [24, 1],
  zero: film?.startTimecode[8] === ";" ? "00:00:00;00" : "",
  start: film?.startTimecode ?? "",
});

/**
 * What a moment of a scene or a length is called, and what that does not say. Whatever is nearer
 * to a frame than a thousandth of a second is the same moment for the engine.
 */
export function called(t: number, { rate, zero }: Omit<Count, "start">) {
  const n = nearestFrame(t, rate);
  const between = Math.abs(t - startOf(n, rate)) >= FLICKS_PER_SECOND / 1000;
  const exact = `${Number((t / FLICKS_PER_SECOND).toFixed(6))} s`;
  return { text: timecode(n, rate, zero), between, exact };
}

/** The same in a text. Between two frames there is a `~` behind it. */
export function timeText(t: number, count: Omit<Count, "start">): string {
  const { text, between } = called(t, count);
  return between ? `${text}~` : text;
}

/** So many frames later, and as far from the nearest frame as before. */
export function movedBy(t: number, frames: number, { rate }: Count): number {
  const n = nearestFrame(t, rate);
  return startOf(n + frames, rate) + t - startOf(n, rate);
}

/** How many names a minute leaves out with drop frame. 0 where there is no such thing. */
export const leftOut = ([frames, seconds]: Rate) =>
  [30_000, 60_000].indexOf((frames * 1001) / seconds) * 2 + 2;

/**
 * How long something is, in seconds and frames. Both of its ends go to the nearest frame, as in the
 * engine, so of two equally long ones one can have a frame more: it depends on where they begin.
 */
export function lengthText(flicks: number, rate: Rate, start = 0): string {
  const seconds = Math.round((flicks / FLICKS_PER_SECOND) * 1000) / 1000;
  const frames = nearestFrame(start + Math.max(flicks, 0), rate) - nearestFrame(start, rate);
  return `${seconds} s · ${frames} f`;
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

/** So many seconds as somebody says it, no finer than it is known. */
export function inWords(seconds: number): string {
  const all = Math.max(1, Math.round(seconds));
  const [h, min, s] = [Math.floor(all / 3600), Math.floor(all / 60) % 60, all % 60];
  if (h > 0) return min > 0 ? `${h} h ${min} min` : `${h} h`;
  if (min > 0) return s > 0 ? `${min} min ${s} s` : `${min} min`;
  return `${s} s`;
}
