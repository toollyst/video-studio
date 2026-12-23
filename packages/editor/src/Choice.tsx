import type { Name } from "./bridge/messages.ts";

type ChoiceProps = {
  label: string;
  does: Name;
  value: string;
  options: [id: string, name: string][] | undefined;
  choose: (id: string) => void;
};

export function Choice({ label, does, value, options, choose }: ChoiceProps) {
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
}
