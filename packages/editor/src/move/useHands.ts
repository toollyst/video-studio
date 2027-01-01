import { useSteady } from "@kopfkino/ui";
import { type RefObject, useLayoutEffect, useRef, useState } from "react";
import type { Hands } from "../aim/gesture.ts";
import type { Drag } from "../bridge/drag.ts";
import type { Engine } from "../bridge/engine.ts";
import { newId } from "../bridge/id.ts";
import type {
  Answers,
  Args,
  Command,
  Done,
  Eye,
  FilmLook,
  Held,
  Look,
  Name,
  Outline,
  Path,
  Point,
} from "../bridge/messages.ts";
import type { Given } from "../does.ts";
import { byId, chosenIn, hasSize, insideOf, placementsOf } from "../names.ts";
import type { Cells } from "../values/cells.ts";
import type { Keys, Pressed, Presses } from "../view/Picture.tsx";
import type { useSettings } from "../view/useSettings.ts";
import { leading, together } from "./command.ts";
import type { Drawn } from "./draw.ts";
import { wayInside } from "./frame.ts";
import { hold, type Moment, type Moving, pull, type Touched, type Turn, touch } from "./hand.ts";
import type { Chosen } from "./layer.ts";
import { bending, choosing, heldOf, type OnPath } from "./path.ts";
import type { Spot } from "./plane.ts";
import type { Spins } from "./rings.ts";
import type { Going, Met } from "./snap.ts";

/** Nothing meets anything. Always the same, so that nothing is drawn anew for it. */
const NO_MET: Met = [];
/** What was turned by hand and looks somewhere instead, and why that did not show. */
export type ByHand = { why: string; args: Args["placement.turnBy"]; shot: string | undefined };

/** What is on the page, which a hand on the picture has to know, and what it can do there. */
type Needs = {
  running: RefObject<Engine | undefined>;
  outline: Outline | undefined;
  look: Look | FilmLook;
  size: [number, number] | undefined;
  playing: boolean;
  drawing: Drawn | undefined;
  later: typeof import("../later.ts") | undefined;
  /** The camera that the picture is seen by. */
  through: string | undefined;
  layer: Chosen | undefined;
  looks: ReturnType<typeof useSettings>;
  /** What is chosen anywhere, and of that what is in the scene on screen. */
  every: Outline["placements"];
  picked: Outline["placements"];
  paths: Record<string, Path>;
  /** What is chosen of a path in any scene, and of one that is seen the point with handles. */
  on: OnPath | undefined;
  seenOn: OnPath | undefined;
  bent: string | undefined;
  /** What the next press on the picture puts there. */
  here: string[] | undefined;
  setHere: (here: undefined) => void;
  setPoints: React.Dispatch<React.SetStateAction<OnPath | undefined>>;
  itsAngles: Answers["placement.turning"] | undefined;
  /** What the last command changed that made something once more. */
  changed: RefObject<Done["changed"]>;
  /** The time of the scene that is on screen, when nothing plays. */
  t: number | undefined;
  moment: (n: number, plan?: Eye) => Moment | undefined;
  atOnce: () => number;
  standStill: (is: Moment) => void;
  newTurn: () => ReturnType<Cells["turn"]>;
  startDrag: (name: string, seenShot?: string, turn?: Turn) => Drag;
  run: (command: Command, inTurn?: boolean) => Promise<boolean>;
  command: (name: Name, args: Given) => Promise<boolean>;
  idle: () => Promise<void>;
  refuse: (why: unknown) => void;
  choose: (id: string, more?: boolean) => void;
  chooseAll: (ids: string[]) => void;
  setByHand: (is: ByHand) => void;
  /** Goes into something that is made of others. */
  enter: (placement: string) => void;
};

