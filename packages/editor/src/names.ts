import type { Outline } from "./bridge/messages.ts";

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
  if (outline?.scenes.find(({ id }) => id === scene)?.sky !== "color") return undefined;
  const cameras = outline.placements.filter(
    (one) => one.scene === scene && kindOf(outline, one.entity) === "camera",
  );
  return cameras.length === 1 ? cameras[0] : undefined;
}

export function kindOf(outline: Outline, entity: string): string | undefined {
  return outline.entities.find(({ id }) => id === entity)?.kind;
}
