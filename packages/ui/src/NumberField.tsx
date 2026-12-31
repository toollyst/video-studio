import { useState } from "react";

type NumberFieldProps = {
  label: string;
  /** What the page calls that which it does. */
  does: string;
  value: number;
  min: number;
  max: number;
  step?: number;
  /** Takes the number, or says why it cannot be that. */
  set: (is: number) => string | undefined;
};

/**
 * One number, with the little arrows of the browser. It counts while it is typed, and what is
 * typed stays there until that is over, also when it is nothing yet.
 */
export function NumberField({ label, does, value, set, ...range }: NumberFieldProps) {
  const [text, setText] = useState<string>();
  const [wrong, setWrong] = useState<string>();
  return (
    <>
      <label>
        {label}{" "}
        <input
          type="number"
          data-do={does}
          {...range}
          value={text ?? value}
          onChange={({ target }) => {
            setText(target.value);
            setWrong(target.value === "" ? undefined : set(target.valueAsNumber));
          }}
          onKeyDown={({ key }) => (key === "Enter" || key === "Escape") && setText(undefined)}
          // What was wrong stays to be read until somebody comes back.
          onFocus={() => setWrong(undefined)}
          onBlur={() => setText(undefined)}
        />{" "}
      </label>
      {wrong && <span role="status">{wrong} </span>}
    </>
  );
}
