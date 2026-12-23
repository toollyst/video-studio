import type { Engine } from "../bridge/engine.ts";
import type { Outline, Point, Refused, Sight, Where } from "../bridge/messages.ts";
import { going, type How, type When } from "./command.ts";
import { meets, planeOf, type Spot, spotOf } from "./plane.ts";

/** What is on screen: how to ask for it, what a command says about it, and people. */
export type Moment = { ask: object; when: When; shot: string | undefined; says: string };

/** What a press on the picture met, and where the chosen things were at that moment. */
export type Touched = {
  moment: Moment;
  spot: Spot;
  sight: Sight;
  hits: { placement: string; at: Point }[];
  placements: Outline["placements"];
  where: (Where | Refused)[];
  /** On what the one stands that the hand takes. */
  foot: Point | null;
};

/** Something that goes with the hand, and what to say about that. */
export type Moving = {
  says: string;
  to: (spot: Spot) => void;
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

/**
 * Nothing when nothing can be seen there. `chosen` gives what is chosen when it is asked, and
 * `here` is whether the first of that has to be there, whatever is touched.
 */
export async function touch(
  engine: Engine,
  moment: Moment,
  chosen: () => Outline["placements"],
  spot: Spot,
  aspect: number,
  here: boolean,
): Promise<Touched | undefined> {
  const picked = await engine.ask("view.pick", { ...moment.ask, point: spot, aspect });
  if ("refused" in picked || !picked.camera) return undefined;
  const { hits, t, camera: sight } = picked;
  const placements = chosen();
  const ids = placements.map(({ id }) => id);
  const placement = ids.find((id) => !here && id === hits[0]?.placement) ?? ids[0];
  const [places, under] = await Promise.all([
    engine.ask("where", { placements: ids, t }),
    placement ? engine.ask("under", { placement, t }) : { at: null },
  ]);
  if (!("all" in places)) return undefined;
  const where = places.all;
  const foot = "at" in under ? under.at : null;
  return { moment, spot, sight, hits, placements, where, foot };
}

/** In whole micrometers, as the engine keeps them. Then back where it was is no way at all. */
const tidy = (x: number) => Math.round(x * 1e6) / 1e6 + 0;

/** Takes what is chosen by a place of it. `by` is how far it goes with a hand that is there. */
export function hold(touched: Touched, how: How, at: Point) {
  const { moment, spot, sight, hits, placements, where, foot } = touched;
  const plane = planeOf(sight, at, foot);
  const way = (is: Point | undefined) =>
    is?.map((x, i) => tidy(x - (plane.through[i] ?? 0))) as Point | undefined;
  // In the picture the point it is moved by goes as far as the hand, which can be elsewhere on it.
  const from = spotOf(sight, plane.through) ?? spot;
  const drag = ([x, y]: Spot) =>
    way(meets(sight, plane, [x + from[0] - spot[0], y + from[1] - spot[1]]));
  // Nothing that is seen there is too far, and up in the sky it is as far away as it is now.
  const here = (to: Spot) =>
    way(
      meets(sight, plane, to, hits.length > 0 ? Number.POSITIVE_INFINITY : undefined) ??
        meets(sight, { through: at, normal: sight.back }, to),
    );
  return { ...going(placements, where, moment.when, how), by: how === "here" ? here : drag };
}
