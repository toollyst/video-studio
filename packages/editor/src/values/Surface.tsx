import { useState } from "react";
import type { Engine } from "../bridge/engine.ts";
import type { Args, Color, Command, SurfaceValue } from "../bridge/messages.ts";
import { ColorField } from "../ColorField.tsx";
import { Do } from "../Do.tsx";
import { useStillWhy, useWatch } from "../use.ts";
import { Numbers } from "./Numbers.tsx";
import { AddPicture, PictureOf } from "./Picture.tsx";
import { MAIN } from "./table.ts";
import { BELOW } from "./value.ts";

type Props = {
  engine: Engine | undefined;
  entity: string;
  /** Which of its materials. */
  slot: string;
  run: (command: Command) => Promise<boolean>;
  /** What changes with time wherever it stands. */
  changes: Set<string>;
};

/** Those that are always there. The others are behind them. */
const FIRST = {
  base_color: "color",
  specular_roughness: "Roughness",
  base_metalness: "Metal",
  coat_weight: "Coat",
  emission_luminance: "Glow",
  geometry_opacity: "Opacity",
};
const DOES = "entity.setMaterial";

/** Some values are only seen when a picture says them. */
const isDrawn = ({ drawn, picture, map }: SurfaceValue) => drawn || (picture && map !== undefined);

/** What the surface of a shape is like. All names and how far they go come from the engine. */
export function Surface({ engine, entity, slot, run, changes }: Props) {
  const own = { entity, ...(slot !== MAIN && { slot }) };
  const said = useWatch(engine, "material.values", own);
  const [open, setOpen] = useState(false);
  /** Why the picture that was chosen last could not be used. */
  const [bad, setBad] = useState("");
  const why = useStillWhy(engine, bad);
  if (!said || !("all" in said)) return null;
  const { all } = said;
  const as = (name: string, value: unknown) => ({ ...own, values: { [name]: value } });
  /** It is over when the values above are the new ones. The engine answers in order. */
  const after = async () => engine?.ask("material.values", own).catch(() => {});
  const change = async (args: Args[typeof DOES]) => {
    const done = await run({ name: DOES, args });
    if (done) await after();
    return done;
  };
  const picture = (one: SurfaceValue) => {
    const as = (map: object | null) => ({ ...own, maps: { [one.name]: map } });
    return { as, after, set: (map: object | null) => change(as(map)) };
  };
  const value = (one: SurfaceValue, label: string) =>
    // It is seen instead of all that changes.
    one.map ? (
      <PictureOf is={one} label={label} {...picture(one)} />
    ) : changes.has(`materials.${slot}.base.${one.name}`) ? (
      `${label}: ${BELOW}`
    ) : (
      written(one, label)
    );
  const written = (one: SurfaceValue, label: string) => (
    <>
      <Value
        engine={engine}
        is={one}
        label={label}
        set={(value) => change(as(one.name, value))}
        as={(value) => as(one.name, value)}
        after={after}
      />
      {one.why === "badValue" && " what is written cannot be read"}
      {one.picture && <AddPicture engine={engine} is={one} set={picture(one).set} fail={setBad} />}
    </>
  );
  return (
    <fieldset>
      <legend>{slot === MAIN ? "Surface" : `Surface ${slot}`}</legend>
      {why && <p role="alert">{why}</p>}
      {Object.entries(FIRST).map(([name, label]) => {
        const one = all.find((one) => one.name === name);
        return one && <div key={name}>{value(one, label)}</div>;
      })}
      <Do
        name="entity.resetMaterial"
        given={own}
        off={all.some(({ set }) => set) ? undefined : "Nothing is written about it"}
      >
        Reset
      </Do>
      <details onToggle={({ currentTarget }) => setOpen(currentTarget.open)}>
        <summary data-do="material.values">All values</summary>
        {open &&
          all.map((one) => (
            <div key={one.name}>
              {value(one, one.name)} {one.unit} {!isDrawn(one) && "kept, not drawn yet"}
            </div>
          ))}
      </details>
    </fieldset>
  );
}

type ValueProps = {
  engine: Engine | undefined;
  is: SurfaceValue;
  label: string;
  set: (value: unknown) => Promise<boolean>;
  /** The arguments that say so. */
  as: (value: unknown) => object;
  after: () => Promise<unknown>;
};

function Value({ engine, is, label, set, as, after }: ValueProps) {
  const { kind, why, min, max } = is;
  // The usual one is drawn when nobody can read what is written. That is where a hand begins.
  const value = why === "badValue" ? is.default : is.value;
  if (kind === "direction") return `${label}: from the shape`;
  if (why === "changes") return `${label}: not a fixed value`;
  if (kind === "color") {
    const color = value as Color;
    const its = { engine, label, color, args: as, after };
    return <ColorField {...its} surface={max === 1} does={DOES} />;
  }
  if (kind === "factor" && Array.isArray(value)) {
    return (
      <Numbers
        as="number"
        labels={["red", "green", "blue"].map((part) => `${label} ${part}`)}
        values={value}
        does={DOES}
        args={(all) => as(all)}
        min={min}
        max={max}
        after={after}
      />
    );
  }
  if (typeof value !== "number") return null;
  if (kind === "switch") {
    return (
      <label>
        <input
          type="checkbox"
          data-do="entity.setMaterial"
          checked={value === 1}
          onChange={({ target }) => set(target.checked ? 1 : 0)}
        />
        {label}
      </label>
    );
  }
  return (
    <Numbers
      as={is.unit === "°" ? "angle" : "number"}
      labels={[label]}
      values={[value]}
      show={String}
      unit=""
      min={min}
      max={max}
      // Light is counted in thousands.
      step={is.name === "emission_luminance" ? 10 : 0.01}
      does={DOES}
      args={([x = 0]) => as(x)}
      after={after}
    />
  );
}
