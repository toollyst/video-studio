import { MAIN } from "./table.ts";

const LABELS: Record<string, string> = {
  "at.s": "Size",
  "show.picture": "Seen",
  "show.shadow": "Shadow",
  on: "There",
  "body.lens": "Lens",
  "body.exposure.aperture": "Aperture",
  "body.exposure.shutter": "Shutter",
  "body.exposure.motionBlur": "Motion blur",
  "body.exposure.opens": "Shutter opens",
  "body.exposure.iso": "Film speed",
  "body.exposure.filter": "Filter in stops",
  "body.exposure.brighter": "Brighter in stops",
  "body.params.power": "Power",
  "body.params.temperature": "Temperature",
  "body.params.color": "Color of the light",
  "body.params.reach": "Ends after",
  "body.params.cone": "Cone",
  "body.params.soft": "Soft edge",
  "body.params.shadows": "Shadows",
  "place.x": "Place x",
  "place.y": "Place y",
  "place.z": "Place z",
  "turn.x": "Turned x",
  "turn.y": "Turned y",
  "turn.z": "Turned z",
  "materials.main.base.base_color": "Color",
  "materials.main.base.specular_roughness": "Roughness",
  "materials.main.base.base_metalness": "Metal",
  "materials.main.base.coat_weight": "Coat",
  "materials.main.base.emission_luminance": "Glow",
  "materials.main.base.geometry_opacity": "Opacity",
};
/** A field, and which part of the entity or which of its materials it is about. */
function named(field: string): [of: string | undefined, field: string] {
  const [first, own = "", ...rest] = field.split(".");
  if (own === MAIN) return [undefined, field];
  if (first === "parts") return [own, rest.join(".")];
  return first === "materials" ? [own, ["materials", MAIN, ...rest].join(".")] : [undefined, field];
}
/** The usual name, or else the last word of the way to it. */
export function labelOf(field: string): string {
  const [of, its] = named(field);
  const label = LABELS[its] ?? (its.split(".").at(-1) ?? its).replaceAll("_", " ");
  return of === undefined ? label : `${label} of ${of}`;
}
export const hasLabel = (field: string) => named(field)[1] in LABELS;

/** How a value goes on to the next one. */
export const SHAPES = {
  auto: "Auto",
  line: "Straight",
  step: "Step",
  jump: "Jump",
  free: "By hand",
};
