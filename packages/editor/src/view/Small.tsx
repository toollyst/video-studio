import type { ReactNode } from "react";
import type { Args } from "../bridge/messages.ts";
import { Choice } from "../Choice.tsx";
import { Panel } from "../Panel.tsx";

export type SmallWhat = Args["view.small"]["what"];

type Props = {
  /** The picture itself. */
  canvas: ReactNode;
  what: SmallWhat;
  choose: (what: SmallWhat) => void;
  /** Shows in the big one what this one shows, and the other way round. */
  swap: () => void;
  swapped: boolean;
  folded: boolean;
  fold: () => void;
};

/** A second look at the same moment, over a corner of the big picture. */
export function Small({ canvas, what, choose, swap, swapped, folded, fold }: Props) {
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
      <button type="button" data-do="view.swap" aria-pressed={swapped} onClick={swap}>
        Swap
      </button>{" "}
      <button type="button" data-do="view.hide" onClick={fold}>
        {folded ? "Show" : "Hide"}
      </button>
    </Panel>
  );
}
