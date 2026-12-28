import { newId } from "../bridge/id.ts";
import type { Args, Frame, Outline, Point, Refused, Where } from "../bridge/messages.ts";
import { placeInside, wayInside } from "./frame.ts";

type Placement = Pick<Outline["placements"][number], "id" | "p" | "moves">;
/** By its id, what a placement goes along with. */
type Along = (id: string) => string | undefined;

/** What a hand does with things: it drags them, or their whole path, or says "now be here". */
export type How = "drag" | "whole" | "here";
/** A moment of a film, or one of a scene. */
export type When = { T: number } | { t: number };
/**
 * One thing that goes with a hand: the command without the new place, and the old place. That is
 * one in the world for a point, and otherwise as seen from what it is `within`, like the new one.
 */
export type Goes = { from: Point; within: Frame | null } & (
  | { name: "motion.setPointAt"; args: Omit<Args["motion.setPointAt"], "p"> }
  | { name: "placement.move"; args: Omit<Args["placement.move"], "p"> }
);

/** Whether one of these takes this along, through whatever is between them. */
function isTaken(id: string, by: Set<string>, along: Along): boolean {
  // A broken project can go around.
  const seen = new Set([id]);
  for (let up = along(id); up !== undefined && !seen.has(up); up = along(up)) {
    if (by.has(up)) return true;
    seen.add(up);
  }
  return false;
}

/** Those that no other one of them takes along. */
export function leading<One extends { id: string }>(all: One[], along: Along): One[] {
  const by = new Set(all.map(({ id }) => id));
  return all.filter(({ id }) => !isTaken(id, by, along));
}

/**
 * What a hand does to each of these, and why it leaves some where they are. What has no path
 * never gets one by being dragged. What goes along with another one that goes is taken by that.
 * The new ids stay the same, however far the hand goes.
 */
export function going(
  placements: Placement[],
  where: (Where | Refused)[],
  when: When,
  how: How,
  along: Along,
): { goes: Goes[]; stays: string[] } {
  const all = placements.map(({ id, p, moves }, at): Goes | string => {
    const now = where[at];
    const path = how === "here" || (how === "drag" && moves);
    if (!now || "refused" in now) return now?.refused.say ?? "it is not there";
    const within = now.in;
    if (!wayInside(within, [0, 0, 0])) return "what it goes along with has no size now";
    if (path) {
      const ids = { take: newId("tk"), layer: newId("ly"), point: newId("pt"), start: newId("pt") };
      const args = { placement: id, ...when, ...ids };
      return { name: "motion.setPointAt", args, from: now.p, within };
    }
    if (!p) return "its position is not a fixed value";
    return { name: "placement.move", args: { placement: id }, from: p, within };
  });
  const by = new Set(all.flatMap((one) => (typeof one === "string" ? [] : [one.args.placement])));
  const own = all.filter((_, at) => !isTaken(placements[at]?.id ?? "", by, along));
  return {
    goes: own.filter((one) => typeof one !== "string"),
    stays: own.filter((one) => typeof one === "string"),
  };
}

/** All of them go the same way, as one step. These are the arguments of a `batch`. */
export function together(name: string, goes: Goes[], by: Point): Args["batch"] {
  const plus = (a: Point, b: Point): Point => [a[0] + b[0], a[1] + b[1], a[2] + b[2]];
  const commands = goes.map(({ from, within, ...one }) => {
    const p =
      one.name === "placement.move"
        ? plus(from, wayInside(within, by) ?? [0, 0, 0])
        : (placeInside(within, plus(from, by)) ?? from);
    return one.name === "placement.move"
      ? { name: one.name, args: { ...one.args, p } }
      : { name: one.name, args: { ...one.args, p } };
  });
  return { name, commands };
}
