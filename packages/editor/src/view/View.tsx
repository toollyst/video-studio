import { Choice, useSteady } from "@kopfkino/ui";
import {
  type PointerEvent,
  type ReactNode,
  useEffect,
  useRef,
  useState,
  useSyncExternalStore,
} from "react";
import type { Engine } from "../bridge/engine.ts";
import type { Answers, Args, Look, Outline, Path } from "../bridge/messages.ts";
import { Do } from "../Do.tsx";
import type { Moving, Touched, Turn } from "../move/hand.ts";
import type { Spot } from "../move/plane.ts";
import { numbered, placementName, quietCamera } from "../names.ts";
import { Panel } from "../Panel.tsx";
import type { Seen, Show } from "../seen.ts";
import { useValue } from "../use.ts";
import { type Around, nearer, turned } from "./around.ts";
import { type Place, useBelow } from "./below.ts";
import { shapeOf } from "./Canvas.tsx";
import { Overlay } from "./Overlay.tsx";

export type Quality = Args["view.quality"]["quality"];

type Props = {
  /** The picture itself, with this over it. */
  canvas: (over: ReactNode) => ReactNode;
  /** Whether it shows what is filmed. In anything else nobody can look around or press yet. */
  filmed: boolean;
  /** Another number whenever the engine is started again. */
  turn: number;
  quality: Quality;
  setQuality: (quality: Quality) => void;
  outline: Outline | undefined;
  /** How big the pictures of the chosen film are. */
  size: [number, number] | undefined;
  seen: Seen;
  look: Look;
  show: (show: Show) => void;
  /** Looks from somewhere else, seen from where one looks now. Changes nothing in the project. */
  lookAround: (change: (from: Around) => Around) => void;
  /** Whether one does right now. */
  free: boolean;
  /** Finds out what a press meets. It is its turn until it is done. */
  touch: (
    spot: Spot,
    aspect: number,
    whole: boolean,
  ) => { turn: Turn; touched: Promise<Touched | undefined> };
  /** It was only pressed, or twice in a row. `more` is for adding to what is chosen. */
  press: (touched: Touched | undefined, more: boolean, twice: boolean) => void;
  /** Begins to move what is chosen, when that is what was touched. */
  grab: (touched: Touched, keys: Keys, turn: Turn) => Moving | undefined;
  /** What is seen there now, or nothing while that is another thing in every picture. */
  pick: (at: Place) => Promise<Answers["view.pick"]> | undefined;
  /** Whether the next press says where something has to be. */
  placing: boolean;
  engine: Engine | undefined;
  /** The paths to show, which points of them are chosen, and whose handles are seen. */
  paths: Path[];
  points: string[];
  open: string | undefined;
};

/** The keys that are down when a hand comes: Shift for the whole path, Alt for one handle alone. */
export type Keys = { whole: boolean; alone: boolean };

/** Two presses so soon after each other are one that counts twice, in milliseconds. */
const TWICE = 400;

/** Nearer than this many points of the screen it is a press and no way. */
const PRESS = 3;

/** A hand on the picture. Until the engine says what it touched, only its last place counts. */
type Hand = {
  at: Spot;
  /** Up to where the way was gone already. */
  gone: Spot;
  up: boolean;
  /** Whether nothing comes from it any more. */
  over: boolean;
  more: boolean;
  twice: boolean;
  keys: Keys;
  turn: Turn;
  touched?: Touched | undefined;
  known: boolean;
  does?: Moving | "around";
  spot: (at: Spot) => Spot;
};

