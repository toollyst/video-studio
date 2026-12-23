import { newId } from "../bridge/id.ts";
import type { Args, Outline, Point, Refused, Where } from "../bridge/messages.ts";

type Placement = Pick<Outline["placements"][number], "id" | "p" | "moves">;

/** What a hand does with things: it drags them, or their whole path, or says "now be here". */
export type How = "drag" | "whole" | "here";
/** A moment of a film, or one of a scene. */
export type When = { T: number } | { t: number };
/** One thing that goes with a hand: the command without the new place, and the old place. */
export type Goes = { from: Point } & (
  | { name: "motion.setPointAt"; args: Omit<Args["motion.setPointAt"], "p"> }
  | { name: "placement.move"; args: Omit<Args["placement.move"], "p"> }
);

/**
 * What a hand does to each of these, and why it leaves some where they are. What has no path
 * never gets one by being dragged. The new ids stay the same, however far the hand goes.
 */
export function going(
  placements: Placement[],
  where: (Where | Refused)[],
  when: When,
  how: How,
): { goes: Goes[]; stays: string[] } {
  const [goes, stays]: [Goes[], string[]] = [[], []];
  for (const [at, { id, p, moves }] of placements.entries()) {
    const now = where[at];
    const path = how === "here" || (how === "drag" && moves);
    if (!now || "refused" in now) stays.push(now?.refused.say ?? "it is not there");
    else if (path) {
      const ids = { take: newId("tk"), layer: newId("ly"), point: newId("pt"), start: newId("pt") };
      goes.push({
        name: "motion.setPointAt",
        args: { placement: id, ...when, ...ids },
        from: now.p,
      });
    } else if (p) goes.push({ name: "placement.move", args: { placement: id }, from: p });
    else stays.push("its position is not a fixed value");
  }
  return { goes, stays };
}

/** All of them go the same way, as one step. These are the arguments of a `batch`. */
export function together(name: string, goes: Goes[], by: Point): Args["batch"] {
  const commands = goes.map(({ from, ...one }) => {
    const p: Point = [from[0] + by[0], from[1] + by[1], from[2] + by[2]];
    return one.name === "placement.move"
      ? { name: one.name, args: { ...one.args, p } }
      : { name: one.name, args: { ...one.args, p } };
  });
  return { name, commands };
}
