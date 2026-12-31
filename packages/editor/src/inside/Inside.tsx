import { useTyped } from "@kopfkino/ui";
import { type ReactNode, useState } from "react";
import type { Engine } from "../bridge/engine.ts";
import type { Answers, Command, Outline } from "../bridge/messages.ts";
import { Do } from "../Do.tsx";
import { byId, placementName } from "../names.ts";
import { nameOf } from "../scene/History.tsx";
import { useWatch, useWatchEach } from "../use.ts";
import { Calc } from "./Calc.tsx";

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
      <Films {...props} />
      <Entities {...props} />
      <Sleeping {...props} />
      <Language engine={props.engine} />
      <Fold label="Ways of calculating">
        <Calc engine={props.engine} outline={props.outline} />
      </Fold>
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

function Entities({ outline, scene: _, ...rows }: Props) {
  return (
    <Fold label="Entities">
      <ul aria-label="Entities inside">
        {outline.entities.map(({ id, name }) => (
          <Row key={id} {...rows} of={id} path={[]} label={name}>
            <Fold label={`Inside ${name}`}>
              <Entity {...rows} of={id} />
            </Fold>
          </Row>
        ))}
      </ul>
    </Fold>
  );
}

type One = Partial<Record<"id" | "name" | "slot" | "op" | "note" | "kind", string>> & {
  number?: number;
  layers?: One[];
};

/** The lists of an entity, where each stands, and what to call one of it. */
const LISTS: [label: string, field: string, call: (one: One, key: string) => string][] = [
  ["Parts", "parts", ({ name }, key) => name || key],
  ["Edits", "edits", ({ slot, op = "", name }) => name || `${slot} ${op}`],
  ["Releases", "releases", ({ number, note = "" }) => `${number} ${note}`],
  ["Materials", "materials", (_, key) => key],
  ["Code", "code", ({ id = "", name }) => name || id],
];

