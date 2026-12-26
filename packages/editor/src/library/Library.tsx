import { useSame } from "@kopfkino/ui";
import { memo } from "react";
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

type Row = Pick<Outline["entities"][number], "id" | "name" | "category">;
type RowsProps = Pick<Props, "chosen" | "disabled"> & { rows: Row[] };

/** There can be hundreds, so only those are drawn again about which something is new. */
const Rows = memo(function Rows({ rows, chosen, disabled }: RowsProps) {
  return (
    <ul aria-label="Entities">
      {rows.map((row) => (
        <Line key={row.id} row={row} isChosen={row.id === chosen} disabled={disabled} />
      ))}
    </ul>
  );
});

type LineProps = { row: Row; isChosen: boolean; disabled: boolean };

const Line = memo(function Line({ row: { id, name, category }, isChosen, disabled }: LineProps) {
  return (
    <li>
      <Do name="view.choose" given={{ id }} aria-pressed={isChosen}>
        {name} ({category})
      </Do>
      <Do name="placement.drop" given={{ entity: id }} disabled={disabled}>
        Put in the scene
      </Do>
    </li>
  );
});

/** Everything there is to put into scenes. */
export function Library({ engine, outline, quiet, chosen, disabled }: Props) {
  const { entity } = chosenIn(outline, chosen);
  const shown = outline.entities.filter(({ id }) => id !== quiet);
  const rows = useSame(shown.map(({ id, name, category }) => ({ id, name, category })));
  return (
    <Panel is="library" label="Library">
      <Make outline={outline} />
      <h2>Entities</h2>
      <Rows rows={rows} chosen={chosen} disabled={disabled} />
      {entity && <Mesh engine={engine} entity={entity.id} />}
    </Panel>
  );
}
