import { useState } from "react";
import type { Engine } from "../bridge/engine.ts";
import type { Args, Color, Command, SurfaceValue } from "../bridge/messages.ts";
import { ColorField } from "../ColorField.tsx";
import { Do } from "../Do.tsx";
import { useStillWhy, useWatch } from "../use.ts";
import { Fields, numberIn } from "./Fields.tsx";
import { BELOW } from "./OverTime.tsx";
import { AddPicture, PictureOf } from "./Picture.tsx";
import type { Does } from "./Values.tsx";

type Props = Pick<Does, "drag"> & {
  engine: Engine | undefined;
  entity: string;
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
};
const DOES = "entity.setMaterial";

/** Some values are only seen when a picture says them. */
const isDrawn = ({ drawn, picture, map }: SurfaceValue) => drawn || (picture && map !== undefined);

/** What the surface of a shape is like. All names and how far they go come from the engine. */
export function Surface({ engine, entity, run, drag, changes }: Props) {
  const said = useWatch(engine, "material.values", { entity });
  const [open, setOpen] = useState(false);
  /** Why the picture that was chosen last could not be used. */
  const [bad, setBad] = useState("");
  const why = useStillWhy(engine, bad);
  if (!said || !("all" in said)) return null;
  const { all } = said;
  const as = (name: string, value: unknown) => ({ entity, values: { [name]: value } });
  const change = async (args: Args[typeof DOES]) => {
    const done = await run({ name: DOES, args });
    // It is over when the values above are the new ones. The engine answers in order.
    if (done) await engine?.ask("material.values", { entity }).catch(() => {});
    return done;
  };
  const set = (name: string, value: unknown) => change(as(name, value));
  const picture = (one: SurfaceValue) => (map: object | null) =>
    change({ entity, maps: { [one.name]: map } });
  const value = (one: SurfaceValue, label: string) =>
    changes.has(`materials.main.base.${one.name}`) ? (
      `${label}: ${BELOW}`
    ) : one.map ? (
      <PictureOf is={one} label={label} set={picture(one)} />
    ) : (
      written(one, label)
    );
  const written = (one: SurfaceValue, label: string) => (
    <>
      <Value
        engine={engine}
        is={one}
        label={label}
        set={(value) => set(one.name, value)}
        drag={() => {
          const held = drag(DOES);
          return { ...held, update: (x: number) => held.update(as(one.name, x)) };
        }}
      />
      {one.why === "badValue" && " what is written cannot be read"}
      {one.picture && <AddPicture engine={engine} is={one} set={picture(one)} fail={setBad} />}
    </>
  );
  return (
    <fieldset>
      <legend>Surface</legend>
      {why && <p role="alert">{why}</p>}
      {Object.entries(FIRST).map(([name, label]) => {
        const one = all.find((one) => one.name === name);
        return one && <div key={name}>{value(one, label)}</div>;
      })}
      <Do
        name="entity.resetMaterial"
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
  drag: () => { update: (x: number) => void } & Pick<ReturnType<Does["drag"]>, "commit" | "cancel">;
};

function Value({ engine, is, label, set, drag }: ValueProps) {
  const { kind, why, min = Number.NEGATIVE_INFINITY, max = Number.POSITIVE_INFINITY } = is;
  // The usual one is drawn when nobody can read what is written. That is where a hand begins.
  const value = why === "badValue" ? is.default : is.value;
  // Nobody asks again while a hand drags, so the number of the hand is kept here.
  const [held, setHeld] = useState<number>();
  const within = (x: number) => Math.min(max, Math.max(min, x));
  if (kind === "direction") return `${label}: from the shape`;
  if (why === "changes") return `${label}: not a fixed value`;
  if (kind === "color") {
    const color = value as Color;
    return <ColorField {...{ engine, label, color }} surface={max === 1} does={DOES} enter={set} />;
  }
  if (kind === "factor" && Array.isArray(value)) {
    const enter = (texts: string[]) => set(texts.map((text) => within(numberIn(text))));
    const labels = ["red", "green", "blue"].map((part) => `${label} ${part}`);
    return <Fields labels={labels} values={value.map(String)} does={DOES} enter={enter} />;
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
  const slide = () => {
    const { update, commit, cancel } = drag();
    // Light is counted in thousands.
    const step = is.name === "emission_luminance" ? 1000 : 1;
    const over = () => setHeld(undefined);
    return {
      update: (by: number) => {
        const x = within(Number((value + by * step).toFixed(4)));
        setHeld(x);
        update(x);
      },
      commit: () => commit().finally(over),
      cancel: () => cancel().finally(over),
    };
  };
  return (
    <Fields
      labels={[label]}
      values={[String(held ?? value)]}
      does={DOES}
      enter={([text = ""]) => set(within(numberIn(text)))}
      slide={slide}
    />
  );
}
