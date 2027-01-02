import type { Rate } from "../bridge/time.ts";
import { nearestFrame, startOf } from "../bridge/time.ts";
import type { Part } from "./play.ts";

/** The part of a scene that is put into a film, in its own time. An end can still be missing. */
export type Source = { scene: string; camera?: string | undefined; from?: number; to?: number };
/** Where it begins and ends: in the scene, and in the film. */
export type Four = { from?: number; to?: number; t?: number; until?: number };
type Film = {
  /** What was chosen of it. */
  part: Part;
  /** The moment that is seen of it, or that was seen last. */
  head: number;
  fps: Rate;
};

export const MORE = 'Choose where it ends too: "Scene part to here", or a part of the film';

/** The part when this moment is its beginning or its end. The other one goes when it is behind. */
export function sourceWith(is: Source, end: "from" | "to", t: number): Source {
  const now = { ...is, [end]: t };
  if (now.from === undefined || now.to === undefined || now.from < now.to) return now;
  const { from: _, to: __, ...rest } = is;
  return { ...rest, [end]: t };
}

/**
 * The moments that count. What was chosen does, and where nothing was it is what is seen: of the
 * scene `now`, when it is on screen. Three are enough.
 */
export function fourOf(is: Source, now: number | undefined, film: Film): Four | undefined {
  const { from, to } = is;
  const scene = { from: from ?? (to === undefined ? now : undefined), to };
  const { part, fps } = film;
  // The last frame that was chosen is in the part too.
  const end = part.to === null ? undefined : startOf(nearestFrame(part.to, fps) + 1, fps);
  const t = part.from ?? (end === undefined ? film.head : undefined);
  const four = { ...scene, t, until: end };
  const all = Object.entries(four).filter(([, t]) => t !== undefined);
  return all.length < 3 ? undefined : Object.fromEntries(all);
}

/** How many frames both parts have, when that is not the same. */
export function unlike({ from, to, t, until }: Four, fps: Rate): [number, number] | undefined {
  if (from === undefined || to === undefined || t === undefined || until === undefined) return;
  const frames = (a: number, b: number) => nearestFrame(b, fps) - nearestFrame(a, fps);
  const both: [number, number] = [nearestFrame(Math.abs(to - from), fps), frames(t, until)];
  return both[0] === both[1] ? undefined : both;
}

export const framesText = (n: number) => `${n} ${n === 1 ? "frame" : "frames"}`;
