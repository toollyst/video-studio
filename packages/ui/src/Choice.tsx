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
};

/** Whoever shows one makes a new list each time, and it is only drawn again for another one. */
export function Choice({ options, choose, ...more }: ChoiceProps) {
  return <Select {...more} options={useSame(options)} choose={useSteady(choose)} />;
}

/** With more than these, only the chosen one is there until somebody comes to choose. */
const MANY = 100;

const Select = memo(function Select({ label, does, value, options, choose }: ChoiceProps) {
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
        onChange={({ target: { value } }) => afterSent(() => choose(value))}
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
