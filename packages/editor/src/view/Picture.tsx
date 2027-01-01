import { useSteady } from "@kopfkino/ui";
import {
  type PointerEvent,
  type ReactNode,
  useEffect,
  useRef,
  useState,
  type WheelEvent,
} from "react";
import type { Engine } from "../bridge/engine.ts";
import type { Eye, Level, Look, Name, Outline, Path, Point, What } from "../bridge/messages.ts";
import type { Moving, Touched, Turn } from "../move/hand.ts";
import { handleAt, handlesAt, topOf } from "../move/handles.ts";
import type { Spot } from "../move/plane.ts";
import type { Spins } from "../move/rings.ts";
import type { Met } from "../move/snap.ts";
import { placementName } from "../names.ts";
import type { Marks as MarksOf } from "../plan/Marks.tsx";
import type { Planned } from "../plan/usePlan.ts";
import { aheadOf, type Looks, nearer, pivotOf, placeAt, slid, turned } from "./around.ts";
import type { useBelow } from "./below.ts";
import { Canvas, shapeOf } from "./Canvas.tsx";
import { Overlay } from "./Overlay.tsx";

/** What is the same for every picture of the moment that is on screen. */
export type Shared = {
  engine: Engine | undefined;
  /** Hears why the engine cannot show anything here. */
  refuse: (why: unknown) => void;
  /** Another number whenever the engine is started again. */
  turn: number;
  outline: Outline | undefined;
  /** How big the pictures of the chosen film are. */
  size: [number, number] | undefined;
  look: Look;
  /** From where the plan is seen. */
  plan: Planned;
  /** Looks from somewhere else, seen from where one looks now. Changes nothing in the project. */
  lookAround: (change: Looks["change"], through?: boolean, by?: Look["camera"]) => void;
  /** Finds out what a press meets. It is its turn until it is done. */
  touch: (
    spot: Spot,
    aspect: number,
    how: Presses,
    eye: Eye | undefined,
  ) => { turn: Turn; touched: Promise<Touched | undefined> };
  /** It was only pressed. */
  press: (touched: Touched | undefined, how: Pressed) => void;
  /** Chooses what is in a part of the picture, `covered` also what is behind something. */
  box: (
    box: [number, number, number, number],
    more: boolean,
    covered: boolean,
    eye: Eye | undefined,
  ) => void;
  /** Begins to move what is chosen, when that is what was touched. */
  grab: (touched: Touched, keys: Keys, turn: Turn) => Moving | undefined;
  /** Hears where the mouse is, and says what is seen there. */
  below: ReturnType<typeof useBelow>;
  /** The arrows and squares at what is chosen, when there are any, and where a picture has them. */
  handles: { middle: Point; top: number; all: boolean } | undefined;
  /** What turns and sizes it, and what shows that. It comes later than the page. */
  spins: Spins | undefined;
  rings: Pick<typeof import("../later.ts"), "spinAt" | "spinsAt"> | undefined;
  /** What meets what while a hand moves something. */
  met: Met;
  /** Whether the next press says where something has to be. */
  placing: boolean;
  /** What is chosen, as far as it stands somewhere. */
  all: string[];
  /** The paths to show, which points of them are chosen, and whose handles are seen. */
  paths: [placement: string, Path][];
  points: string[];
  open: string | undefined;
  /** The camera of the shot. */
  filming: string | undefined;
  /** A camera that is not spoken of. */
  quiet: string | undefined;
  /** Begins to turn a camera whose sight a hand holds in the plan. */
  turnSight: (camera: string, at: Point, from: globalThis.PointerEvent) => void;
  /** The lines that help to place things in it. */
  guides: ReactNode;
  /** Whether what is filmed has stripes where all is white. */
  stripes: boolean;
  /** What lies over what is filmed while somebody aims the camera. */
  aiming: ReactNode;
  /** What says what is where in a plan. It comes later than the page. */
  Marks: typeof MarksOf | undefined;
};

type Props = Shared & {
  /** What the engine calls it. */
  id: string;
  /** A hand can do something with what is filmed and with the plan, and with nothing else. */
  what: What | undefined;
  /** How many points it has on every side, compared with the screen. */
  quality: Level;
  /** What lies over all of it right now. */
  over?: ReactNode;
};

/** The keys that are down when a hand comes: Shift for the whole path, Alt for one handle alone. */
export type Keys = { whole: boolean; alone: boolean };

