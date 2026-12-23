import type { Outline } from "../bridge/messages.ts";
import { Panel } from "../Panel.tsx";

type Props = {
  outline: Outline;
  /** An entity that is not spoken of. */
  quiet: string | undefined;
  chosen: string;
  choose: (id: string) => void;
};

/** Everything there is to put into scenes. */
export function Library({ outline, quiet, chosen, choose }: Props) {
  return (
    <Panel is="library" label="Library">
      <h2>Entities</h2>
      <ul aria-label="Entities">
        {outline.entities
          .filter(({ id }) => id !== quiet)
          .map(({ id, name, category }) => (
            <li key={id}>
              <button type="button" aria-pressed={id === chosen} onClick={() => choose(id)}>
                {name} ({category})
              </button>
            </li>
          ))}
      </ul>
    </Panel>
  );
}
