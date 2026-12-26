import { Choice } from "@kopfkino/ui";
import type { Engine } from "../bridge/engine.ts";
import type { Color, Outline } from "../bridge/messages.ts";
import { ColorField } from "../ColorField.tsx";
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
const ORANGE: Color = { space: "srgb", v: [1, 0.6, 0] };
const DOES = "entity.setBody";

type Props = {
  engine: Engine | undefined;
  entity: Outline["entities"][number];
  run: Does["run"];
};

/** What it is made of, beside its measures: which shape, or how a point is shown. */
export function BodyOf({ engine, entity: { id, body }, run }: Props) {
  const as = (body: object) => ({ entity: id, body });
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