/** `again` is whether the last press was at the same place, not only just now. */
export type Presses = { whole: boolean; again: boolean; pinned: boolean };
/** `more` is for adding to what is chosen, and `twice` whether the last press was just before. */
export type Pressed = { more: boolean; twice: boolean; again: boolean };

/** Two presses so soon after each other are one that counts twice, in milliseconds. */
const TWICE = 400;

/** Nearer than this many points of the screen it is a press and no way, and the same place. */
const PRESS = 4;

/** So near to an arrow it is taken. */
const PRESS_ARROW = 7;

/** The button in the middle, and the one on the right. */
const [MIDDLE, RIGHT] = [1, 2];

/**
 * A hand on the picture. Until the engine says what it touched, only its last place counts. One
 * that looks around does not touch anything.
 */
type Hand = {
  button: number;
  from: Spot;
  at: Spot;
  /** Up to where the way was gone already. */
  gone: Spot;
  /** What it holds while it looks around, when something is there. */
  held?: Point | undefined;
  /** What it turns around then. */
  pivot?: Point;
  up: boolean;
  /** Whether nothing comes from it any more. */
  over: boolean;
  how: Pressed;
  keys: Keys;
  turn?: Turn;
  touched?: Touched | undefined;
  known: boolean;
  does?: Moving | "around" | "box" | "nothing";
  spot: (at: Spot) => Spot;
  aspect: number;
  /** Whether it snaps when it otherwise does not, and the other way round. */
  other: boolean;
};

