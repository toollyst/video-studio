import { Choice } from "@kopfkino/ui";
import type { ReactNode } from "react";
import type { Args } from "../bridge/messages.ts";
import { Do } from "../Do.tsx";
import { Panel } from "../Panel.tsx";

export type SmallWhat = Args["view.small"]["what"];

type Props = {
  /** The picture itself. */
  canvas: ReactNode;
  what: SmallWhat;
  choose: (what: SmallWhat) => void;
  /** Whether the big one shows what this one showed. */
  swapped: boolean;
  folded: boolean;
  /** What else can be done with what it shows. */
  children?: ReactNode;
};

/** A second look at the same moment, over a corner of the big picture. */
export function Small({ canvas, what, choose, swapped, folded, children }: Props) {
  return (
    <Panel is="small" label="Beside the picture">
      <div hidden={folded}>{canvas}</div>
      <Choice
        label="Small picture"
        does="view.small"
        value={what}
        options={[
          ["above", "From above"],
          ["chosen", "Chosen thing"],
        ]}
        choose={(what) => choose(what as SmallWhat)}
      />{" "}
      <Do name="view.swap" aria-pressed={swapped}>
        Swap
      </Do>{" "}
      <Do name="view.hide">{folded ? "Show" : "Hide"}</Do> {!folded && children}
    </Panel>
  );
}
