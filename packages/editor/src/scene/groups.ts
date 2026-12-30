import type { Lists, Outline } from "../bridge/messages.ts";
import { byId, inEachOther, placementName } from "../names.ts";

type Placement = Lists["placements"][number];
/** In the order in which they stand in the list, each with what stands above it. */
export const GROUPS = {
  cast: "Cast",
  cameras: "Cameras",
  lights: "Lights",
  sounds: "Sounds",
  rest: "Background and props",
  set: "Set",
};
export type Group = keyof typeof GROUPS;
export type Listed = {
  id: string;
  depth: number;
  text: string;
  isHead?: boolean;
  /** Whether it is seen, where it can be hidden. */
  seen?: boolean;
};

/** With more of them than this nobody is interested in each at first. */
const MANY = 20;
export const headOf = (group: Group) => `group ${group}`;

/** What it is by itself, wherever it goes along. The others stay with what they are on. */
function own({ pinned, moves }: Placement, entity: Lists["entities"][number] | undefined) {
  const { kind, category } = entity ?? {};
  if (pinned) return "set";
  if (kind === "camera") return "cameras";
  if (kind === "light" || category === "light") return "lights";
  if (category === "sound") return "sounds";
  return moves || category === "person" || category === "vehicle" ? "cast" : undefined;
}

/** Which group each of them is in. A hat stays with whoever wears it. */
export function groupsOf(outline: Outline, here: Placement[]): Map<string, Group> {
  const ids = new Map(here.map((one) => [one.id, one]));
  const groups = new Map<string, Group>();
  for (const one of here) {
    const way: string[] = [];
    let group: Group | undefined;
    for (let at: Placement | undefined = one; at && !group; ) {
      group = groups.get(at.id) ?? own(at, byId(outline.entities, at.entity));
      if (group) break;
      way.push(at.id);
      const next: Placement | undefined = ids.get(at.parent?.placement ?? "");
      // In a broken file they can go round, and what is pinned is no longer with the others.
      at = next && !next.pinned && !way.includes(next.id) ? next : undefined;
    }
    for (const id of way) groups.set(id, group ?? "rest");
    if (way.length === 0 && group) groups.set(one.id, group);
  }
  return groups;
}

/** What a shot shows: what was seen in its pictures, and by which camera. */
export type InShot = { seen: ReadonlySet<string>; camera: string | null };

/** What of these belongs to the shot. Light and sound do wherever they come from. */
function only(all: Placement[], groups: Map<string, Group>, { seen, camera }: InShot) {
  const ids = new Map(all.map((one) => [one.id, one]));
  const keep = new Set<string>();
  for (const { id } of all) {
    const group = groups.get(id);
    const always = group === "lights" || group === "sounds";
    if (!(group === "cameras" ? id === camera || seen.has(id) : always || seen.has(id))) continue;
    // What it goes along with too, or it would look as if it did not.
    for (let at: string | undefined = id; at && !keep.has(at); ) {
      keep.add(at);
      const up: string | undefined = ids.get(at)?.parent?.placement;
      at = up !== undefined && groups.get(up) === group ? up : undefined;
    }
  }
  return all.filter(({ id }) => keep.has(id));
}

/** All lines of a scene, or only of what a shot shows: every group, and under it what is in it. */
export function listed(
  outline: Outline,
  scene: string | undefined,
  quiet: string | undefined,
  inShot?: InShot,
): Listed[] {
  const here = outline.placements.filter((one) => one.scene === scene && one.entity !== quiet);
  const groups = groupsOf(outline, here);
  const shown = inShot ? only(here, groups, inShot) : here;
  const all = Map.groupBy(shown, ({ id }) => groups.get(id) ?? "rest");
  return (Object.keys(GROUPS) as Group[]).flatMap((group) => {
    const its = all.get(group);
    if (!its) return [];
    const text = `${GROUPS[group]} ${its.length.toLocaleString("en")}`;
    const head: Listed = { id: headOf(group), depth: 0, text, isHead: true };
    const rows = inEachOther(its).map(([{ id, entity, shown }, depth]): Listed => {
      const { camera = null, parts = [] } = byId(outline.entities, entity) ?? {};
      const name = `${placementName(outline, id)}${camera !== null ? " (camera)" : ""}`;
      // Nobody sees a camera.
      const can = (camera === null || parts.length > 1) && group !== "sounds";
      return { id, depth: depth + 1, text: name, ...(can && { seen: shown }) };
    });
    return [head, ...rows];
  });
}

const SHUT = "shut ";
const OPEN = "open ";
/**
 * What hides what is in it: whatever somebody folded, and of the groups the set and those with
 * very many, until somebody opens them. `closed` is what was said about that so far.
 */
export function foldedOf(rows: Listed[], closed: ReadonlySet<string>): ReadonlySet<string> {
  const all = new Set(closed);
  rows.forEach(({ id, isHead }, at) => {
    if (!isHead) return;
    const next = rows.findIndex((row, n) => n > at && row.isHead);
    const many = (next < 0 ? rows.length : next) - at - 1;
    const usual = id === headOf("set") || (id === headOf("rest") && many > MANY);
    if (closed.has(SHUT + id) || (usual && !closed.has(OPEN + id))) all.add(id);
  });
  return all;
}

/** The other way round: what to keep once these are folded. */
export function closedOf(
  rows: Listed[],
  before: ReadonlySet<string>,
  folded: ReadonlySet<string>,
): ReadonlySet<string> {
  const all = new Set(folded);
  for (const { id, isHead } of rows) {
    if (!isHead) continue;
    const [is, was] = [all.delete(id), before.has(id)];
    if (is === was) continue;
    all.delete((is ? OPEN : SHUT) + id);
    all.add((is ? SHUT : OPEN) + id);
  }
  return all;
}
