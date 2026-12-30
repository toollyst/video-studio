import { Choice } from "@kopfkino/ui";
import { use, useState } from "react";
import type { Engine } from "../bridge/engine.ts";
import type { Lists } from "../bridge/messages.ts";
import { Do, DoingContext } from "../Do.tsx";
import { kinds, madeOf } from "../library/kinds.ts";
import { useDefaults } from "../use.ts";
import { BodyOf } from "./BodyOf.tsx";
import type { Now } from "./OverTime.tsx";
import { type Of, type Part, shapeOf } from "./table.ts";
import { ValueRows } from "./ValueRows.tsx";
import type { Does } from "./Values.tsx";

type Props = {
  engine: Engine | undefined;
  entity: Lists["entities"][number];
  placement: Of["placement"];
  rows: NonNullable<Of["rows"]>;
  now: Now;
  run: Does["run"];
};

const calledIn = ({ name, part }: Part) => name || part;

/** All that an entity is made of, and what else there is to put into it. */
export function Parts({ entity, ...more }: Props) {
  const { parts } = entity;
  return (
    <>
      {parts.length === 0 && <p>It is empty. Attach what it is made of.</p>}
      {parts.map((part) =>
        // As long as there is only one thing, that is what it is.
        parts.length === 1 ? (
          <One key={part.part} {...{ entity, part }} {...more} />
        ) : (
          <fieldset key={part.part} data-part={part.part}>
            <legend>
              {calledIn(part)} · {part.kind}
              {!part.on && " · off"}
            </legend>
            <One {...{ entity, part }} {...more} />
          </fieldset>
        ),
      )}
      <Attach entity={entity.id} />
    </>
  );
}

/** One of them: what it is, and where it is in the entity. */
function One({ engine, entity, part, placement, rows, now, run }: Props & { part: Part }) {
  const of = { id: entity.id, entity, part, placement, rows };
  const set = (args: object) => {
    const all = { entity: entity.id, part: part.part, ...args };
    run({ name: "entity.setPart", args: all });
  };
  const others = entity.parts.filter((one) => one !== part);
  return (
    <>
      <BodyOf entity={entity.id} {...{ engine, part, run }} />
      <ValueRows kind={shapeOf(part)} {...{ engine, now, of }} />
      <details>
        <summary data-do="entity.setPart">Where it is in {entity.name}</summary>
        <p>
          <label>
            <input
              type="checkbox"
              data-do="entity.setPart"
              checked={part.on}
              onChange={({ target }) => set({ on: target.checked })}
            />{" "}
            Is there
          </label>{" "}
          {others.length > 0 && (
            <Choice
              label="Goes along with"
              does="entity.setPart"
              value={part.parent ?? ""}
              options={[
                ["", "the whole of it"],
                ...others.map((one): [string, string] => [one.part, calledIn(one)]),
              ]}
              choose={(parent) => set({ parent: parent || null })}
            />
          )}{" "}
          <Do name="entity.detach" given={{ entity: entity.id, part: part.part }}>
            Detach {calledIn(part)}
          </Do>
        </p>
        <ValueRows kind="part" {...{ engine, now, of }} />
      </details>
    </>
  );
}

/** What there is in the library, to put another one into it. */
function Attach({ entity }: { entity: string }) {
  const doing = use(DoingContext);
  const [open, setOpen] = useState(false);
  useDefaults();
  return (
    <div>
      <Do name="entity.attach" aria-expanded={open} onClick={() => setOpen(!open)}>
        + Attach
      </Do>{" "}
      {open &&
        Object.entries(kinds())
          .filter(([, { kind }]) => kind)
          .map(([name]) => (
            <Do
              key={name}
              name="entity.attach"
              onClick={() => {
                setOpen(false);
                doing?.act("entity.attach", { entity, ...madeOf(name) });
              }}
            >
              Attach {name.toLowerCase()}
            </Do>
          ))}
    </div>
  );
}
