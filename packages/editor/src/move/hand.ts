import type { Engine } from "../bridge/engine.ts";
import type {
  Answers,
  Held,
  Outline,
  Path,
  Point,
  Refused,
  Sight,
  Where,
} from "../bridge/messages.ts";
import { going, type How, type When } from "./command.ts";
import { axisOf, type Handle, pullBy } from "./handles.ts";
import { type Chosen, handGoesInto, layersIn } from "./layer.ts";
import { meets, planeOf, type Spot, spotOf } from "./plane.ts";
import type { Taken } from "./rings.ts";

/** What is on screen: how to ask for it, what a command says about it, and people. */
export type Moment = { ask: object; when: When; shot: string | undefined; says: string };

/** What a press on the picture met, and where the chosen things were at that moment. */
export type Touched = {
  moment: Moment;
  spot: Spot;
  sight: Sight;
  hits: { placement: string; at: Point }[];
  /** Which of them a hand takes that goes on. */
  first: { placement: string; at: Point } | undefined;
  placements: Outline["placements"];
  where: (Where | Refused)[];
  /** What a placement goes along with, by its id. */
  along: (id: string) => string | undefined;
  /** On what the one stands that the hand takes. */
  foot: Point | null;
  /** What is there of the paths of the chosen things, and those paths. */
  path?: Held | null;
  paths?: Record<string, Path>;
  /** What of the arrows and squares at the chosen thing was pressed, and where those are. */
  handle?: { is: Handle; at: Point } | undefined;
  /** Or what of the rings and small squares. */
  spin?: Taken | undefined;
};

/** Something that goes with the hand, and what to say about that. */
export type Moving = {
  /** It can say something else whenever the hand went on. */
  readonly says: string;
  /** With `other` it snaps when it otherwise does not, and the other way round. */
  to: (spot: Spot, other: boolean) => void;
  commit: () => Promise<void>;
  cancel: () => Promise<void>;
};

/** One hand at a time. */
export type Turn = {
  /** When everything is done that hands did before. */
  before: Promise<void>;
  /** Now it is the turn of whatever comes after this one. */
  done: () => void;
};

/** What is no further behind something than this part of how far it is away is at the same place. */
const SAME = 1e-6;

/**
 * Nothing when nothing can be seen there. `chosen` gives what is chosen when it is asked, and
 * `here` is whether the first of that has to be there, whatever is touched. `open` gives the
 * point whose handles are seen, and `whole` is whether the paths do not count. A hand takes
 * `again` before anything else when that is there and chosen. With `pinned` it can be something
 * that is pinned.
 */
export async function touch(
  engine: Engine,
  moment: Moment,
  chosen: () => Outline["placements"],
  spot: Spot,
  aspect: number,
  here: boolean,
  open: () => string | undefined,
  { whole, again, pinned }: { whole: boolean; again?: string | undefined; pinned: boolean },
  layer?: Chosen,
): Promise<Touched | undefined> {
  const its = layer && { into: layer.id };
  const ask = { ...moment.ask, ...its, point: spot, aspect, pinned };
  const picked = await engine.ask("view.pick", ask);
  if ("refused" in picked || !picked.camera) return undefined;
  const { hits, t, camera: sight } = picked;
  const goes = async (one: Outline["placements"][number]) => {
    const said = await engine.ask("motion.layers", { placement: one.id, t: 0 });
    return { ...one, moves: handGoesInto(layersIn(said), one.moves, layer) };
  };
  const placements = await Promise.all(chosen().map(goes));
  const all = engine.watch("project.outline").value?.placements ?? [];
  const parents = new Map(all.map(({ id, parent }) => [id, parent?.placement]));
  const along = (id: string) => parents.get(id);
  const ids = placements.map(({ id }) => id);
  const same = again && ids.includes(again) && hits.find((hit) => hit.placement === again);
  // Of several that are at the same place nobody sees which one is in front, so it is that one.
  const near = (hits[0]?.distance ?? 0) * (1 + SAME);
  const first =
    same || hits.find((hit) => hit.distance <= near && ids.includes(hit.placement)) || hits[0];
  const placement = ids.find((id) => !here && id === first?.placement) ?? ids[0];
  const moving = placements.flatMap(({ id, moves }) => (moves && !here && !whole ? [id] : []));
  const [places, under, held, ways] = await Promise.all([
    engine.ask("where", { placements: ids, t }),
    placement ? engine.ask("under", { placement, t }) : { at: null },
    moving.length > 0 ? engine.ask("view.pick", { ...ask, paths: moving, open: open() }) : picked,
    engine.ask("motion.path", { placements: moving, ...its }),
  ]);
  if (!("all" in places)) return undefined;
  const where = places.all;
  const foot = "at" in under ? under.at : null;
  const path = "path" in held ? held.path : null;
  const paths = pathsOf(moving, ways);
  return { moment, spot, sight, hits, first, placements, where, along, foot, path, paths };
}

/** The paths of these placements, by their ids. One that cannot be calculated is left out. */
export function pathsOf(ids: string[], said: Answers["motion.path"]): Record<string, Path> {
  const all = "paths" in said ? said.paths : [];
  const there = all.map((path, at) => ("refused" in path ? [] : [[ids[at], path]]));
  return Object.fromEntries(there.flat());
}

/** In whole micrometers, as the engine keeps them. Then back where it was is no way at all. */
const tidy = (x: number) => Math.round(x * 1e6) / 1e6 + 0;

/** Takes what is chosen by a place of it. `by` is how far it goes with a hand that is there. */
export function hold(touched: Touched, how: How, at: Point) {
  const { moment, sight, hits, placements, where, along } = touched;
  const { plane, way, drag, only } = pull(touched, at, touched.foot);
  // Nothing that is seen there is too far, and up in the sky it is as far away as it is now.
  const here = (to: Spot) =>
    way(
      meets(sight, plane, to, hits.length > 0 ? Number.POSITIVE_INFINITY : undefined) ??
        meets(sight, { through: at, normal: sight.back }, to),
    );
  const by = how === "here" ? here : drag;
  return { ...going(placements, where, moment.when, how, along), by, only };
}

/** How far something goes with a hand that holds it at a place. `foot` is what it stands on. */
export function pull({ spot, sight, handle }: Touched, at: Point, foot: Point | null) {
  const plane = planeOf(sight, at, foot);
  const way = (is: Point | undefined) =>
    is?.map((x, i) => tidy(x - (plane.through[i] ?? 0))) as Point | undefined;
  // In the picture the point it is moved by goes as far as the hand, which can be elsewhere on it.
  const from = spotOf(sight, plane.through) ?? spot;
  const drag = ([x, y]: Spot) =>
    way(meets(sight, plane, [x + from[0] - spot[0], y + from[1] - spot[1]]));
  if (!handle) return { plane, way, drag, only: { flat: plane.normal } };
  const by = pullBy(sight, handle.at, handle.is, spot);
  const tidied = (to: Spot) => by(to)?.map(tidy) as Point | undefined;
  return { plane, way, drag: tidied, only: axisOf(handle.is.name) };
}
