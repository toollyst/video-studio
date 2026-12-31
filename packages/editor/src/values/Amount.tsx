import { NumberCells } from "@kopfkino/ui";
import { use, useRef } from "react";
import { refused } from "../all/app.ts";
import type { Name } from "../bridge/messages.ts";
import { CellsContext } from "./cells.ts";
import { TITLE } from "./Numbers.tsx";

type AmountProps = {
  label: string;
  does: Name;
  value: number;
  min: number;
  max: number;
  /** How much one pixel is. */
  step?: number;
  /** Takes the number, or says why it cannot be that. */
  set: (is: number) => string | undefined;
};

/** One number that belongs to the page and not to the film. It is typed and dragged like those. */
export function Amount({ label, does, value, min, max, step = 1, set }: AmountProps) {
  const cells = use(CellsContext);
  /** What it was when a hand took it. */
  const from = useRef(value);
  return (
    <NumberCells
      {...{ does, min, max, step, title: TITLE }}
      labels={[label]}
      values={[value]}
      show={String}
      read={async (text, now) => cells?.read({ text, as: "number", now })}
      enter={async ([is = value]) => {
        const no = set(is);
        return !!cells?.understood(no ? refused("outOfRange", no) : {});
      }}
      pulls={does}
      pull={() => {
        from.current = value;
        return {
          update: (values) => void set(values()[0] ?? value),
          commit: async () => {},
          cancel: async () => set(from.current),
        };
      }}
    />
  );
}
