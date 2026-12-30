import type { Level } from "../bridge/messages.ts";
import { RANGES, wrongIn } from "./levels.ts";

const LEVELS: [keyof Level, string][] = [
  ["points", "Points"],
  ["samples", "Edges"],
  ["ways", "Corners"],
  ["pictures", "Pictures when still"],
];

type LevelsProps<Of> = {
  level: Of;
  change: (to: Partial<Of>) => void;
  does?: "view.quality" | "export.how";
};

/** The numbers themselves. Files have only two of them. */
export function Levels<Of extends Partial<Level>>(props: LevelsProps<Of>) {
  const { level, change, does = "view.quality" } = props;
  return LEVELS.map(([name, label]) => {
    const value = level[name];
    if (value === undefined) return null;
    const [min, max] = RANGES[name];
    // Only 1 and 4 are possible there, and the first step from 1 is 4.
    const step = name === "points" ? 0.1 : name === "samples" ? 3 : 1;
    return (
      <label key={name}>
        {label}{" "}
        <input
          type="number"
          data-do={does}
          {...{ min, max, step, value }}
          onChange={({ target }) => {
            const is = target.valueAsNumber;
            if (!wrongIn({ [name]: is })) change({ [name]: is } as Partial<Of>);
          }}
        />{" "}
      </label>
    );
  });
}
