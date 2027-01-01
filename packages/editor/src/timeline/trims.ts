import type { FilmFrames } from "../bridge/messages.ts";
import { startOf } from "../bridge/time.ts";
import type { Edge } from "./Blocks.tsx";

/** Where one shot ends and the next one begins. A film also begins at one, and ends at one. */
export type Cut = { front?: string | undefined; back?: string | undefined };
/** What is trimmed there: the end of the one before, the beginning of the one after, or both. */
export type Side = "front" | "back" | "both";
export type Trims = { cut: Cut; side: Side };

const on = ({ shots }: FilmFrames) => shots.filter(({ frames }) => frames > 0);
const its = (frames: FilmFrames, id: string | undefined) =>
  on(frames).find(({ shot }) => shot === id);

/** All of them, in the order of the film. */
export function cutsOf(frames: FilmFrames): Cut[] {
  const all = on(frames).map(({ shot }) => shot);
  return all.length === 0
    ? []
    : [...all, undefined].map((back, at) => ({ front: all[at - 1], back }));
}

/** At which frame the one after it begins. */
export function frameOf(frames: FilmFrames, { front, back }: Cut): number {
  const [before, after] = [its(frames, front), its(frames, back)];
  return after?.first ?? (before ? before.first + before.frames : 0);
}

/** The place of this one among all, or of the one that is nearest to frame `n`. */
export function placeOf(frames: FilmFrames, cut: Cut | undefined, n: number): number {
  const all = cutsOf(frames);
  const at = all.findIndex(({ front, back }) => cut && front === cut.front && back === cut.back);
  if (at >= 0) return at;
  const far = (one: Cut) => Math.abs(frameOf(frames, one) - n);
  // Of two that are as near it is the later one, where somebody is who just came to a shot.
  return all.reduce((best, one, at) => (far(one) <= far(all[best] ?? one) ? at : best), 0);
}

/** Where somebody begins who is at frame `n`, and the frame to look at. */
export function beginAt(
  frames: FilmFrames,
  joint: Cut | undefined,
  n: number,
): { trims: Trims; shows: number } | undefined {
  const cut = cutsOf(frames)[placeOf(frames, joint, n)];
  // At the two ends of the film there is only one side, and everywhere else both are meant.
  return (
    cut && { trims: { cut, side: "both" }, shows: shownAt(frames, cut, sideAt(cut, "both"), 0) }
  );
}

/** What can be trimmed there of what somebody wants to. */
export const sideAt = ({ front, back }: Cut, side: Side): Side =>
  !front ? "back" : back ? side : "front";

/** The command for that, and its arguments but for how much. */
export function edgeOf({ front = "", back = "" }: Cut, side: Side): [name: string, edge: Edge] {
  if (side === "both") return ["shot.roll", { front, back }];
  const [shot, edge] = side === "front" ? [front, "end" as const] : [back, "start" as const];
  return ["shot.trim", { shot, edge }];
}

/** How many frames later it can be at least and at most, so that one is left of each shot. */
export function limitsOf(frames: FilmFrames, cut: Cut, side: Side): [least: number, most: number] {
  const [front, back] = [its(frames, cut.front), its(frames, cut.back)];
  const least = side !== "back" && front ? 1 - front.frames : Number.NEGATIVE_INFINITY;
  const most = side !== "front" && back ? back.frames - 1 : Number.POSITIVE_INFINITY;
  return [least, most];
}

/** The frame that says best where to cut, when it is so many later: the last or first one. */
export function shownAt(frames: FilmFrames, cut: Cut, side: Side, by: number): number {
  const at = frameOf(frames, cut);
  if (side === "back") return at;
  return side === "front" ? at + by - 1 : at + by;
}

/** How many more frames the film has then. */
export const longerBy = (side: Side, by: number): number =>
  side === "both" ? 0 : side === "front" ? by : -by;

/**
 * Where frame `n` of the film is that was `tried` frames longer or shorter there, when it is only
 * `by`. What is gone then was at the cut.
 */
export function movedTo(
  n: number,
  frames: FilmFrames,
  cut: Cut,
  side: Side,
  [tried, by]: [tried: number, by: number],
): number {
  const gone = longerBy(side, tried) - longerBy(side, by);
  const at = frameOf(frames, cut) + (side === "front" ? by : 0);
  if (n < at || gone <= 0) return n;
  return n >= at + gone ? n - gone : side === "front" ? at - 1 : at;
}

/** What the engine will say of the film after that. */
export function after(frames: FilmFrames, cut: Cut, side: Side, by: number): FilmFrames {
  const more = longerBy(side, by);
  let first = 0;
  const shots = frames.shots.map((is) => {
    const ends = is.shot === cut.front && side !== "back" ? by : 0;
    const begins = is.shot === cut.back && side !== "front" ? by : 0;
    const now = { ...is, first, start: startOf(first, frames.fps) };
    now.frames += ends - begins;
    first += now.frames;
    return now;
  });
  const all = frames.frames + more;
  return { ...frames, shots, frames: all, length: startOf(all, frames.fps) };
}