/** What an entity says besides its shape. A list with nothing in it is not there. */
function Entity({ of, ...rows }: Rows & { of: string }) {
  const fields = useFields(rows.engine, { of, path: [] });
  return LISTS.map(([label, field, call]) => {
    const is = fields.find(({ name }) => name === field)?.is ?? [];
    const all: [string, One][] = Object.entries(is);
    if (all.length === 0) return null;
    return (
      <Fold key={field} label={`${label} (${all.length})`}>
        <ul aria-label={label}>
          {all.slice(0, MOST).map(([key, one]) => {
            const path = [field, Array.isArray(is) ? Number(key) : key];
            return (
              <Row key={key} {...rows} of={of} path={path} label={call(one, key)}>
                <ul>
                  {one.layers?.map(({ id, name, kind }, at) => {
                    const layer = [...path, "layers", at];
                    const label = `Layer ${name || kind || at + 1}`;
                    return <Row key={id} {...rows} of={of} path={layer} label={label} />;
                  })}
                  {field === "code" && <Row {...rows} of={one.id ?? ""} path={[]} label="Text" />}
                </ul>
              </Row>
            );
          })}
        </ul>
        {all.length > MOST && <p>and {all.length - MOST} more</p>}
      </Fold>
    );
  });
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
      <Do name="view.choose" aria-pressed={is} onClick={() => look(is ? undefined : { of, path })}>
        {label}
      </Do>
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

type Sleeper = Answers["project.sleeping"]["all"][number];
type Entry = Within & { label: string };

/** All records of a kind, of one film or of the project. */
const records = (all: Sleeper[], kind: string, film: string | null = null): Entry[] =>
  all
    .filter((one) => one.path.length === 0 && one.name === kind && one.film === film)
    .map(({ of }) => ({ of, path: [], label: of }));

/** The entries of a list: what each is called, or its number. */
const entries = (list: unknown, of: string, path: (string | number)[]): Entry[] =>
  ((list ?? []) as { name?: string }[]).map(({ name }, at) => ({
    of,
    path: [...path, at],
    label: name || `${at + 1}`,
  }));

/** Nothing at all when there are none. */
function Group({ label, all, ...rows }: Rows & { label: string; all: Entry[] }) {
  if (all.length === 0) return null;
  return (
    <Fold label={label}>
      <ul aria-label={label}>
        {all.slice(0, MOST).map((one) => (
          <Row key={one.of + one.path} {...rows} {...one} />
        ))}
      </ul>
      {all.length > MOST && <p>and {all.length - MOST} more</p>}
    </Fold>
  );
}

const OF_PROJECT = {
  Lines: "line",
  Scores: "score",
  Editions: "edition",
  Approvals: "approval",
  Tasks: "task",
};

/** Every film with its shots and what else is in it, and what belongs to the whole project. */
function Films({ outline, scene: _, ...rows }: Props) {
  const all = useWatch(rows.engine, "project.sleeping")?.all ?? [];
  return (
    <>
      <ul aria-label="Films">
        {outline.films.map(({ id, name }) => (
          <Row key={id} {...rows} of={id} path={[]} label={`Film ${name}`}>
            <Fold label="In the film">
              <InFilm {...rows} outline={outline} film={id} all={all} />
            </Fold>
          </Row>
        ))}
      </ul>
      {Object.entries(OF_PROJECT).map(([label, kind]) => (
        <Group key={kind} {...rows} label={label} all={records(all, kind)} />
      ))}
    </>
  );
}

type FilmProps = Rows & { outline: Outline; film: string; all: Sleeper[] };

function InFilm({ outline, film, all, ...rows }: FilmProps) {
  const fields = useFields(rows.engine, { of: film, path: [] });
  const is = (name: string) => fields.find((one) => one.name === name)?.is;
  const list = (name: string) => entries(is(name), film, [name]);
  const audio = is("audio") as { buses?: unknown; tracks?: unknown } | null | undefined;
  const sound = [
    ...entries(audio?.buses, film, ["audio", "buses"]),
    ...entries(audio?.tracks, film, ["audio", "tracks"]),
    ...records(all, "sound", film),
  ];
  const shots = outline.shots.filter((shot) => shot.film === film);
  const notes = all.filter(({ name, path }) => name === "note" && path.length === 0);
  return (
    <>
      <ul aria-label="Shots of the film">
        {shots.slice(0, MOST).map(({ id, number, name }) => (
          <Row key={id} {...rows} of={id} path={[]} label={`Shot ${number} ${name}`.trim()}>
            <Fold label="In the shot">
              <InShot {...rows} shot={id} notes={notes.map(({ of }) => of)} />
            </Fold>
          </Row>
        ))}
      </ul>
      {shots.length > MOST && <p>and {shots.length - MOST} more</p>}
      <Group {...rows} label="Sections" all={list("sections")} />
      <Group
        {...rows}
        label="Lines on top"
        all={[...list("layers"), ...records(all, "clip", film)]}
      />
      <Group {...rows} label="Transitions" all={records(all, "transition", film)} />
      <Group {...rows} label="Markers" all={records(all, "marker", film)} />
      <Group {...rows} label="Sound" all={sound} />
    </>
  );
}

function InShot({ shot, notes, ...rows }: Rows & { shot: string; notes: string[] }) {
  const fields = useFields(rows.engine, { of: shot, path: [] });
  const each = notes.map((of) => ({ of, path: [] }));
  const said = useWatchEach(rows.engine, "value.fields", each);
  const written = said.flatMap((one, at): Entry[] => {
    const is = (name: string) =>
      one && "fields" in one ? one.fields.find((field) => field.name === name)?.is : undefined;
    const [of = "", text] = [notes[at], is("text")];
    if ((is("anchor") as { of?: string } | undefined)?.of !== shot) return [];
    return [{ of, path: [], label: typeof text === "string" ? text : of }];
  });
  const list = (name: string) => entries(fields.find((one) => one.name === name)?.is, shot, [name]);
  return (
    <>
      <Group {...rows} label="Layers" all={list("layers")} />
      <Group {...rows} label="Notes" all={written} />
      <Group {...rows} label="Alternates" all={list("alternates")} />
      <Group {...rows} label="Sources" all={list("sources")} />
    </>
  );
}

/** Counts the texts that are not there in a language, when somebody wants to know. */
function Language({ engine }: { engine: Engine | undefined }) {
  const [language, setLanguage] = useState("en");
  const [said, setSaid] = useState("");
  const count = async () => {
    const is = await engine?.ask("words.missing", { language });
    if (!is) return;
    if ("refused" in is) return setSaid(is.refused.say);
    const counted = `${is.missing} of ${is.all} missing, ${is.single} in one language only`;
    // Then it was perhaps written in another way than there.
    const hasNone = is.missing > 0 && is.missing === is.all - is.single;
    setSaid(hasNone ? `${counted}: no text is in "${language.trim()}"` : counted);
  };
  return (
    <p>
      <label>
        Language{" "}
        <input
          size={6}
          value={language}
          data-do="words.missing"
          onChange={({ target }) => setLanguage(target.value)}
        />
      </label>{" "}
      <Do name="words.missing" onClick={count}>
        Count missing words
      </Do>{" "}
      <output>{said}</output>
    </p>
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
  outline: Outline | undefined;
  within: Within;
  run: (command: Command) => Promise<boolean>;
};

/** Every field of what was chosen, each as it stands in the file. */
export function AllFields({ engine, outline, within, run }: FieldsProps) {
  const called = outline && nameOf(outline, within.of.split("/")[0]);
  const fields = useFields(engine, within);
  return (
    <fieldset>
      <legend>All fields{called && ` of ${called}`}</legend>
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

/** What was typed stays there as long as it is no value or is refused. */
function OneField({ name, is, usual, set }: Field & { set: Set }) {
  /** What is no value, and why. */
  const [wrong, setWrong] = useState({ text: "", why: "" });
  const send = async (text: string) => {
    let to: unknown;
    try {
      to = text.trim() ? JSON.parse(text) : undefined;
    } catch (error) {
      setWrong({ text, why: (error as Error).message });
      return false;
    }
    return set(to);
  };
  const typed = useTyped(usual ? "" : JSON.stringify(is), send, true);
  return (
    <label>
      {name} <input aria-label={name} data-do="value.set" {...typed} />{" "}
      {typed.value === wrong.text && wrong.why}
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
