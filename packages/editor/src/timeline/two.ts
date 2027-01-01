import type { FilmFrames, Outline } from "../bridge/messages.ts";
import { byId } from "../names.ts";
import type { Body, Edge } from "./Blocks.tsx";
import { type Cut, frameOf } from "./trims.ts";

/** One frame of a shot, counted from its beginning, or from its end below 0. */
type Frame = { shot: string; k: number };
/** The two frames that say whether a cut is right, and what each of them is. */
export type Two = { says: string; of: Frame }[];

/**
 * Those of what a hand holds, or of a cut. Nothing where there is only one, like at the beginning
 * of the film: then the picture of the moment is the one.
 */
export function twoOf(
  of: Edge | Body | Cut,
  frames: FilmFrames,
  outline: Outline,
): Two | undefined {
  const all = frames.shots.filter((is) => is.frames > 0).map(({ shot }) => shot);
  const number = (id: string) => byId(outline.shots, id)?.number ?? "";
  const ends = (id: string) => ({ says: `End of ${number(id)}`, of: { shot: id, k: -1 } });
  const begins = (id: string) => ({ says: `Beginning of ${number(id)}`, of: { shot: id, k: 0 } });
  const beside = (front: string | undefined, back: string | undefined) =>
    front && back && all.includes(front) && all.includes(back)
      ? [ends(front), begins(back)]
      : undefined;
  if ("slip" in of) return all.includes(of.slip) ? [begins(of.slip), ends(of.slip)] : undefined;
  if (!("slide" in of || "edge" in of)) return beside(of.front, of.back);
  const at = all.indexOf("slide" in of ? of.slide : of.shot);
  if ("slide" in of) return beside(all[at - 1], all[at + 1]);
  return of.edge === "end" ? beside(of.shot, all[at + 1]) : beside(all[at - 1], of.shot);
}

/** Those of a cut, as long as the frame on screen is one of the two beside it. */
export function twoAt(cut: Cut, n: number, frames: FilmFrames, outline: Outline): Two | undefined {
  const at = frameOf(frames, cut);
  return n === at || n === at - 1 ? twoOf(cut, frames, outline) : undefined;
}
