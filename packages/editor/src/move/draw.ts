import type { Drag } from "../bridge/drag.ts";
import type { Engine } from "../bridge/engine.ts";
import { newId } from "../bridge/id.ts";
import type { Args, Point, Sight, Where } from "../bridge/messages.ts";
import { takesText } from "../keys.ts";
import { pictureAt } from "./carry.ts";
import { pathInWorld, placeInside, wayInside } from "./frame.ts";
import { type Moment, pathsOf } from "./hand.ts";
import { metersOf, type Spot } from "./plane.ts";

type Within = Extract<Where, { in: unknown }>["in"];

/** A way that is being drawn, and what to say beside the mouse. */
export type Drawn = {
  placement: string;
  /** How many places there are up to now. */
  count: number;
  beside?: { x: number; y: number; text: string } | undefined;
};

/** What draws it, and what it needs to know. Whatever can be another one by then is asked anew. */
export type Draws = {
  placement: string;
  /** When it begins, and in which layer. */
  now: Moment;
  into: object;
  engine: () => Engine | undefined;
  /** What is on screen now in the picture of what is filmed or in the plan, and from where. */
  moment: (isPlan: boolean) => Moment | undefined;
  sight: (isPlan: boolean) => Sight | undefined;
  /** Begins to drag the command that draws it. */
  start: () => Drag;
  shows: (is: Drawn | undefined) => void;
  refuse: (why: string) => void;
};

/** What a hand, a button or somebody else does with it. */
export type Drawer = {
  placement: string;
  /** Goes to a point of the picture, so many meters higher, and bent so far to the right. */
  to: (at: At, how: { nth?: number; higher?: number; aside?: number }) => Promise<void>;
  /** Takes the last place back. Without any left it is over. */
  back: () => Promise<void>;
  finish: () => Promise<void>;
  cancel: () => Promise<void>;
};

type At = { spot: Spot; aspect: number; isPlan: boolean };
type Place = {
  /** Where it would stand, in what it goes along with and in the world. */
  p: Point;
  at: Point;
  higher: number;
  aside: number;
  sight: Sight | undefined;
};
/** A hand that is down, where it is by now, which way it went first, and what it holds. */
type Hand = {
  id: number;
  x: number;
  y: number;
  height: number;
  now: { x: number; y: number };
  way?: "higher" | "aside";
  place?: Place;
  isWaiting?: boolean;
};

/** Nearer than this many points of the screen it is a press, and the same place. */
const PRESS = 4;

const plus = (a: Point, b: Point): Point => [a[0] + b[0], a[1] + b[1], a[2] + b[2]];
const cross = (a: Point, b: Point): Point => [
  a[1] * b[2] - a[2] * b[1],
  a[2] * b[0] - a[0] * b[2],
  a[0] * b[1] - a[1] * b[0],
];
const dot = (a: Point, b: Point) => a[0] * b[0] + a[1] * b[1] + a[2] * b[2];
const tidy = (x: number) => Math.round(x * 1e6) / 1e6 + 0;

/** Seen flat and level, as a drawing is. There a way is bent in the picture. */
const isDrawing = ({ across, back }: Sight) => across !== null && Math.abs(back[1]) <= 0.1;

/** What is to the right of the way from one place to another. Nothing when that goes straight up. */
function rightOf(from: Point, to: Point, sight: Sight | undefined): Point | undefined {
  const way: Point = [to[0] - from[0], to[1] - from[1], to[2] - from[2]];
  const is = cross(way, sight && isDrawing(sight) ? sight.back : [0, 1, 0]);
  const long = Math.hypot(...is);
  return long > 1e-6 ? [is[0] / long, is[1] / long, is[2] / long] : undefined;
}

/**
 * Where it begins: where something that goes somewhere already comes to, or where it is now. Or
 * why it cannot.
 */
