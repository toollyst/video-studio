import type { Drag } from "../bridge/drag.ts";
import { newId } from "../bridge/id.ts";
import type { Args, Point } from "../bridge/messages.ts";
import { leading } from "./command.ts";
import type { Moving, Touched } from "./hand.ts";
import { type Axis, growWith, inParts, inSteps, type Taken, turnWith } from "./rings.ts";

type Keys = { whole: boolean; alone: boolean };
type With = Touched & { spin: Taken };

const NUMBER: Record<Axis, 0 | 1 | 2> = { x: 0, y: 1, z: 2 };

/**
 * Turns or sizes what is chosen with a hand that took a ring or a small square. `snaps` is
 * whether that goes in steps. Nothing when nothing of it can be turned.
 */
export function spinning(
  { moment, sight, spot, spin, placements, where, along }: With,
  { whole, alone }: Keys,
  start: () => Drag,
  snaps: () => boolean,
): Moving | undefined {
  const { is, about, angles } = spin;
  const there = placements.filter((_, at) => {
    const now = where[at];
    return now !== undefined && !("refused" in now);
  });
  const ones = leading(there, along).map(({ id: placement }) => ({
    ...{ placement, ...moment.when, take: newId("tk"), layer: newId("ly") },
    ...{ point: newId("pt"), start: newId("pt") },
  }));
  if (ones.length === 0) return undefined;
  const drag = start();
  const all = (name: string, command: "placement.turnBy" | "placement.growBy", more: object) => {
    const commands = ones.map((one) => ({ name: command, args: { ...one, ...more } }));
    drag.update({ name, commands } as Args["batch"]);
  };
  let [says, went] = ["", false];
  const move = {
    turn(name: Axis, normal: Point) {
      const by = turnWith(sight, spin, spot);
      const own = about ? undefined : angles?.[NUMBER[name]];
      const around = about ? { around: normal, about } : { axis: name };
      return (to: typeof spot, other: boolean) => {
        const far = by(to);
        const turn = snaps() !== other ? inSteps(far, own) : Math.round(far * 100) / 100;
        went = turn !== 0;
        says = `${((own ?? 0) + turn).toFixed(own === undefined ? 1 : 2)}°`;
        all(whole ? "Turn with the whole path" : "Turn", "placement.turnBy", {
          ...{ by: turn, ...around },
          ...(whole && { whole }),
        });
      };
    },
    size(way: Point) {
      const by = growWith(sight, spin, spot);
      const only = { ...(alone && { along: way }), ...(about && { about }) };
      return (to: typeof spot, other: boolean) => {
        const far = by(to);
        const size = snaps() !== other ? inParts(far) : far;
        went = size !== 1;
        says = `× ${size}`;
        all("Size", "placement.growBy", { by: size, ...only });
      };
    },
  };
  return {
    get says() {
      return says;
    },
    to: is.is === "turn" ? move.turn(is.name, is.normal) : move.size(is.along),
    commit: () => drag.commit(() => went),
    cancel: drag.cancel,
  };
}
