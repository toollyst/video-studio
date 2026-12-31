import type { Engine } from "../bridge/engine.ts";
import type { Answers, Args, Point, Sight } from "../bridge/messages.ts";
import { defaults } from "../defaults/defaults.ts";
import { placeInside } from "./frame.ts";
import type { Touched } from "./hand.ts";
import { metersOf, type Spot } from "./plane.ts";

/** Whether what a hand moves goes to something exact, and to what. */
export type Snapping = {
  on: boolean;
  /** So many meters are a step, or 0 for none. */
  grid: number;
  /** To the sides and middles of others. */
  things: boolean;
  /** Onto what is under the hand. */
  onto: boolean;
  /** Whether a moment in the timeline goes to another one, whether the rest is on or not. */
  moments: boolean;
};
export type Met = Extract<Answers["view.snap"], { met: unknown }>["met"];

type Way = {
  /** What goes, the first being the one that has to be exact. Without any it is a point. */
  ids: string[];
  from: Point;
  way: Point;
  spot: Spot;
  only: Pick<Args["view.snap"], "along" | "flat">;
  /** Whether a hand has the thing itself, and no handle of it. */
  isBody: boolean;
};

/** What a hand does, by how far it goes. */
export type Going = Pick<Way, "ids" | "from" | "only"> & {
  by: (spot: Spot) => Point | undefined;
  /** The arguments of its command. */
  args: (way: Point) => object;
};

const less = (a: Point, b: Point): Point => [a[0] - b[0], a[1] - b[1], a[2] - b[2]];

/** How far something goes that would go so far, and what it meets there. */
export async function snapped(
  engine: Engine | undefined,
  { moment, sight, where, placements }: Pick<Touched, "moment" | "sight" | "where" | "placements">,
  { grid, things, onto }: Snapping,
  { ids, from, way, spot, only, isBody }: Way,
): Promise<{ way: Point; met: Met }> {
  let to: Point = [from[0] + way[0], from[1] + way[1], from[2] + way[2]];
  let limits = only;
  const [first] = ids;
  // Several would stand on each other.
  if (engine && onto && isBody && ids.length === 1 && first) {
    const is = where[placements.findIndex(({ id }) => id === first)];
    const start = is && "in" in is ? placeInside(is.in, from) : undefined;
    const ask = { ...moment.ask, placement: first, point: spot, aspect: aspectOf(sight) };
    const said = await engine.ask("view.step", { ...ask, ...(start && { from: start }) });
    if ("at" in said) {
      to = said.at;
      limits = { flat: [0, 1, 0] };
    }
  }
  const isPoint = ids.length === 0;
  if (isPoint && grid === 0) return { way, met: [] };
  const said = await engine?.ask("view.snap", {
    ...moment.ask,
    ...limits,
    placements: ids,
    to,
    near: metersOf(sight, from, defaults.value.editor.hand.snap),
    things: things && !isPoint,
    ...(grid > 0 && { grid }),
  });
  if (!said || "refused" in said) return { way: less(to, from), met: [] };
  return { way: less(said.p, from), met: said.met };
}

const aspectOf = ({ right, up }: Sight) => Math.hypot(...right) / Math.hypot(...up);
