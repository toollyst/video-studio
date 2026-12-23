import type { Command, Outline } from "../bridge/messages.ts";
import { Panel } from "../Panel.tsx";
import { Make } from "./Make.tsx";

type Props = {
  outline: Outline;
  /** An entity that is not spoken of. */
  quiet: string | undefined;
  chosen: string;
  choose: (id: string) => void;
  run: (command: Command) => Promise<boolean>;
  /** Puts an entity into the scene that is on screen. */
  drop: (entity: Outline["entities"][number]) => void;
  /** Nothing can be put there now. */
  disabled: boolean;
};

/** Everything there is to put into scenes. */
export function Library({ outline, quiet, chosen, choose, run, drop, disabled }: Props) {
  return (
    <Panel is="library" label="Library">
      <Make outline={outline} run={run} choose={choose} />
      <h2>Entities</h2>
      <ul aria-label="Entities">
        {outline.entities
          .filter(({ id }) => id !== quiet)
          .map((entity) => (
            <li key={entity.id}>
              <button
                type="button"
                data-do="view.choose"
                aria-pressed={entity.id === chosen}
                onClick={() => choose(entity.id)}
              >
                {entity.name} ({entity.category})
              </button>
              <button
                type="button"
                data-do="placement.drop"
                disabled={disabled}
                onClick={() => drop(entity)}
              >
                Put in the scene
              </button>
            </li>
          ))}
      </ul>
    </Panel>
  );
}
