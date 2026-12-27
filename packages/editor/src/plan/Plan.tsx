import { useTyped } from "@kopfkino/ui";
import type { ReactNode } from "react";
import { Do } from "../Do.tsx";
import { Panel } from "../Panel.tsx";
import type { Cells } from "../values/cells.ts";
import type { Planned } from "./usePlan.ts";

type Props = {
  plan: Planned;
  /** The picture that is not the big one. */
  children: ReactNode;
  /** Whether the big one shows the plan. */
  swapped: boolean;
};

/** The scene from above, beside what is filmed. */
export function Plan({ plan, read, swapped, children }: Props & Pick<Cells, "read">) {
  return (
    <Panel is="plan" label="Plan">
      {children}
      <Do name="view.swap" aria-pressed={swapped}>
        Swap
      </Do>{" "}
      <Tools plan={plan} read={read} />
    </Panel>
  );
}

/** What can be done with the plan, wherever it is seen. */
export function Tools({ plan, read }: Pick<Props, "plan"> & Pick<Cells, "read">) {
  return (
    <>
      <Do name="plan.fit" given={{ what: "all" }}>
        All
      </Do>{" "}
      <Do name="plan.fit" given={{ what: "chosen" }}>
        Chosen
      </Do>{" "}
      <Do name="plan.turn" aria-pressed={(plan.plan?.tilt ?? 0) > 0}>
        From the side
      </Do>{" "}
      <Cut plan={plan} read={read} />
    </>
  );
}

function Cut({ plan: { cut, setCut }, read }: Pick<Props, "plan"> & Pick<Cells, "read">) {
  const is = cut === undefined ? "" : `${cut}`;
  const typing = useTyped(is, async (text) => {
    const height = text.trim() ? await read({ text, as: "length" }) : undefined;
    if (text.trim() && height === undefined) return false;
    setCut(height);
    return true;
  });
  return (
    <label>
      Cut at <input data-do="plan.cut" size={5} placeholder="nowhere" {...typing} /> m
    </label>
  );
}
