import { type KeyboardEvent, type ReactNode, useState } from "react";
import type { Engine } from "../bridge/engine.ts";
import type { Answers, Command, Outline } from "../bridge/messages.ts";
import { entered } from "../keys.ts";
import { byId, placementName } from "../names.ts";
import { nameOf } from "../scene/History.tsx";
import { useWatch } from "../use.ts";

/** A record, and the way to a group inside it. */
export type Within = { of: string; path: (string | number)[] };

type Props = {
  engine: Engine | undefined;
  outline: Outline;
  scene: string | undefined;
  within: Within | undefined;
  /** Choosing the same again shows nothing. */
  look: (within: Within | undefined) => void;
};
type Rows = Omit<Props, "outline" | "scene">;
type Field = Extract<Answers["value.fields"], { fields: unknown }>["fields"][number];

/** More would take long to show, and nobody reads them. */
const MOST = 200;

const ASLEEP = "written, does nothing yet";

/** Everything that is written about the scene, and what does nothing yet. */
export function Inside(props: Props) {
  return (
    <Fold label="Inside the project">
      <Here {...props} />
      <Sleeping {...props} />
    </Fold>
  );
}

function Here({ outline, scene = "", ...rows }: Props) {
  const now = byId(outline.scenes, scene);
  const fields = useFields(rows.engine, { of: scene, path: [] });
  const location = fields.find(({ name }) => name === "location")?.is as string | undefined;
  const at = byId(outline.locations, location);
  const here = outline.placements.filter((one) => one.scene === scene);
  return (
    <ul aria-label="Inside the project">
      {now && <Row {...rows} of={now.id} path={[]} label={`Scene ${now.number} ${now.name}`} />}
      {at && <Row {...rows} of={at.id} path={[]} label={`Location ${at.name}`} />}
      {here.map(({ id, moves }) => (
        <Row key={id} {...rows} of={id} path={[]} label={placementName(outline, id)}>
          <Fold label="Motion" begins={moves}>
            <Takes {...rows} of={`${id}/motion`} />
          </Fold>
        </Row>
      ))}
    </ul>
  );
}

/** What is in it is only asked for while it is open. */
function Fold(props: { label: string; begins?: boolean; children: ReactNode }) {
  const [open, setOpen] = useState(props.begins ?? false);
  return (
    <details open={open} onToggle={({ currentTarget }) => setOpen(currentTarget.open)}>
      <summary data-do="view.hide">{props.label}</summary>
      {open && props.children}
    </details>
  );
}

type RowProps = Rows & Within & { label: string; children?: ReactNode };

function Row({ of, path, label, within, look, children }: RowProps) {
  const is = within?.of === of && within.path.join() === path.join();
  return (
    <li>
      <button
        type="button"
        data-do="view.choose"
        aria-pressed={is}
        onClick={() => look(is ? undefined : { of, path })}
      >
        {label}
      </button>
      {children}
    </li>
  );
}

function useFields(engine: Engine | undefined, within: Within): Field[] {
  const said = useWatch(engine, "value.fields", within);
  return said && "fields" in said ? said.fields : [];
}

type Take = { id: string; name?: string; layers?: Take[] };

function Takes({ of, ...rows }: Rows & { of: string }) {
  const takes = useFields(rows.engine, { of, path: ["takes"] }).map(({ is }) => is as Take);
  if (takes.length === 0) return <p>No motion</p>;
  return (
    <ul>
      {takes.map(({ id, name, layers = [] }, take) => {
        const path = ["takes", take];
        return (
          <Row key={id} {...rows} of={of} path={path} label={`Take ${name || take + 1}`}>
            <ul>
              {layers.map(({ id, name }, layer) => {
                const label = `Layer ${name || layer + 1}`;
                const inside = [...path, "layers", layer];
                return <Row key={id} {...rows} of={of} path={inside} label={label} />;
              })}
            </ul>
          </Row>
        );
      })}
    </ul>
  );
}

/** What is written in the whole project and does nothing yet. */
function Sleeping({ outline, ...rows }: Props) {
  const all = useWatch(rows.engine, "project.sleeping")?.all ?? [];
  return (
    <>
      <h3>Written, does nothing yet</h3>
      <ul aria-label="Written, does nothing yet">
        {all.slice(0, MOST).map(({ of, path, name }) => {
          const who = nameOf(outline, of.split("/")[0]) ?? of;
          const label = `${who} · ${path.join(" ") || name}`;
          return <Row key={label + of} {...rows} of={of} path={path.slice(0, -1)} label={label} />;
        })}
      </ul>
      {all.length > MOST && <p>and {all.length - MOST} more</p>}
    </>
  );
}

type FieldsProps = {
  engine: Engine | undefined;
  within: Within;
  run: (command: Command) => Promise<boolean>;
};

/** Every field of what was chosen, each as it stands in the file. */
export function AllFields({ engine, within, run }: FieldsProps) {
  const fields = useFields(engine, within);
  return (
    <fieldset>
      <legend>All fields</legend>
      {fields.map((field) => {
        const path = [...within.path, /^\d+$/.test(field.name) ? Number(field.name) : field.name];
        // Without a value it is the usual one again.
        const set = (to?: unknown) => run({ name: "value.set", args: { of: within.of, path, to } });
        return (
          <div key={field.name}>
            <OneField {...field} set={set} />
            {field.name === "show" && <Shown is={field.is} set={set} />}
            {field.asleep && !field.usual && <small>{ASLEEP}</small>}
          </div>
        );
      })}
    </fieldset>
  );
}

type Set = (to?: unknown) => Promise<boolean>;

/** Enter sends what was typed. It stays there as long as it is no value or is refused. */
function OneField({ name, is, usual, set }: Field & { set: Set }) {
  const text = usual ? "" : JSON.stringify(is);
  const [typed, setTyped] = useState<string>();
  const [why, setWhy] = useState("");
  const press = async ({ nativeEvent }: KeyboardEvent) => {
    if (!entered(nativeEvent) || typed === undefined || typed === text) return;
    let to: unknown;
    try {
      to = typed.trim() ? JSON.parse(typed) : undefined;
    } catch (error) {
      return setWhy((error as Error).message);
    }
    if (await set(to)) setTyped(undefined);
  };
  return (
    <label>
      {name}{" "}
      <input
        aria-label={name}
        value={typed ?? text}
        data-do="value.set"
        data-unsent={(typed !== undefined && typed !== text) || undefined}
        onChange={({ target }) => {
          setTyped(target.value);
          setWhy("");
        }}
        onKeyDown={press}
      />{" "}
      {why}
    </label>
  );
}

const HIDDEN = { picture: false, shadow: false, mirror: false };

/** In the picture, in the shadows and in what mirrors, or in none of them. */
function Shown({ is, set }: { is: unknown; set: Set }) {
  return (
    <label>
      <input
        type="checkbox"
        data-do="value.set"
        checked={(is as { picture?: boolean } | null)?.picture !== false}
        onChange={({ target }) => set(target.checked ? undefined : HIDDEN)}
      />{" "}
      Shown{" "}
    </label>
  );
}
