import { Choice } from "@kopfkino/ui";
import type { Engine } from "../bridge/engine.ts";
import type { Color } from "../bridge/messages.ts";
import { ColorField } from "../ColorField.tsx";
import { defaults } from "../defaults/defaults.ts";
import { short } from "./Numbers.tsx";
import { its, type Part } from "./table.ts";
import type { Does } from "./Values.tsx";

const SHAPES: [id: string, name: string][] = [
  ["box", "Box"],
  ["ball", "Ball"],
  ["cylinder", "Cylinder"],
  ["cone", "Cone"],
  ["plane", "Plane"],
  ["capsule", "Capsule"],
  ["stairs", "Stairs"],
  ["ramp", "Ramp"],
];
const ORIGINS: [id: string, name: string][] = [
  ["floor", "its floor"],
  ["middle", "its middle"],
];
const FORMS: [id: string, name: string][] = [
  ["cross", "Cross"],
  ["ball", "Ball"],
  ["arrow", "Arrow"],
];
const LIGHTS: [id: string, name: string][] = [
  ["point", "Lamp"],
  ["spot", "Spotlight"],
  ["sun", "Sun"],
];
const UNITS: [id: string, name: string][] = [
  ["lumen", "lumens, all of its light"],
  ["candela", "candela, in its middle"],
];
const WHITE: Color = { space: "srgb", v: [1, 1, 1] };
const ORANGE: Color = { space: "srgb", v: [1, 0.6, 0] };
const DOES = "entity.setBody";

type Props = {
  engine: Engine | undefined;
  entity: string;
  part: Part;
  run: Does["run"];
};

/** Where a spotlight gets darker, and where it ends. */
export function sayCone(cone: number, soft: number): string {
  const inside = short(cone * (1 - soft), 1);
  return `Fully bright ${inside}° wide, and dark beyond ${short(cone, 1)}°.`;
}

/** What it is made of, beside its measures: which shape, or how a point is shown. */
export function BodyOf({ engine, entity, part: { part, body }, run }: Props) {
  const as = (body: object) => ({ entity, ...its(part), body });
  const set = (name: string) => (is: string) => {
    run({ name: DOES, args: as({ [name]: is }) } as Parameters<typeof run>[0]);
  };
  const choice = (label: string, name: string, value: string, options: typeof SHAPES) => (
    <Choice {...{ label, value, options }} does={DOES} choose={set(name)} />
  );
  if (body && "origin" in body)
    return (
      <p>
        {choice("Made as", "shape", body.shape, SHAPES)}{" "}
        {choice("Stands on", "origin", body.origin, ORIGINS)}
      </p>
    );
  if (body && "shape" in body && "temperature" in body) {
    const params = (params: object) => ({ params });
    const set = (name: string) => (is: unknown) => {
      run({ name: DOES, args: as(params({ [name]: is })) } as Parameters<typeof run>[0]);
    };
    const { cone, soft } = "cone" in body ? body : { cone: null, soft: null };
    return (
      <>
        <p>
          {choice("Shines as", "shape", body.shape, LIGHTS)}{" "}
          {"unit" in body && (
            <Choice
              label="Power in"
              value={body.unit}
              options={UNITS}
              does={DOES}
              choose={set("unit")}
            />
          )}{" "}
          <ColorField
            {...{ engine }}
            label="color of the light"
            does={DOES}
            color={body.color ?? WHITE}
            surface
            args={(color) => as(params({ color }))}
          />{" "}
          {"shadows" in body && (
            <label>
              <input
                type="checkbox"
                data-do="entity.setBody"
                checked={body.shadows}
                onChange={({ target }) => set("shadows")(target.checked)}
              />{" "}
              Shadows
            </label>
          )}{" "}
          {"reach" in body && (
            <label>
              <input
                type="checkbox"
                data-do="entity.setBody"
                checked={body.reach !== null}
                onChange={({ target }) =>
                  set("reach")(target.checked ? defaults.value.editor.lampEnds : null)
                }
              />{" "}
              Lights only so far
            </label>
          )}
        </p>
        {typeof cone === "number" && typeof soft === "number" && (
          <p data-cone>{sayCone(cone, soft)}</p>
        )}
      </>
    );
  }
  if (!body || !("form" in body)) return null;
  return (
    <p>
      {choice("Form", "form", body.form, FORMS)}{" "}
      <ColorField
        {...{ engine }}
        label="color"
        does={DOES}
        color={body.color ?? ORANGE}
        surface
        args={(color) => as({ color })}
      />
    </p>
  );
}
