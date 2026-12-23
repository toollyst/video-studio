import type { Lists, Outline } from "./bridge/messages.ts";

type Placement = Lists["placements"][number];

const found = new WeakMap<object, Map<unknown, unknown>>();

/** The row with this id. A scene can have thousands, and whoever lists them asks for each. */
export function byId<R extends { id: string }>(
  rows: R[],
  id: string | null | undefined,
): R | undefined {
  // Nobody changes a list of the outline. One in which something is new is another list.
  let all = found.get(rows);
  if (!all) {
    all = new Map(rows.map((row) => [row.id, row]));
    found.set(rows, all);
  }
  return all.get(id) as R | undefined;
}

/** What people call a placement: by its own name there, or by that of its entity. */
export function placementName(outline: Outline, id: string | null | undefined): string {
  const placement = byId(outline.placements, id);
  return placement?.label ?? byId(outline.entities, placement?.entity)?.name ?? "";
}

/**
 * What stands for the chosen id: an entity with everywhere it is, or a placement with its
 * entity. Nothing when it is not in the project (any more).
 */
export function chosenIn(
  outline: Outline | undefined,
  id: string,
): { entity: Lists["entities"][number] | undefined; placements: Placement[] } {
  if (!outline) return { entity: undefined, placements: [] };
  const placement = byId(outline.placements, id);
  const entity = byId(outline.entities, placement?.entity ?? id);
  if (placement) return { entity, placements: [placement] };
  return { entity, placements: outline.placements.filter((one) => entity && one.entity === id) };
}

/** The name of the next new project, one above all there are. */
export function untitled(names: string[]): string {
  const numbers = names.map((name) => Number(/^Untitled ([1-9]\d{0,14})$/.exec(name)?.[1] ?? 0));
  return `Untitled ${Math.max(0, ...numbers) + 1}`;
}

/**
 * The placement of the camera nobody needs to hear of: the only one of a scene that is one
 * color, for pictures and texts.
 */
export function quietCamera(outline: Outline | undefined, scene: string | null | undefined) {
  if (!outline || byId(outline.scenes, scene)?.sky !== "color") return undefined;
  const cameras = outline.placements.filter(
    (one) => one.scene === scene && kindOf(outline, one.entity) === "camera",
  );
  return cameras.length === 1 ? cameras[0] : undefined;
}

export function kindOf(outline: Outline, entity: string): string | undefined {
  return byId(outline.entities, entity)?.kind;
}