/** One picture of the moment that is on screen, and what a hand does there. */
export function Picture(props: Props) {
  const { id, what, quality, engine, refuse, outline, look, plan, lookAround, below } = props;
  const { turn, touch, press, grab, placing, paths, points, open, all, Marks, handles } = props;
  const isPlan = what === "above";
  const does: Name = isPlan ? "plan.pan" : "view.look";
  const eye = isPlan ? plan.eye : undefined;
  const sight = isPlan ? plan.sight : what === "filmed" ? look.camera : undefined;
  const hand = useRef<Hand>(undefined);
  /** When and where something was pressed last. */
  const last = useRef({ at: [0, 0] as Spot, when: Number.NEGATIVE_INFINITY, button: 0 });
  /** How far the wheel went that nothing came of yet, until it is known what is below the mouse. */
  const wheeled = useRef({ by: 0, through: false, waits: false });
  const [said, setSaid] = useState<{ spot: Spot; text: string }>();
  const [box, setBox] = useState<[Spot, Spot]>();

  const go = useSteady((is: Hand) => {
    if (is.over || !is.known) return;
    const [right, down] = [is.at[0] - is.gone[0], is.at[1] - is.gone[1]];
    if (!is.does && Math.hypot(right, down) > PRESS) {
      if (is.button !== 0) is.does = "around";
      else {
        const moving = is.touched && is.turn && grab(is.touched, is.keys, is.turn);
        is.does = moving ?? (placing ? "nothing" : "box");
        // Else the plan would go along with what is moved in it.
        if (moving && isPlan) plan.hold();
        // To choose something is no command, and nobody has to wait for it.
        if (!moving) is.turn?.done();
      }
    }
    const spot = is.spot(is.at);
    if (is.does === "around") {
      const from = is.spot(is.gone);
      is.gone = is.at;
      const { held, keys } = is;
      if (!isPlan) {
        lookAround(
          (at, limits, late) => {
            if (is.button === RIGHT && !keys.whole) {
              // It stays the same one until the hand lets go.
              if (late) is.pivot ??= at.middle;
              if (held) is.pivot ??= pivotOf(at.eye, held, limits);
              return turned(at, right, down, is.pivot ?? at.middle, limits);
            }
            const deep = late ? undefined : held && aheadOf(at.eye, held);
            const by = late ?? sight;
            return by ? slid(at, by, [from, spot], deep, limits) : at;
          },
          keys.alone,
          sight,
        );
      } else if (is.button === RIGHT && plan.plan?.tilt) plan.around(right, down);
      else plan.draw(from, spot);
    } else if (is.does === "box") setBox([is.spot(is.from), spot]);
    else if (typeof is.does === "object") {
      is.does.to(spot, is.other);
      setSaid({ spot, text: is.does.says });
    }
    if (!is.up) return;
    leave(is);
    if (typeof is.does === "object") return is.does.commit();
    if (is.does === "box") {
      props.box([...is.spot(is.from), ...spot], is.how.more, is.keys.alone, eye);
    } else if (!is.does && is.button === 0) press(is.touched, is.how);
    // One that did not look around takes what is there, also when it is pinned.
    else if (!is.does && is.button === RIGHT && !placing) {
      const how = { whole: true, again: is.how.again, pinned: true };
      const { turn, touched } = touch(spot, is.aspect, how, eye);
      touched.then((touched) => press(touched, is.how)).finally(turn.done);
    }
    is.turn?.done();
  });
  const leave = (is: Hand) => {
    is.over = true;
    if (hand.current === is) hand.current = undefined;
    setSaid(undefined);
    setBox(undefined);
    // Nobody asked what is below the mouse as long as the hand was there.
    below.hold(false);
  };
  const down = (event: PointerEvent) => {
    const box = event.currentTarget.querySelector("canvas")?.getBoundingClientRect();
    const { button } = event;
    if (!sight || button > RIGHT || (hand.current && !hand.current.up) || !box) return;
    // Then the hand may leave the picture.
    event.currentTarget.setPointerCapture(event.pointerId);
    const at: Spot = [event.clientX, event.clientY];
    const more = event.ctrlKey || event.metaKey;
    const spot = ([x, y]: Spot): Spot => [(x - box.x) / box.width, (y - box.y) / box.height];
    const keys = { whole: event.shiftKey, alone: event.altKey };
    const handle = handleAt(arrows, spot(at), box.width / box.height, PRESS_ARROW / box.height);
    // A small square is on an arrow, and a ring goes behind one.
    const its = props.rings?.spinAt(
      spins,
      spot(at),
      box.width / box.height,
      PRESS_ARROW / box.height,
    );
    const spin = its?.is === "size" || !handle ? its : undefined;
    const before = last.current;
    const isNear = Math.hypot(at[0] - before.at[0], at[1] - before.at[1]) <= PRESS;
    const again = isNear && button === before.button;
    const twice = again && event.timeStamp - before.when < TWICE;
    // Where it is said to be the same place, that does not go along with the hand.
    last.current = { at: again ? before.at : at, when: event.timeStamp, button };
    const how = { more, twice, again };
    const aspect = box.width / box.height;
    const now = { button, from: at, at, gone: at, up: false, over: false, known: button !== 0 };
    const is: Hand = { ...now, how, keys, spot, aspect, other: more };
    hand.current = is;
    if (button !== 0 && !isPlan) {
      const holds = below.there({ spot: spot(at), aspect, isPlan });
      if (holds instanceof Promise) {
        is.known = false;
        holds.then((hit) => {
          Object.assign(is, { held: hit?.at, known: true });
          go(is);
        });
      } else is.held = holds?.at;
    }
    below.hold(true);
    if (button !== 0) return;
    const presses = { whole: keys.whole, again, pinned: false };
    const { turn, touched } = touch(spot(at), aspect, presses, eye);
    is.turn = turn;
    const all = base && {
      handle: handle && !spin ? { is: handle, at: base } : undefined,
      spin: spin && props.spins && { ...props.spins, is: spin, at: base, height: box.height },
    };
    const known = (touched?: Touched) => {
      Object.assign(is, { touched: touched && { ...touched, ...all }, known: true });
      go(is);
    };
    touched.then(known, () => known());
  };
  const over = ({ currentTarget, clientX, clientY }: PointerEvent) => {
    const box = currentTarget.querySelector("canvas")?.getBoundingClientRect();
    if (!box?.height) return;
    const spot: Spot = [(clientX - box.x) / box.width, (clientY - box.y) / box.height];
    const isIn = spot.every((x) => x >= 0 && x <= 1);
    below.over(isIn && sight ? { spot, aspect: box.width / box.height, isPlan } : undefined);
  };
  const move = (up: boolean) => (event: PointerEvent) => {
    over(event);
    const is = hand.current;
    if (!is || is.up) return;
    const other = event.ctrlKey || event.metaKey;
    Object.assign(is, { at: [event.clientX, event.clientY], up, other });
    go(is);
  };
  /** As if it had never touched anything. */
  const cancel = () => {
    const is = hand.current;
    if (!is) return;
    leave(is);
    if (typeof is.does === "object") is.does.cancel();
    else is.turn?.done();
  };
  const letGo = useRef(cancel);
  useEffect(() => {
    const pressed = (event: KeyboardEvent) => {
      if (event.key !== "Escape" || !hand.current || hand.current.does === "around") return;
      letGo.current();
      // That was all it was for.
      event.preventDefault();
    };
    // Before the page hears of it, which then sees that no hand is there.
    window.addEventListener("keydown", pressed, true);
    return () => window.removeEventListener("keydown", pressed, true);
  }, []);

  // biome-ignore lint/correctness/useExhaustiveDependencies: then the hand is on something else
  useEffect(() => () => letGo.current(), [turn, what]);

  const size = shapeOf(props.size);
  const { all: every = false, middle, top = 0 } = (!placing && handles) || {};
  const base = middle && (every ? middle : topOf(sight ?? undefined, middle, top));
  const arrows = base ? handlesAt(sight ?? undefined, base, every) : [];
  const { rings, spins: its } = props;
  const spins =
    base && its && rings ? rings.spinsAt(sight ?? undefined, base, its.axes, every, its.sizes) : [];
  // In a plan everything has its name already.
  const nameOf = (id: string) => (outline && !isPlan ? placementName(outline, id) : "");
  const boxes = look.leftOut.flatMap(({ placement, box }) =>
    box && outline && !isPlan ? [{ id: placement, name: nameOf(placement), p: box }] : [],
  );
  const { cut = Number.POSITIVE_INFINITY } = isPlan ? plan : {};
  const marks = look.overlays.flatMap((is) =>
    is.p[1] <= cut ? [{ ...is, name: nameOf(is.placement) }] : [],
  );
  const ways = paths.map(([id, path]) => {
    const now = look.where[id];
    return { id, name: nameOf(id), path, now: now && "middle" in now ? now.middle : undefined };
  });
  const lines = sight && (
    <Overlay
      sight={sight}
      size={size}
      isPlan={isPlan}
      paths={ways}
      boxes={boxes}
      marks={marks}
      all={all}
      box={box}
      handles={arrows}
      spins={spins}
      met={props.met}
      chosen={points}
      open={open}
      hand={said}
    />
  );
  const wheel = ({ deltaY, altKey, currentTarget, clientX, clientY }: WheelEvent) => {
    const box = currentTarget.querySelector("canvas")?.getBoundingClientRect();
    if (!sight || !box?.height) return;
    const at: Spot = [(clientX - box.x) / box.width, (clientY - box.y) / box.height];
    if (isPlan) return plan.wheel(deltaY, at);
    wheeled.current.by += deltaY;
    wheeled.current.through = altKey;
    if (wheeled.current.waits) return;
    const goTo = (under?: Point) => {
      const { by, through } = wheeled.current;
      wheeled.current = { by: 0, through, waits: false };
      lookAround(
        (from, limits, late) => {
          // What is there now and not what was there when the page was drawn.
          const place = () => placeAt({ ...(late ?? sight), p: from.eye.p }, at, from.far);
          const to = late ? place() : (under ?? place());
          return nearer(from, by, to, limits);
        },
        through,
        sight,
      );
    };
    const under = below.toward({ spot: at, aspect: box.width / box.height, isPlan });
    if (under instanceof Promise) {
      wheeled.current.waits = true;
      under.then((hit) => goTo(hit?.at));
    } else goTo(under?.at);
  };
  return (
    // biome-ignore lint/a11y/noStaticElementInteractions: lists do the same for the keyboard
    <div
      data-do={does}
      style={{ touchAction: "none", cursor: sight && placing ? "crosshair" : undefined }}
      onPointerDown={down}
      // The browser would begin to scroll with the one, and show its menu with the other.
      onMouseDown={(event) => event.button === MIDDLE && event.preventDefault()}
      onContextMenu={(event) => event.preventDefault()}
      onPointerMove={move(false)}
      onPointerUp={move(true)}
      onPointerCancel={cancel}
      onPointerLeave={() => below.over(undefined)}
      onWheel={wheel}
    >
      <Canvas
        {...{ id, engine, what, quality, refuse }}
        from={eye}
        stripes={what === "filmed" && props.stripes}
        covered={Boolean(props.over)}
        shape={props.size}
      >
        {isPlan && Marks && (
          <Marks
            {...{ id, engine, outline, plan, size, all }}
            filming={props.filming}
            quiet={props.quiet}
            turnSight={props.turnSight}
          />
        )}
        {lines}
        {what === "filmed" && sight && props.guides}
        {what === "filmed" && sight && props.aiming}
        {props.over}
      </Canvas>
    </div>
  );
}
