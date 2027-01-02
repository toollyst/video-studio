import { memo, useState } from "react";
import { afterSent } from "./typed.ts";
import { useSame, useSteady } from "./use.ts";

type ChoiceProps = {
  label: string;
  /** What the page calls that which it does. */
  does: string;
  value: string;
  options: [id: string, name: string][] | undefined;
  choose: (id: string) => void;
  /**
   * Whether it only says what a button beside it does then. It has to count before that is
   * pressed, also while something that was typed is on its way.
   */
  atOnce?: boolean;
};

/** Whoever shows one makes a new list each time, and it is only drawn again for another one. */
export function Choice({ options, choose, ...more }: ChoiceProps) {
  return <Select {...more} options={useSame(options)} choose={useSteady(choose)} />;
}

/** With more than these, only the chosen one is there until somebody comes to choose. */
const MANY = 100;

const Select = memo(function Select(props: ChoiceProps) {
  const { label, does, value, options, choose, atOnce } = props;
  const [open, setOpen] = useState(false);
  const all = open || !options || options.length <= MANY;
  // Before the browser shows them.
  const come = all ? undefined : () => setOpen(true);
  return (
    <label>
      {label}{" "}
      <select
        data-do={does}
        value={value}
        onChange={({ target: { value } }) =>
          atOnce ? choose(value) : afterSent(() => choose(value))
        }
        onFocus={come}
        onPointerDown={come}
      >
        {(all ? options : options.filter(([id]) => id === value))?.map(([id, name]) => (
          <option key={id} value={id}>
            {name}
          </option>
        ))}
      </select>
    </label>
  );
});
