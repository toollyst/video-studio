import type { Command, Path } from "../bridge/messages.ts";
import { FLICKS_PER_SECOND } from "../bridge/time.ts";
import { Fields } from "./Fields.tsx";

type Props = {
  placement: string;
  /** Nothing until it is asked for. */
  path: Path | undefined;
  run: (command: Command) => Promise<boolean>;
};

/** Where something has to be and when, with a name for each. */
export function Points({ placement, path, run }: Props) {
  return (
    <ol aria-label="Points">
      {path?.points.map(({ id, name, t }, at) => (
        <li key={id}>
          <Fields
            labels={[`Point ${at + 1}`]}
            values={[name ?? ""]}
            does="motion.setPointName"
            enter={([name = ""]) =>
              run({ name: "motion.setPointName", args: { placement, point: id, name } })
            }
          />
          {t === null ? "no time" : `${(t / FLICKS_PER_SECOND).toFixed(2)} s`}
        </li>
      ))}
    </ol>
  );
}
