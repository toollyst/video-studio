import { useState } from "react";
import type { Level } from "../bridge/messages.ts";
import { RANGES, wrongIn } from "./levels.ts";

const LEVELS: [keyof Level, string][] = [
  ["points", "Points"],
  ["samples", "Edges"],
  ["ways", "Corners"],
  ["within", "How far for them"],
  ["shadows", "Shadows"],
  ["soft", "Softest rim"],
  ["lamps", "Shadows of a lamp"],
  ["faint", "Lamps end at"],
  ["blur", "Out of focus"],
  ["widest", "Largest circle"],
  ["streaks", "Motion blur at"],
  ["longest", "Longest streak"],
  ["pictures", "Pictures when still"],
];

type LevelsProps<Of> = {
  level: Of;
  change: (to: Partial<Of>) => void;
  does?: "view.quality" | "export.how";
};

/** How much one step is. Only 1 and 4 are possible for `samples`, and the step from 1 is 4. */
const STEPS: Partial<Record<keyof Level, number>> = {
  ...{
    points: 0.1,
    samples: 3,
    within: 0.1,
    shadows: 0.25,
    lamps: 64,
    faint: 0.0001,
    widest: 0.01,
    longest: 0.01,
  },
};

/** The numbers themselves. Files have not all of them. */
export function Levels<Of extends Partial<Level>>(props: LevelsProps<Of>) {
  const { level, change, does = "view.quality" } = props;
  const [wrong, setWrong] = useState<string>();
  const fields = LEVELS.map(([name, label]) => {
    const value = level[name];
    if (value === undefined) return null;
    const [min, max] = RANGES[name];
    const step = STEPS[name] ?? 1;
    return (
      <label key={name}>
        {label}{" "}
        <input
          type="number"
          data-do={does}
          {...{ min, max, step, value }}
          onChange={({ target }) => {
            const is = target.valueAsNumber;
            const why = wrongIn({ [name]: is });
            setWrong(why?.replace(`"${name}"`, `"${label}"`));
            if (!why) change({ [name]: is } as Partial<Of>);
          }}
        />{" "}
      </label>
    );
  });
  return (
    <>
      {fields}
      {wrong && <span role="status">{wrong}</span>}
    </>
  );
}