/** What a hand does with the picture: it takes hold of things, moves, turns and copies them. */
export function useHands(needs: Needs) {
  const { running, outline, look, playing, drawing, later, through, layer, looks } = needs;
  const { every, picked, paths, on, seenOn, bent, here, setHere, setPoints, itsAngles } = needs;
  const { changed, moment, atOnce, standStill, newTurn, startDrag } = needs;
  const { run, command, idle, refuse, choose, chooseAll, setByHand, enter } = needs;
  const { precise, asOne, snapping } = looks;
  /** What was made once more last, and of what. */
  const copied = useRef<{ from: string[]; made: string[] } | undefined>(undefined);
  /** What is being made once more right now. */
  const copying = useRef(Promise.resolve<string[] | undefined>(undefined));
  /** What meets what while a hand moves something. */
  const [met, setMet] = useState(NO_MET);
  const newest = useRef({ picked, on, bent, snaps: snapping.on });
  /** What the last press on the picture took. */
  const taken = useRef<string>(undefined);
  /** What was in front of that then, and itself. */
  const over = useRef("");
  useLayoutEffect(() => {
    newest.current = { picked, on, bent, snaps: snapping.on };
  });

  /** Where the arrows are: at the chosen point of a path, or else at the first chosen thing. */
  function arrowsAt() {
    if (playing || drawing) return undefined;
    const [point] = seenOn?.points ?? [];
    const row = paths[seenOn?.placement ?? ""]?.points.find(({ id }) => id === point);
    // A point of a path has nothing above it.
    if (row) return { middle: row.middle, top: row.middle[1], all: precise };
    const [first, ...more] = every.flatMap(({ id }) => {
      const now = look.where[id];
      return now && "middle" in now ? [now] : [];
    });
    if (!first) return undefined;
    const many = more.length + 1;
    const sum = (i: 0 | 1 | 2) => more.reduce((sum, one) => sum + one.middle[i], first.middle[i]);
    const middle: Point = [sum(0) / many, sum(1) / many, sum(2) / many];
    const top = more.reduce((top, one) => Math.max(top, one.top), first.top);
    return { middle, top, all: precise };
  }

  /** What the rings at what is chosen turn, when they are not at a point of a path. */
  function spinsAt(arrows: ReturnType<typeof arrowsAt>): Spins | undefined {
    if (!arrows || (seenOn?.points.length ?? 0) > 0) return undefined;
    const only = itsAngles && "axes" in itsAngles ? itsAngles : undefined;
    // Around its own axes, which are not known yet.
    if (every.length === 1 && !only) return undefined;
    return {
      ...{ axes: only?.axes, angles: only?.e, why: only?.why ?? undefined },
      sizes: every.some(({ entity }) => hasSize(byId(outline?.entities ?? [], entity))),
      about: every.length > 1 && asOne ? arrows.middle : undefined,
    };
  }

  function touchAt(spot: Spot, aspect: number, { again, ...how }: Presses, eye?: Eye) {
    const [turn, now, engine] = [newTurn(), moment(atOnce(), eye), running.current];
    const touched = turn.before.then(() => {
      // Neither may be what it was when the hand came: something can still have been on its way.
      const chosen = () => {
        const ids = newest.current.picked.map(({ id }) => id);
        return placementsOf(engine?.watch("project.outline").value, ids);
      };
      const its = () => newest.current.bent;
      const isHere = here !== undefined;
      const as = { ...how, again: again ? taken.current : undefined };
      return engine && now && touch(engine, now, chosen, spot, aspect, isHere, its, as, layer);
    });
    return { turn, touched };
  }

  /** A hand that takes hold of the camera which is on screen. */
  const aim: Hands = {
    now: useSteady(() => moment(atOnce())),
    begin: useSteady(() => {
      const [now, engine] = [moment(atOnce()), running.current];
      if (!now || !engine || !through) return undefined;
      if (placementsOf(outline, [through])[0]?.pinned) {
        refuse("It is pinned");
        return undefined;
      }
      standStill(now);
      return { camera: through, now, engine, turn: newTurn() };
    }),
    drag: useSteady((shot, turn) => startDrag("camera.aim", shot, turn)),
    ask: useSteady((why, { camera, now: { when, shot } }) => {
      const ids = { take: newId("tk"), layer: newId("ly"), point: newId("pt"), start: newId("pt") };
      choose(camera);
      const args = { placement: camera, ...when, by: 0, axis: "y" as const, byHand: true, ...ids };
      setByHand({ why, args, shot });
    }),
  };

  /** Sends how far something goes with a hand, which can be exactly to something. */
  function goingWith(
    touched: Touched,
    started: Drag,
    { by, args, only, ids, from }: Going,
  ): Pick<Moving, "to" | "commit" | "cancel"> {
    let went = false;
    let over = false;
    const end = (how: () => Promise<void>) => () => {
      return how().finally(() => {
        over = true;
        setMet(NO_MET);
      });
    };
    return {
      to: (spot, other) => {
        const way = by(spot);
        if (!way) return;
        const snaps = snapping.on !== other;
        started.update(async () => {
          let is = way;
          if (snaps && later) {
            const isBody = !touched.handle;
            const what = { ids, from, way, spot, only, isBody };
            const said = await later.snapped(running.current, touched, snapping, what);
            is = said.way;
            if (!over) setMet(said.met);
          } else setMet(NO_MET);
          went = is.some((x) => x !== 0);
          return args(is);
        });
      },
      commit: end(() => started.commit(() => went)),
      cancel: end(started.cancel),
    };
  }

  /** Begins to move what is chosen, when that is the first thing that was touched. */
  function grab(touched: Touched, { whole, alone }: Keys, turn: Turn): Moving | undefined {
    const { spin, moment } = touched;
    if (spin && later) {
      const { is, why } = spin;
      const nothing = async () => turn.done();
      const [one] = touched.placements;
      if (is.is === "turn" && why && one && !whole) {
        const ids = {
          take: newId("tk"),
          layer: newId("ly"),
          point: newId("pt"),
          start: newId("pt"),
        };
        const args = { placement: one.id, ...moment.when, by: 0, axis: is.name, byHand: true };
        const commit = async () => {
          turn.done();
          setByHand({ why, args: { ...args, ...ids }, shot: moment.shot });
        };
        return { says: why, to: () => {}, commit, cancel: nothing };
      }
      standStill(moment);
      const start = () => startDrag("batch", moment.shot, turn);
      const moving = later.spinning(
        { ...touched, spin },
        { whole, alone },
        start,
        () => newest.current.snaps,
      );
      return moving ?? { says: "", to: () => {}, commit: nothing, cancel: nothing };
    }
    const held = touched.handle ? pointOf(touched) : heldOf(touched);
    if (held) {
      const id = newId("pt");
      const path = touched.paths?.[held.placement];
      const { name, args, says } = bending(held, path, newest.current.on, id, alone);
      const { at } = held;
      const foot = touched.foot && ([at[0], touched.foot[1], at[2]] as const);
      const { drag, only } = pull(touched, at, foot && [...foot]);
      standStill(touched.moment);
      const started = startDrag(name, touched.moment.shot, turn);
      const is = touched.where[touched.placements.findIndex(({ id }) => id === held.placement)];
      let last = false;
      const goes = goingWith(touched, started, {
        ...{ ids: [], from: at, by: drag, only },
        args: (way) => {
          last = way.some((x) => x !== 0);
          return args(wayInside(is && "in" in is ? is.in : null, way) ?? [0, 0, 0]);
        },
      });
      const commit = async () => {
        await goes.commit();
        if (last && held.is === "line") setPoints({ placement: held.placement, points: [id] });
      };
      return { ...goes, says, commit };
    }
    const { first, handle } = touched;
    const at = touched.placements.findIndex(({ id }) => id === first?.placement);
    const one = touched.placements[handle ? 0 : at];
    const place = handle?.at ?? first?.at;
    if (!place || !one) return undefined;
    // Then these stay where they are, and new ones go.
    const isWhole = whole || alone;
    const { goes, stays, by, only } = hold(touched, isWhole ? "whole" : "drag", place);
    const tell = () => stays[0] !== undefined && refuse(`Not everything moves: ${stays[0]}`);
    tell();
    if (goes.length === 0) {
      const nothing = async () => turn.done();
      return { says: "", to: () => {}, commit: nothing, cancel: nothing };
    }
    standStill(touched.moment);
    const stands =
      "still" in look && look.still
        ? " · time stands still here, so it is one and the same moment"
        : "";
    const says = one.moves ? `Here at ${touched.moment.says}${stands}` : "Stands here all the time";
    const started = startDrag(alone ? "placement.duplicate" : "batch", moment.shot, turn);
    const ids = goes.map(({ args }) => args.placement);
    const is = touched.where[touched.placements.findIndex(({ id }) => id === ids[0])];
    const from = is && "p" in is ? is.p : place;
    const its = { placements: ids, ...moment.when, seed: newId("sd") };
    const args = (way: Point) =>
      alone ? { ...its, by: way } : together(whole ? "Move the whole path" : "Move", goes, way);
    const goesOn = goingWith(touched, started, { ids, from, by, only, args });
    return {
      ...goesOn,
      says: alone ? "Once more, here" : whole ? "Moves the whole path" : says,
      commit: async () => {
        changed.current = [];
        await goesOn.commit();
        if (alone) chooseNew(ids);
        tell();
      },
    };
  }

  /** Chooses what there is once more now. `from` is what it is a copy of. */
  function chooseNew(from: string[] | undefined) {
    const rows = changed.current.flatMap((one) =>
      one.list === "placements" && one.row ? [one.row] : [],
    );
    const is = new Set(rows.map(({ id }) => id));
    // What goes along with another new one is only a part of that.
    const isPart = ({ parent }: (typeof rows)[number]) => parent && is.has(parent.placement);
    const made = [...new Set(rows.flatMap((row) => (isPart(row) ? [] : [row.id])))];
    if (made.length === 0) return;
    copied.current = from && { from, made };
    chooseAll(made);
  }

  /** Where the middle of some of these is now. Nothing when nobody knows it of each. */
  async function middleOf(placements: string[]): Promise<Point | undefined> {
    const said = await running.current?.ask("where", { placements, t: needs.t ?? 0 });
    if (!said || !("all" in said)) return undefined;
    const all = said.all.flatMap((is) => ("p" in is ? [is.p] : []));
    if (all.length < placements.length || all.length === 0) return undefined;
    const sum = (i: 0 | 1 | 2) => all.reduce((sum, p) => sum + p[i], 0) / all.length;
    return [sum(0), sum(1), sum(2)];
  }

  /**
   * Puts these there once more. While what this made last is still chosen, it goes as far again
   * as that is away by now.
   */
  function duplicate(given: Partial<Args["placement.duplicate"]>) {
    // Whoever presses again before it is there means the one that comes.
    const next = copying.current.then((made) => copyOf(given, made));
    const made = next.then((done) => (done ? copied.current?.made : undefined));
    copying.current = made;
    made.then(() => {
      if (copying.current === made) copying.current = Promise.resolve(undefined);
    });
    return next;
  }
  async function copyOf(given: Partial<Args["placement.duplicate"]>, made: string[] | undefined) {
    const those = made ?? leading(picked, (id) => parentOf(id)).map(({ id }) => id);
    const placements = given.placements ?? those;
    const last = copied.current;
    const same = last && String([...last.made].sort()) === String([...placements].sort());
    let by = given.by;
    if (same && !by && (given.times ?? 1) === 1) {
      await idle();
      const [was, is] = await Promise.all([middleOf(last.from), middleOf(last.made)]);
      if (was && is) by = was.map((x, i) => Math.round(((is[i] ?? 0) - x) * 1e6) / 1e6) as Point;
    }
    const seed = given.seed ?? newId("sd");
    const done = await command("placement.duplicate", { ...given, placements, by, seed });
    if (done) chooseNew((given.times ?? 1) === 1 ? placements : undefined);
    return done;
  }
  const parentOf = (id: string) => outline && byId(outline.placements, id)?.parent?.placement;

  const isGroup = (id: string) => insideOf(chosenIn(outline, id).entity) !== undefined;

  /** The chosen point of a path, when the arrows are at that. */
  function pointOf({ handle }: Touched): Held | undefined {
    const { on } = newest.current;
    const [id] = on?.points ?? [];
    if (!handle || !on || !id) return undefined;
    return { is: "point", placement: on.placement, points: [id], at: handle.at };
  }

  /** Something was pressed: it is chosen, or this is where what is chosen has to be now. */
  function pressAt(touched: Touched | undefined, { more, twice, again }: Pressed) {
    // Who only presses an arrow means nothing by that.
    if (!touched || touched.handle || touched.spin) return;
    if (!here) {
      const held = heldOf(touched);
      if (held?.is === "point") return setPoints((on) => choosing(on, held, more));
      if (held?.is === "line" && twice) {
        const { placement, after, u } = held;
        const id = newId("pt");
        // Nobody waits for it here, because it waits until this turn is over.
        run({ name: "motion.insertPoint", args: { placement, after, u, point: id } }).then(
          (done) => done && setPoints({ placement, points: [id] }),
        );
      }
      // One press on a line could be the first of two, and must not choose something else.
      if (held) return;
      // The first of two already chose something. Both together go into what is made of others.
      const [first] = touched.hits;
      if (twice && first && !more && isGroup(first.placement)) return enter(first.placement);
      if (twice) return;
      const ids = [...new Set(touched.hits.map(({ placement }) => placement))];
      // Another press at the same place takes what is behind, and after the last the first. When
      // something else is in front by now it is a first press again.
      const { current: last } = taken;
      const before = again && !more && last ? ids.indexOf(last) : -1;
      const isSame = ids.slice(0, before + 1).join() === over.current;
      const id = ids[((isSame ? before : -1) + 1) % ids.length];
      over.current = ids.slice(0, id ? ids.indexOf(id) + 1 : 0).join();
      taken.current = id;
      if (id || !more) choose(id ?? "", more);
      return;
    }
    setHere(undefined);
    putHere(touched);
  }

  /** What is chosen has to be where this was touched. */
  async function putHere(touched: Touched) {
    const [first] = touched.where;
    if (!first || "refused" in first) return refuse(first?.refused.say ?? "it is not there");
    const { goes, by } = hold(touched, "here", touched.foot ?? first.p);
    const way = (await wayOnto(touched, first.p)) ?? by(touched.spot);
    const name = `Be here at ${touched.moment.says}`;
    if (!way) return refuse("It is behind the camera, so nothing says how far away it has to be");
    run({ name: "batch", args: together(name, goes, way), seenShot: touched.moment.shot });
  }

  /**
   * How far the first of these goes to stand on what is seen there. Nothing when nothing is, and
   * for what has no body and floats anyway.
   */
  async function wayOnto({ moment, sight, spot, placements }: Touched, from: Point) {
    const [first] = placements;
    const stands = first && hasSize(chosenIn(outline, first.id).entity);
    if (!stands) return undefined;
    const aspect = Math.hypot(...sight.right) / Math.hypot(...sight.up);
    const ask = { ...moment.ask, placement: first.id, point: spot, aspect };
    const said = await running.current?.ask("view.step", ask);
    // Those that go along with it are no place for it.
    if (!said || "refused" in said || !said.on) return undefined;
    if (placements.some(({ id }) => id === said.on)) return undefined;
    return said.at.map((x, i) => Math.round((x - (from[i] ?? 0)) * 1e6) / 1e6) as Point;
  }

  const arrows = arrowsAt();
  return {
    ...{ arrows, spins: spinsAt(arrows), met, aim },
    ...{ touch: touchAt, press: pressAt, grab, duplicate, chooseNew },
  };
}
