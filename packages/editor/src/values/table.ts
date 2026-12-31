import { refused } from "../all/app.ts";
import type { Lists, Name, ValueOverTime } from "../bridge/messages.ts";
import { hasSize } from "../names.ts";
import type { As } from "./Numbers.tsx";

/** Something that an entity is made of. */
export type Part = Lists["entities"][number]["parts"][number];

/** The part that a value is about when nobody says which. */
export const MAIN = "main";
/** Where a value of a part is written. Those of the main part are found without its name. */
export const fieldOf = (part: string, path: string) =>
  part === MAIN ? path : `parts.${part}.${path}`;
/** What says which part a command is about. */
export const its = (part: string | undefined) => (part && part !== MAIN ? { part } : {});

/** What is looked at, with all that the rows below can need. */
export type Of = {
  /** The record that the values are written in. */
  id: string;
  shot?: Lists["shots"][number] | undefined;
  scene?: Lists["scenes"][number] | undefined;
  entity?: Lists["entities"][number] | undefined;
  /** What of the entity. */
  part?: Part | undefined;
  placement?: Lists["placements"][number] | undefined;
  /** Whether turning it leaves its path as it is. */
  alone?: boolean;
  /** What it is at the moment on screen, for what changes with time. */
  rows?: ValueOverTime[];
};

/** A value that can be seen and changed. */
export type ValueRow = {
  /** Several are sent together. */
  label: string | string[];
  /** Where it is written, when that can be something else than a fixed value. */
  path?: string;
  as: As | "text";
  /** Only for the hand. What is typed can go further, and the engine says when it is too far. */
  min?: number;
  max?: number;
  /** How much one pixel is, when that is not usual. */
  step?: number;
  does: Name;
  /**
   * `null` is something else than a fixed value. A text is all there is to say. Without anything
   * it has no such value.
   */
  read: (of: Of) => (number | string)[] | string | null | undefined;
  args: (of: Of, values: (number | string)[], touched: number) => object;
  /** Whether something else changes it over time while these numbers stay. */
  moves?: (of: Of) => boolean;
};

const shape = ({ part }: Pick<Of, "part">) =>
  part?.body && "shape" in part.body ? part.body : undefined;
/** One measure of a shape, as the engine calls it. */
const measure = (
  name: string,
  label: string | string[],
  as: "length" | "number" = "length",
): ValueRow => ({
  label,
  path: `body.params.${name}`,
  as,
  min: 0,
  does: "entity.setBody",
  read: (of) => {
    const is = (shape(of) as Record<string, unknown> | undefined)?.[name];
    return typeof is === "number" ? [is] : (is as number[] | null | undefined);
  },
  args: ({ id, part }, values) => {
    // A hand and a calculation can end between two numbers of pieces.
    const all = as === "number" ? values.map((x) => Math.round(Number(x))) : values;
    const is = typeof label === "string" ? all[0] : all;
    return { entity: id, ...its(part?.part), body: { params: { [name]: is } } };
  },
  ...(as === "number" && { step: 1 }),
});
const SIZE = measure("size", ["width", "height", "depth"]);
const RADIUS = measure("radius", "radius");
const HEIGHT = measure("height", "height");
const AROUND = measure("around", "pieces around", "number");
const UP = measure("up", "pieces up", "number");
/** One number of a light. The hand stops at `max`, and without a value there is no line. */
const light = (
  name: string,
  label: string,
  more: Pick<ValueRow, "max" | "step"> & { min?: number; as?: As } = {},
): ValueRow => ({
  label,
  path: `body.params.${name}`,
  as: "number",
  min: 0,
  ...more,
  does: "entity.setBody",
  read: (of) => {
    const is = (shape(of) as Record<string, unknown> | undefined)?.[name];
    return typeof is === "number" ? [is] : name === "reach" ? undefined : null;
  },
  args: ({ id, part }, [is]) => ({
    entity: id,
    ...its(part?.part),
    body: { params: { [name]: is } },
  }),
});
const KELVINS = light("temperature", "Temperature K", {
  min: 1000,
  max: 20000,
  step: 20,
  as: "temperature",
});
const LAMP = [
  light("power", "Power", { step: 5 }),
  KELVINS,
  light("size", "Bulb radius", { min: 0.001, as: "length" }),
  light("reach", "Ends after", { min: 0.01, as: "length" }),
];
const text = (label: string, does: Name, of: "shot" | "entity" | "scene", name: string) =>
  ({
    label,
    as: "text",
    does,
    read: (is) => [String((is[of] as Record<string, unknown> | undefined)?.[name] ?? "")],
    args: ({ id }, [text]) => ({ [of]: id, [name]: text }),
  }) satisfies ValueRow;