async function begins({ placement, now, into, engine }: Draws) {
  const asks = engine();
  const picked = await asks?.ask("view.pick", { ...now.ask, point: [0.5, 0.5], aspect: 1 });
  if (!asks || !picked) return "the engine is not there";
  if ("refused" in picked) return picked.refused.say;
  const [is, ways] = await Promise.all([
    asks.ask("where", { placement, t: picked.t }),
    asks.ask("motion.path", { placements: [placement], ...into }),
  ]);
  if ("refused" in is) return is.refused.say;
  if (!("p" in is)) return "it is nowhere";
  const way = pathsOf([placement], ways)[placement];
  const end = way?.points.findLast(({ t }) => t !== null);
  const at = way && pathInWorld(is.in, way).points.find(({ id }) => id === end?.id);
  const p = placeInside(is.in, is.p);
  if (!p) return "what it goes along with has no size now";
  return { from: end && at ? { p: end.p, at: at.p } : { p, at: is.p }, within: is.in };
}

/**
 * Lets somebody press where something goes, one place after another, over what is filmed and over
 * the plan. A press at the same place again takes what is behind. It is one command, which is run
 * when it is finished, and until then the way is seen as it will be.
 */
export function draw(page: Window, what: Draws): Drawer {
  const { placement } = what;
  const { when } = what.now;
  /** Where it begins, in what it goes along with and in the world. */
  let from: { p: Point; at: Point } = { p: [0, 0, 0], at: [0, 0, 0] };
  let within: Within = null;
  const seed = newId("sd");
  const places: Place[] = [];
  let drag: Drag | undefined;
  /** Everything comes one after another, because a place depends on the one before. */
  let turn: Promise<void> = Promise.resolve();
  let hand: Hand | undefined;
  let last: { x: number; y: number; nth: number } | undefined;
  let over: { x: number; y: number } | undefined;
  let isAsking = false;
  let beside: Drawn["beside"];
  const gone = new AbortController();

  const shows = () => {
    if (!gone.signal.aborted) what.shows({ placement, count: places.length, beside });
  };
  const inTurn = (does: () => Promise<void> | void) => {
    turn = turn.then(does).catch((why: unknown) => what.refuse(String(why)));
    return turn;
  };
  /** Where a place is when it is lifted. */
  const lifted = ({ p, at, higher }: Place) => {
    const up: Point = [0, higher, 0];
    return { p: plus(p, wayInside(within, up) ?? up).map(tidy) as Point, at: plus(at, up) };
  };
  const before = (n: number) => {
    const place = places[n - 1];
    return place ? lifted(place) : from;
  };
  const args = (): Omit<Args["motion.drawPath"], "t" | "T"> => ({
    placement,
    points: places.map((place, n) => {
      const is = lifted(place);
      const right = place.aside ? rightOf(before(n).at, is.at, place.sight) : undefined;
      const way = right?.map((x) => x * place.aside) as Point | undefined;
      const bend = wayInside(within, way)?.map(tidy) as Point | undefined;
      return bend ? { p: is.p, bend } : { p: is.p };
    }),
    seed,
  });
  const send = async () => {
    if (places.length === 0) {
      await drag?.cancel();
      drag = undefined;
    } else {
      drag ??= what.start();
      drag.update({ ...args(), ...when });
    }
    shows();
  };
  const ask = async ({ spot: point, aspect, isPlan }: At, nth = 0, again = false) => {
    const now = what.moment(isPlan);
    const more = { placement, point, aspect, nth };
    // Only now, because the place before can still have been on its way.
    const from = before(again ? places.length - 1 : places.length).p;
    return now && what.engine()?.ask("view.step", { ...now.ask, ...more, from });
  };
  /** Goes there. With `again` it goes to what is behind the last place instead. */
  const go = (
    to: At,
    nth: number,
    again: boolean,
    how: { higher?: number; aside?: number },
    by?: Hand,
  ) =>
    inTurn(async () => {
      const at = again ? places.length - 1 : places.length;
      const sight = what.sight(to.isPlan);
      const said = await ask(to, nth, again);
      if (!said) return;
      if ("refused" in said) return what.refuse(said.refused.say);
      const { higher = 0, aside = 0 } = how;
      places[at] = { p: said.p, at: said.at, higher, aside, sight };
      if (by) by.place = places[at];
      await send();
    });
  const end = (how: () => Promise<void>) => {
    gone.abort();
    return inTurn(async () => {
      what.shows(undefined);
      await how();
    });
  };
  const finish = () => end(async () => drag?.commit());
  const cancel = () => end(async () => drag?.cancel());
  const back = () => {
    last = undefined;
    if (places.length === 0) return cancel();
    return inTurn(async () => {
      places.pop();
      await send();
    });
  };

  const meters = (x: number) => (Math.abs(x) < 100 ? x.toFixed(1) : Math.round(x).toString());
  /** How far it is to where the mouse is. Only the newest place counts. */
  const measure = async () => {
    if (isAsking) return;
    isAsking = true;
    let is: typeof over;
    do {
      is = over;
      const at = is && !hand && pictureAt(page.document, is.x, is.y);
      const said = at && (await ask(at).catch(() => undefined));
      const { x = 0, y = 0 } = is ?? {};
      const seconds = said && "time" in said ? (said.time / 705_600_000).toFixed(1) : "";
      if (!hand) {
        const text = said && "meters" in said ? `${meters(said.meters)} m · ${seconds} s` : "";
        beside = text ? { x, y, text } : undefined;
      }
      shows();
    } while (is !== over && !gone.signal.aborted);
    isAsking = false;
  };
  /** Up and down is how high the last place is, and to the sides how far the way is bent. */
  const pull = ({ clientX: x, clientY: y }: PointerEvent, by: Hand) => {
    by.now = { x, y };
    if (!by.way && Math.hypot(x - by.x, y - by.y) <= PRESS) return;
    by.way ??= Math.abs(y - by.y) > Math.abs(x - by.x) ? "higher" : "aside";
    const { way, height } = by;
    // Only the newest place counts.
    if (by.isWaiting) return;
    by.isWaiting = true;
    inTurn(async () => {
      by.isWaiting = false;
      const place = places.at(-1);
      if (!place?.sight || by.place !== place) return;
      const [right, down] = [by.now.x - by.x, by.now.y - by.y];
      const part = (way === "higher" ? -down : right) / height;
      let far = metersOf(place.sight, place.at, part);
      if (way === "aside") {
        // The way goes along with the hand, whichever side of it that is.
        const side = rightOf(before(places.length - 1).at, place.at, place.sight);
        if (side && dot(side, place.sight.right) < -1e-3) far = -far;
      }
      place[way] = tidy(far);
      const text = way === "higher" ? `${meters(far)} m higher` : `Bent by ${meters(far)} m`;
      beside = { ...by.now, text };
      await send();
    });
  };

  const on = <K extends keyof WindowEventMap>(name: K, hear: (event: WindowEventMap[K]) => void) =>
    page.addEventListener(name, hear, { capture: true, signal: gone.signal });
  on("pointerdown", (event) => {
    const { clientX: x, clientY: y, pointerId: id } = event;
    if (event.button !== 0 || hand) return;
    const at = pictureAt(page.document, x, y);
    if (!at) return;
    event.stopPropagation();
    const again = last && Math.hypot(x - last.x, y - last.y) <= PRESS;
    last = again && last ? { ...last, nth: last.nth + 1 } : { x, y, nth: 0 };
    const box = page.document.elementFromPoint(x, y)?.closest(".canvas")?.getBoundingClientRect();
    hand = { id, x, y, height: box?.height || 1, now: { x, y } };
    go(at, last.nth, again === true, {}, hand);
  });
  on("pointermove", (event) => {
    over = { x: event.clientX, y: event.clientY };
    if (!hand) return void measure();
    if (event.pointerId !== hand.id) return;
    event.stopPropagation();
    pull(event, hand);
  });
  const up = (event: PointerEvent) => {
    if (event.pointerId !== hand?.id) return;
    event.stopPropagation();
    hand = undefined;
    inTurn(() => {
      beside = undefined;
      shows();
    });
  };
  on("pointerup", up);
  on("pointercancel", up);
  on("keydown", (event) => {
    if (event.isComposing || takesText(event.target)) return;
    const { key, target } = event;
    const presses = key === "Enter" && !(target as Partial<Element> | null)?.closest?.("button");
    if (key !== "Escape" && !presses) return;
    event.preventDefault();
    event.stopPropagation();
    if (presses) finish();
    else cancel();
  });
  inTurn(async () => {
    const is = await begins(what);
    if (typeof is === "string") {
      cancel();
      return what.refuse(is);
    }
    [from, within] = [is.from, is.within];
    shows();
  });
  const to: Drawer["to"] = (at, { nth = 0, ...how }) => go(at, nth, false, how);
  return { placement, to, back, finish, cancel };
}
