import { memo } from "react";
import type { Name } from "./bridge/messages.ts";
import { useSame, useSteady } from "./use.ts";

type ChoiceProps = {
  label: string;
  does: Name;
  value: string;
  options: [id: string, name: string][] | undefined;
  choose: (id: string) => void;
};

/** Whoever shows one makes a new list each time, and it is only drawn again for another one. */
export function Choice({ options, choose, ...more }: ChoiceProps) {
  return <Select {...more} options={useSame(options)} choose={useSteady(choose)} />;
}

const Select = memo(function Select({ label, does, value, options, choose }: ChoiceProps) {
  return (
    <label>
      {label}{" "}
      <select data-do={does} value={value} onChange={({ target }) => choose(target.value)}>
        {options?.map(([id, name]) => (
          <option key={id} value={id}>
            {name}
          </option>
        ))}
      </select>
    </label>
  );
});