/** What is shown of each kind of thing. A line here is all that another value needs. */
export const TABLE: Record<string, ValueRow[]> = {
  shot: [
    text("Number", "shot.setNumber", "shot", "number"),
    text("Name", "shot.rename", "shot", "name"),
  ],
  scene: [text("Scene number", "scene.setNumber", "scene", "number")],
  entity: [text("Name", "entity.rename", "entity", "name")],
  "shape.box": [
    SIZE,
    measure("round", "round edges"),
    measure("roundSteps", "pieces of an edge", "number"),
  ],
  "shape.plane": [measure("size", ["width", "depth"])],
  "shape.ball": [RADIUS, AROUND, UP],
  "shape.cylinder": [RADIUS, HEIGHT, AROUND],
  "shape.cone": [RADIUS, HEIGHT, AROUND],
  "shape.capsule": [RADIUS, measure("length", "straight part"), AROUND, UP],
  "shape.stairs": [SIZE, measure("steps", "steps", "number")],
  "shape.ramp": [SIZE],
  "shape.sun": [
    light("power", "Lux", { step: 200 }),
    KELVINS,
    light("size", "Degrees wide", { max: 90, step: 0.01, as: "angle" }),
  ],
  "shape.point": LAMP,
  "shape.spot": [
    ...LAMP,
    light("cone", "Cone", { min: 1, max: 180, step: 0.25, as: "angle" }),
    light("soft", "Soft edge", { max: 1, step: 0.005 }),
  ],
  part: [
    {
      label: ["part x", "part y", "part z"],
      as: "length",
      does: "entity.setPart",
      read: ({ part }) => part?.p,
      args: ({ id, part }, p) => ({ entity: id, part: part?.part, p }),
    },
    {
      label: ["part turn x", "part turn y", "part turn z"],
      as: "angle",
      does: "entity.setPart",
      read: ({ part }) => part?.turn.e,
      args: ({ id, part }, e) => ({ entity: id, part: part?.part, e }),
    },
    {
      label: ["part size x", "part size y", "part size z"],
      as: "number",
      does: "entity.setPart",
      read: ({ part }) => (/^(camera|light)$/.test(part?.kind ?? "") ? undefined : part?.s),
      args: ({ id, part }, s) => ({ entity: id, part: part?.part, s }),
    },
  ],
  placement: [
    {
      label: ["x", "y", "z"],
      path: "at.p",
      as: "length",
      does: "placement.move",
      read: ({ placement }) => placement?.p,
      args: ({ id }, p) => ({ placement: id, p }),
      moves: ({ placement }) => placement?.moves ?? false,
    },
    {
      label: ["turn x", "turn y", "turn z"],
      path: "at.q",
      as: "angle",
      does: "placement.rotate",
      read: ({ placement }) => placement && (placement.turn?.e ?? null),
      // Only `turn y` can turn a path.
      args: ({ id, placement, alone }, e, touched) => {
        const path = placement?.moves && !placement.follows;
        return { placement: id, e, ...((alone || (path && touched !== 1)) && { alone: true }) };
      },
      moves: ({ rows }) => rows?.some((one) => one.field.startsWith("turn.") && one.keyed) ?? false,
    },
    {
      label: "size",
      path: "at.s",
      as: "number",
      does: "placement.scale",
      read: ({ entity, placement }) => {
        if (!placement || !hasSize(entity)) return undefined;
        const { s } = placement;
        const [one] = s ?? [];
        if (!s || one === undefined) return null;
        if (s.every((x) => x === one)) return [one];
        // What is only flipped is as large as before.
        return s.every((x) => Math.abs(x) === Math.abs(one)) ? [Math.abs(one)] : s.join(", ");
      },
      args: ({ id, placement }, [x]) => {
        const is = placement?.s ?? [1, 1, 1];
        const flipped = is.some((x) => x < 0) && is.some((x) => x > 0);
        // One number cannot say which of them are turned around then.
        if (flipped && Number(x) < 0) {
          return refused(
            "badValue",
            "it is flipped along some axes",
            "type a size above 0, or Flip",
          );
        }
        return { placement: id, s: is.map((s) => (flipped && s < 0 ? -Number(x) : x)) };
      },
    },
  ],
};

/** The kind of a shape in `TABLE`. */
export const shapeOf = (part: Part | undefined) => `shape.${shape({ part })?.shape}`;
/** The measures of a shape. A light and whatever else is no shape has none. */
export const measuresOf = (part: Part | undefined) =>
  part?.kind === "shape" ? TABLE[shapeOf(part)] : undefined;