/** What is filmed, as big as it fits, and what to look at. It is there in every room. */
export function View(props: Props) {
  const { canvas, filmed, turn, quality, setQuality, outline, seen, look, show, free } = props;
  const { touch, press, grab, placing, paths, points, open, engine } = props;
  const lookAround: Props["lookAround"] = (change) => filmed && props.lookAround(change);
  const hand = useRef<Hand>(undefined);
  /** When and where something was pressed last. */
  const last = useRef<{ at: Spot; when: number }>({ at: [0, 0], when: Number.NEGATIVE_INFINITY });
  const [said, setSaid] = useState<{ spot: Spot; text: string }>();
  const { film, films, scene, cameras, camera } = seen;
  const below = useBelow((at) => (filmed && !hand.current ? props.pick(at) : undefined));
  // biome-ignore lint/correctness/useExhaustiveDependencies: then something else is there
  useEffect(() => void below.again(), [look, filmed]);

  const go = useSteady((is: Hand) => {
    if (is.over || !is.known) return;
    const [right, down] = [is.at[0] - is.gone[0], is.at[1] - is.gone[1]];
    if (!is.does && Math.hypot(right, down) > PRESS) {
      is.does = (is.touched && grab(is.touched, is.keys, is.turn)) ?? "around";
      // Looking around is no command, and nobody has to wait for it.
      if (is.does === "around") is.turn.done();
    }
    if (is.does === "around") {
      is.gone = is.at;
      lookAround((from) => turned(from, right, down));
    } else if (is.does) {
      const spot = is.spot(is.at);
      is.does.to(spot);
      setSaid({ spot, text: is.does.says });
    }
    if (!is.up) return;
    leave(is);
    if (typeof is.does === "object") is.does.commit();
    else {
      if (!is.does) press(is.touched, is.more, is.twice);
      is.turn.done();
    }
  });
  const leave = (is: Hand) => {
    is.over = true;
    if (hand.current === is) hand.current = undefined;
    setSaid(undefined);
  };
  const down = (event: PointerEvent) => {
    const box = event.currentTarget.querySelector("canvas")?.getBoundingClientRect();
    if (!filmed || event.button !== 0 || (hand.current && !hand.current.up) || !box) return;
    // Then the hand may leave the picture.
    event.currentTarget.setPointerCapture(event.pointerId);
    const at: Spot = [event.clientX, event.clientY];
    const more = event.ctrlKey || event.metaKey;
    const spot = ([x, y]: Spot): Spot => [(x - box.x) / box.width, (y - box.y) / box.height];
    const keys = { whole: event.shiftKey, alone: event.altKey };
    const { turn, touched } = touch(spot(at), box.width / box.height, keys.whole);
    const now = { at, gone: at, up: false, over: false, known: false };
    const before = last.current;
    const near = Math.hypot(at[0] - before.at[0], at[1] - before.at[1]) <= PRESS;
    const twice = near && event.timeStamp - before.when < TWICE;
    last.current = { at, when: event.timeStamp };
    const is: Hand = { ...now, more, twice, keys, turn, spot };
    hand.current = is;
    const known = (touched?: Touched) => {
      Object.assign(is, { touched, known: true });
      go(is);
    };
    touched.then(known, () => known());
  };
  const over = ({ currentTarget, clientX, clientY }: PointerEvent) => {
    const box = currentTarget.querySelector("canvas")?.getBoundingClientRect();
    if (!box?.height) return;
    const spot: Spot = [(clientX - box.x) / box.width, (clientY - box.y) / box.height];
    const isIn = spot.every((x) => x >= 0 && x <= 1);
    below.over(isIn ? { spot, aspect: box.width / box.height } : undefined);
  };
  const move = (up: boolean) => (event: PointerEvent) => {
    over(event);
    const is = hand.current;
    if (!is || is.up) return;
    Object.assign(is, { at: [event.clientX, event.clientY], up });
    go(is);
  };
  /** As if it had never touched anything. */
  const cancel = () => {
    const is = hand.current;
    if (!is) return;
    leave(is);
    if (typeof is.does === "object") is.does.cancel();
    else is.turn.done();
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
  useEffect(() => () => letGo.current(), [turn, filmed]);

  const size = shapeOf(props.size);
  const boxes = look.leftOut.flatMap(({ placement, box }) =>
    box && outline ? [{ id: placement, name: placementName(outline, placement), p: box }] : [],
  );
  const marks = look.overlays.map((is) => ({
    ...is,
    name: outline ? placementName(outline, is.placement) : "",
  }));
  const lines = filmed && (
    <Overlay
      sight={look.camera}
      size={size}
      paths={paths}
      boxes={boxes}
      marks={marks}
      chosen={points}
      open={open}
      hand={said}
    />
  );
  const cursor = placing ? "crosshair" : "grab";
  return (
    <Panel is="view" label="Picture">
      <div
        data-do="view.look"
        style={{ touchAction: "none", cursor: filmed ? cursor : undefined }}
        onPointerDown={down}
        onPointerMove={move(false)}
        onPointerUp={move(true)}
        onPointerCancel={cancel}
        onPointerLeave={() => below.over(undefined)}
        onWheel={({ deltaY }) => lookAround((from) => nearer(from, deltaY))}
      >
        {canvas(lines)}
      </div>
      <footer>
        <Choice
          label="Quality"
          does="view.quality"
          value={quality}
          options={[
            ["full", "Full"],
            ["half", "Half"],
            ["quarter", "Quarter"],
          ]}
          choose={(quality) => setQuality(quality as Quality)}
        />{" "}
        {outline && (film || scene) && (
          <Choice
            label="Show"
            does="view.scene"
            value={film?.id ?? scene?.id ?? ""}
            options={[
              ...films.map(({ id, name }): [string, string] => [id, name]),
              ...outline.scenes.map(({ id, number, name }): [string, string] => [
                id,
                `${number} ${name}`,
              ]),
            ]}
            choose={(id) => show({ show: id, camera: "" })}
          />
        )}{" "}
        {outline && scene && camera && !quietCamera(outline, scene.id) && (
          <Choice
            label="Camera"
            does="view.camera"
            value={free ? "" : camera.id}
            options={[
              ...(free ? [["", "None"] as [string, string]] : []),
              ...numbered(outline, cameras),
            ]}
            choose={(id) => show({ show: scene.id, camera: id })}
          />
        )}
        {scene && !camera && "This scene has no camera"}
        {free && (
          <span>
            {" "}
            Free view <Do name="view.back">Back</Do>
          </span>
        )}
        <Below hit={below.hit} outline={outline} />
        <Surfaces engine={engine} />
        {outline &&
          (film || scene) &&
          look.leftOut.map(({ placement, say, box }) => (
            <p key={placement + say}>
              {!box && "Not as it should be yet: "}
              {placementName(outline, placement)}: {say}
            </p>
          ))}
      </footer>
    </Panel>
  );
}

/** What the mouse is over, which side of it, and how far that is. */
function Below({
  hit,
  outline,
}: { hit: ReturnType<typeof useBelow>["hit"] } & Pick<Props, "outline">) {
  const is = useValue(hit);
  if (!is || !outline) return null;
  const { placement, side, distance } = is;
  const far = distance < 100 ? distance.toFixed(1) : Math.round(distance).toLocaleString("en");
  return (
    <span data-below={placement}>
      {" "}
      {placementName(outline, placement)} · {side} · {far} m
    </span>
  );
}

/** Which surfaces do not look as they should: those that are not ready, and those that are wrong. */
function Surfaces({ engine }: { engine: Engine | undefined }) {
  const views = engine?.views;
  // Of every picture, but it is only drawn when something else is said.
  const said = useSyncExternalStore(views?.subscribe ?? never, () => {
    const { waiting = 0, wrong = [], pictures = 0, badPictures = [] } = views?.value ?? {};
    const all = wrong.map(({ name, line, why }) => `"${name}", line ${line}: ${why}`);
    all.push(...badPictures.map(({ name, why }) => `${name}: ${why}`));
    if (pictures > 0) all.unshift(`Preparing ${pictures} pictures…`);
    if (waiting > 0) all.unshift(`Preparing ${waiting} surfaces…`);
    return all.join("\n");
  });
  return said && <p style={{ whiteSpace: "pre-line" }}>{said}</p>;
}

const never = () => () => {};
