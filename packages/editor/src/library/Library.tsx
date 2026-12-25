import type { Engine } from "../bridge/engine.ts";
import type { Outline } from "../bridge/messages.ts";
import { Do } from "../Do.tsx";
import { chosenIn } from "../names.ts";
import { Panel } from "../Panel.tsx";
import { Make } from "./Make.tsx";
import { Mesh } from "./Mesh.tsx";

type Props = {
  engine: Engine | undefined;
  outline: Outline;
  /** An entity that is not spoken of. */
  quiet: string | undefined;
  chosen: string;
  /** Something is on its way into the scene already. */
  disabled: boolean;
};

/** Everything there is to put into scenes. */
export function Library({ engine, outline, quiet, chosen, disabled }: Props) {
  const { entity } = chosenIn(outline, chosen);
  return (
    <Panel is="library" label="Library">
      <Make outline={outline} />
      <h2>Entities</h2>
      <ul aria-label="Entities">
        {outline.entities
          .filter(({ id }) => id !== quiet)
          .map(({ id, name, category }) => (
            <li key={id}>
              <Do name="view.choose" given={{ id }} aria-pressed={id === chosen}>
                {name} ({category})
              </Do>
              <Do name="placement.drop" given={{ entity: id }} disabled={disabled}>
                Put in the scene
              </Do>
            </li>
          ))}
      </ul>
      {entity && <Mesh engine={engine} entity={entity.id} />}
    </Panel>
  );
}
