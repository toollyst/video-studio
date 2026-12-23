import { type KeyboardEvent, useState } from "react";
import type { Command, Look, Outline } from "./bridge/messages.ts";
import { FLICKS_PER_SECOND } from "./bridge/time.ts";

type Run = (command: Command) => Promise<boolean>;

type ListsProps = {
  outline: Outline;
  run: Run;
  chosen: string;
  choose: (entity: string) => void;
  /** Where things are at the time that is on screen. */
  where: Look["where"];
};

/** What is in the project. An entity that is chosen can be changed. */
export function Lists({ outline, run, chosen, choose, where }: ListsProps) {
  const entity = outline.entities.find(({ id }) => id === chosen);
  return (
    <>
      <h2>Entities</h2>
      <ul aria-label="Entities">
        {outline.entities.map(({ id, name, category }) => (
          <li key={id}>
            <button type="button" aria-pressed={id === chosen} onClick={() => choose(id)}>
              {name} ({category})
            </button>
          </li>
        ))}
      </ul>
      {entity && (
        <fieldset>
          <legend>Chosen</legend>
          <p>
            <Fields
              key={entity.id}
              labels={["Name"]}
              values={[entity.name]}
              does="entity.rename"
              enter={([name]) => run({ name: "entity.rename", args: { entity: entity.id, name } })}
            />
          </p>
          {outline.placements
            .filter((placement) => placement.entity === entity.id)
            .map((placement) => (
              <div key={placement.id}>
                <Position {...placement} outline={outline} run={run} />
                <Now id={placement.id} is={where[placement.id]} />
              </div>
            ))}
        </fieldset>
      )}
      <h2>Scenes</h2>
      <ul aria-label="Scenes">
        {outline.scenes.map(({ id, number, name }) => (
          <li key={id}>
            {number} {name}
          </li>
        ))}
      </ul>
      <h2>Shots</h2>
      <ul aria-label="Shots">
        {outline.films
          .flatMap((film) => outline.shots.filter((shot) => shot.film === film.id))
          .map(({ id, number, length }) => (
            <li key={id}>
              {number} · {(length / FLICKS_PER_SECOND).toFixed(2)} s
            </li>
          ))}
      </ul>
      {outline.notices.map(({ file, line, say }) => (
        <p key={`${file} ${line} ${say}`}>
          {file}, line {line}: {say}
        </p>
      ))}
    </>
  );
}

type PositionProps = Outline["placements"][number] & { outline: Outline; run: Run };

/** Where an entity stands in one scene. */
function Position({ id, scene, p, moves, outline, run }: PositionProps) {
  const sceneNumber = outline.scenes.find((one) => one.id === scene)?.number;
  if (!p) return <p>In {sceneNumber}: not a fixed value</p>;
  // What is not a number becomes nothing, and never 0. The engine says what is wrong with it.
  const number = (text: string) => (text.trim() === "" ? null : Number(text));
  return (
    <p>
      In {sceneNumber}:{" "}
      <Fields
        labels={["x", "y", "z"]}
        values={p.map(String)}
        does="placement.move"
        enter={(texts) =>
          run({ name: "placement.move", args: { placement: id, p: texts.map(number) } })
        }
      />
      {moves && "moves the whole path"}
    </p>
  );
}

/** Where it is at the time that is on screen. */
function Now({ id, is }: { id: string; is: Look["where"][string] | undefined }) {
  if (!is) return null;
  // Rounded first, so that nothing is ever shown as -0.00.
  const short = (x: number) => (Math.round(x * 100) / 100 + 0).toFixed(2);
  const all = (numbers: number[]) => numbers.map(short).join(", ");
  const text =
    "refused" in is
      ? is.refused.say
      : `${all(is.p)} m · facing ${all(is.facing)} · ${short(is.speed)} m/s`;
  return <p data-now={id}>now: {text}</p>;
}

type FieldsProps = {
  labels: string[];
  values: string[];
  does: string;
  enter: (texts: string[]) => Promise<boolean>;
};

/**
 * Texts that belong together. Enter in any of them sends them all. After that, and when the
 * values change in another way, the fields show what is there.
 */
function Fields({ labels, values, does, enter }: FieldsProps) {
  const [typed, setTyped] = useState<{ over: string; texts: string[] }>();
  const over = values.join();
  const texts = typed?.over === over ? typed.texts : values;
  const press = async (event: KeyboardEvent) => {
    // While a syllable or a sign is being put together, Enter belongs to the keyboard.
    if (event.key !== "Enter" || event.nativeEvent.isComposing || texts === values) return;
    await enter(texts);
    setTyped(undefined);
  };
  return labels.map((label, at) => (
    <span key={label}>
      {label}{" "}
      <input
        aria-label={label}
        value={texts[at]}
        data-do={does}
        onChange={({ target }) => setTyped({ over, texts: texts.with(at, target.value) })}
        onKeyDown={press}
      />{" "}
    </span>
  ));
}
