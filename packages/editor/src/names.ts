import { cameWith } from "./bridge/id.ts";
import type { Lists, Outline } from "./bridge/messages.ts";
import { nearestFrame } from "./bridge/time.ts";

type Placement = Lists["placements"][number];

const found = new WeakMap<object, Map<unknown, unknown>>();
const ofEntity = new WeakMap<object, Map<string, Placement[]>>();
const filmed = new WeakMap<object, Map<unknown, Placement[]>>();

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

/** The scene in which everything stands that this entity is made of, when it is a group. */
export const insideOf = (entity: Lists["entities"][number] | undefined): string | undefined =>
  entity?.parts.flatMap(({ body }) => (body && "scene" in body ? [body.scene] : []))[0];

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
  // With every picture of a film that plays somebody asks again.
  let all = ofEntity.get(outline.placements);
  if (!all) {
    all = Map.groupBy(outline.placements, (one) => one.entity);
    ofEntity.set(outline.placements, all);
  }
  return { entity, placements: (entity && all.get(id)) ?? [] };
}

/** All that stands for these ids, each once and in this order. */
export function placementsOf(outline: Outline | undefined, ids: string[]): Placement[] {
  return [...new Set(ids.flatMap((id) => chosenIn(outline, id).placements))];
}

/** The same rows, each after what it goes along with, and in how many it is. */
export function inEachOther(all: Placement[]): [placement: Placement, depth: number][] {
  const there = new Set(all.map(({ id }) => id));
  const on = Map.groupBy(all, ({ parent }) =>
    parent && there.has(parent.placement) ? parent.placement : "",
  );
  const rows: [Placement, number][] = [];
  const add = (from: Placement[]) => {
    const open = from.map((one): [Placement, number] => [one, 0]).reverse();
    for (let next = open.pop(); next; next = open.pop()) {
      const [one, depth] = next;
      if (!there.delete(one.id)) continue;
      rows.push(next);
      for (const each of on.get(one.id)?.toReversed() ?? []) open.push([each, depth + 1]);
    }
  };
  add(on.get("") ?? []);
  // Of a file in which some go along with each other they are seen too.
  if (there.size > 0) add(all);
  return rows;
}

/** What to call the next film. The first one has no number. */
export const nextFilm = (names: string[]) =>
  names.length === 0 ? "Film" : nextName("Film", ["Film 1", ...names]);

/**
 * What to call the next one of a kind: the first free number, counted from 1. Cameras are called
 * as on a set: A, B, C … Z, AA, AB …
 */
export function nextName(kind: string, names: string[]): string {
  const taken = new Set(names);
  if (kind === "Camera") {
    const letters = (n: number): string =>
      (n < 26 ? "" : letters(Math.floor(n / 26) - 1)) + String.fromCharCode(65 + (n % 26));
    let at = 0;
    while (taken.has(`Camera ${letters(at)}`)) at++;
    return `Camera ${letters(at)}`;
  }
  let number = 1;
  while (taken.has(`${kind} ${number}`)) number++;
  return `${kind} ${number}`;
}

/**
 * The cameras of a scene, in the order they came. The number of a camera is its place in here,
 * counted from 1, and the first nine have a key.
 */
export function camerasIn(outline: Outline, scene: string | null | undefined): Placement[] {
  const all = filmed.get(outline) ?? new Map<unknown, Placement[]>();
  filmed.set(outline, all);
  let its = all.get(scene);
  if (!its) {
    its = outline.placements.filter((one) => one.scene === scene && films(outline, one.entity));
    all.set(scene, its);
  }
  return its;
}

/** The cameras with their names. Those that are called the same get numbers. */
export function cameraNames(outline: Outline, cameras: Placement[]): [id: string, name: string][] {
  const names = numberedAlike(cameras.map(({ id }) => placementName(outline, id)));
  return cameras.map(({ id }, at) => [id, names[at] ?? ""]);
}

/** The same names, with a number in those that are there more than once. */
export function numberedAlike(names: string[]): string[] {
  const alike = Map.groupBy(names, (name) => name);
  const before = new Map<string, number>();
  return names.map((name) => {
    const number = (before.get(name) ?? 0) + 1;
    before.set(name, number);
    return alike.get(name)?.length === 1 ? name : `${name} (${number})`;
  });
}

/** The number and the name of each. The number is also its key. */
export function numbered(outline: Outline, cameras: Placement[]): [id: string, name: string][] {
  return cameraNames(outline, cameras).map(([id, name], at) => [id, `${at + 1} ${name}`]);
}

/** The name of the next new project, one above all there are. */
export function untitled(names: string[]): string {
  const numbers = names.map((name) => Number(/^Untitled ([1-9]\d{0,14})$/.exec(name)?.[1] ?? 0));
  return `Untitled ${Math.max(0, ...numbers) + 1}`;
}

/**
 * The placement of the camera nobody needs to hear of: the only one of a scene for pictures and
 * texts, which came with it. Such a scene is one color, and nothing in it has a depth.
 */
export function quietCamera(outline: Outline | undefined, scene: string | null | undefined) {
  if (!outline || !scene || byId(outline.scenes, scene)?.sky !== "color") return undefined;
  const [camera, another] = camerasIn(outline, scene);
  if (!camera || another || !cameWith(scene, camera.id)) return undefined;
  const deep = ({ entity }: Placement) =>
    byId(outline.entities, entity)?.parts.some(({ kind }) => /^(shape|light)$/.test(kind));
  return outline.placements.some((one) => one.scene === scene && deep(one)) ? undefined : camera;
}

/** Whether it can be made larger. A camera, a light and a sound are as large as they are. */
export const hasSize = (entity: Outline["entities"][number] | undefined) =>
  !entity?.parts.length || entity.parts.some(({ kind }) => !/^(camera|light|sound)$/.test(kind));

/** Whether there is a camera in it, whatever else is. */
export const films = (outline: Outline, entity: string) =>
  (byId(outline.entities, entity)?.camera ?? null) !== null;

export function kindOf(outline: Outline, entity: string): string | undefined {
  return byId(outline.entities, entity)?.kind;
}

/**
 * The shot that frame `n` of a film belongs to, or the last one when there are fewer. The
 * outline is up to date as soon as something is done, and other answers come a bit later.
 */
export function shotAt(outline: Outline, film: Lists["films"][number], n: number) {
  let [start, is]: [number, Lists["shots"][number] | undefined] = [0, undefined];
  for (const shot of outline.shots) {
    if (shot.film !== film.id || shot.off) continue;
    // Of those that begin with the same frame only the last one has any.
    if (nearestFrame(start, film.fps) > n) break;
    is = shot;
    start += Math.max(shot.length, 0);
  }
  return is;
}

/** A name that somebody gave to numbers, as it begins a line. */
export const titled = (name: string) => name.charAt(0).toUpperCase() + name.slice(1);
