import type { Args, Command, Path } from "../bridge/messages.ts";
import { FLICKS_PER_SECOND } from "../bridge/time.ts";
import { Choice } from "../Choice.tsx";
import { Do } from "../Do.tsx";
import type { chosenOn } from "../move/path.ts";
import { Fields } from "./Fields.tsx";

type Props = {
  placement: string;
  /** Nothing until it is asked for. */
  path: Path | undefined;
  /** What is chosen of it. */
  on: ReturnType<typeof chosenOn>;
  run: (command: Command) => Promise<boolean>;
};

const SHAPES: [Args["motion.setPointShape"]["shape"], string][] = [
  ["auto", "Smooth"],
  ["corner", "Corner"],
  ["free", "By hand"],
];

/** Where something has to be and when, with a name for each, and the shape of the chosen one. */
export function Points({ placement, path, on, run }: Props) {
  return (
    <ol aria-label="Points">
      {path?.points.map(({ id, name, t, shape }, at) => (
        <li key={id}>
          <Do
            name="point.choose"
            given={{ point: id }}
            aria-pressed={on?.points.includes(id) ?? false}
            aria-label={`Choose point ${at + 1}`}
          >
            {at + 1}
          </Do>
          <Fields
            labels={[`Point ${at + 1}`]}
            values={[name ?? ""]}
            does="motion.setPointName"
            enter={([name = ""]) =>
              run({ name: "motion.setPointName", args: { placement, point: id, name } })
            }
          />
          {t === null ? "bends only" : `${(t / FLICKS_PER_SECOND).toFixed(2)} s`}
          {on?.points[0] === id && (
            <div>
              {on.one && (
                <Choice
                  label="Shape"
                  does="motion.setPointShape"
                  value={SHAPES.some(([one]) => one === shape) ? shape : "auto"}
                  options={SHAPES}
                  choose={(to) => {
                    const shape = to as (typeof SHAPES)[number][0];
                    run({ name: "motion.setPointShape", args: { placement, point: id, shape } });
                  }}
                />
              )}{" "}
              <Do name="motion.deletePoints" given={{ placement, points: on.points }}>
                {on.points.length > 1 ? `Delete ${on.points.length} points` : "Delete point"}
              </Do>
            </div>
          )}
        </li>
      ))}
    </ol>
  );
}
