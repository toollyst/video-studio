import { useSteady } from "@kopfkino/ui";
import { type PointerEvent, useEffect, useRef, useState } from "react";
import type { Engine } from "../bridge/engine.ts";
import { newId } from "../bridge/id.ts";
import type { Command, Sight } from "../bridge/messages.ts";
import { Do } from "../Do.tsx";
import { takesText } from "../keys.ts";
import type { Spot } from "../move/plane.ts";
import {
  aimedOf,
  around,
  depthOf,
  dollied,
  leaned,
  nearer,
  nudged,
  saidOf,
  shifted,
  type Tool,
  turned,
  turnOfAimed,
  zoomed,
} from "./aim.ts";
import { begin, type Gesture, type Hands } from "./gesture.ts";

type Props = {
  engine: Engine | undefined;
  /** The camera, as it is on screen. */
  camera: string;
  sight: Sight;
  tool: Tool;
  hands: Hands;
  /** How high the ground below the camera is, as soon as that is known. */
  ground: () => number | undefined;
  run: (command: Command) => Promise<boolean>;
  end: () => void;
};

/** After so many milliseconds without a wheel or a key it was one step. */
const RESTS = 300;
/** Further than this many points of the screen the wheel is about something else. */
const PRESS = 8;
/** So many points of the screen are one of the wheel, when a hand goes nearer by dragging. */
const PULL = 5;
/** What some browsers call a line of a wheel, in points. */
const LINE = 16;
const TOOLS: [Tool, string][] = [
  ["turn", "Turn"],
  ["shift", "Shift"],
  ["nearer", "Nearer"],
  ["lean", "Lean"],
  ["dolly", "Dolly zoom"],
  ["focus", "Focus"],
];
/** So many meters are as good as endless. */
const ENDLESS = 100_000;
const ARROWS: Record<string, [right: number, up: number]> = {
  ArrowLeft: [-1, 0],
  ArrowRight: [1, 0],
  ArrowUp: [0, 1],
  ArrowDown: [0, -1],
};

/** What is down, or what the wheel or the keys do until they rest. */
type Hand = { gesture: Gesture; by: string; from: Spot; way: [number, number]; pointer?: number };

/**
 * Lies over what the camera sees as long as somebody aims it, and takes everything that a hand
 * does there. Without it nothing of that reaches a camera.
 */
export function Aiming({ engine, camera, sight, tool, hands, ground, run, end }: Props) {
  const place = useRef<HTMLDivElement>(null);
  const hand = useRef<Hand>(undefined);
  const rests = useRef<ReturnType<typeof setTimeout>>(undefined);
  const [far, setFar] = useState<number>();
  const is = aimedOf(sight);

  const over = (how: "commit" | "cancel") => {
    clearTimeout(rests.current);
    hand.current?.gesture[how]();
    hand.current = undefined;
  };
  const boxOf = () => place.current?.getBoundingClientRect() ?? new DOMRect();
  /** Takes hold of it, or goes on with what the same hand began. */
  const take = (by: string, kind: Gesture["kind"], at: Spot, pointer?: number) => {
    const now = hand.current;
    const isSame = now?.by === by && Math.hypot(at[0] - now.from[0], at[1] - now.from[1]) <= PRESS;
    if (now && isSame && pointer === undefined) return now;
    over("commit");
    const { x, y, width, height } = boxOf();
    if (!height) return undefined;
    const spot: Spot = [(at[0] - x) / width, (at[1] - y) / height];
    const gesture = begin(hands, kind, spot, width / height);
    if (!gesture) return undefined;
    hand.current = {
      gesture,
      by,
      from: at,
      way: [0, 0],
      ...(pointer !== undefined && { pointer }),
    };
    return hand.current;
  };
  const restSoon = () => {
    clearTimeout(rests.current);
    rests.current = setTimeout(() => over("commit"), RESTS);
  };

  /** From this moment on the camera is sharp on what is seen there, wherever that goes. */
  const sharpen = async ([left, top]: Spot) => {
    const now = hands.now();
    const { x, y, width, height } = boxOf();
    if (!now || !engine || !height) return;
    const point: Spot = [(left - x) / width, (top - y) / height];
    const ask = { ...now.ask, point, aspect: width / height, pinned: true, inside: true };
    const said = await engine.ask("view.pick", ask);
    if ("refused" in said) return;
    const hit = said.hits.find(({ face }) => face !== null);
    const on = hit?.inside
      ? { target: hit.placement, p: hit.inside }
      : { distance: hit ? depthOf(said.camera ?? sight, hit.at) : ENDLESS };
    const ids = { take: newId("tk"), layer: newId("ly") };
    const args = { camera, ...now.when, ...on, ...ids };
    run({ name: "camera.setFocus", args, seenShot: now.shot } as Command);
  };

  const down = (event: PointerEvent<HTMLDivElement>) => {
    event.stopPropagation();
    // Its buttons are no part of the picture.
    if ((event.target as Element).closest("p") || hand.current?.pointer !== undefined) return;
    if (tool === "focus" && !event.altKey && !event.shiftKey) {
      if (event.button === 0) sharpen([event.clientX, event.clientY]);
      return;
    }
    event.currentTarget.setPointerCapture(event.pointerId);
    const kind = event.altKey ? "around" : tool === "focus" || event.shiftKey ? "shift" : tool;
    take("pointer", kind, [event.clientX, event.clientY], event.pointerId);
  };
  const move = (event: PointerEvent) => {
    event.stopPropagation();
    const now = hand.current;
    if (!now || now.pointer !== event.pointerId) return;
    const { x, y, width, height } = boxOf();
    const at: Spot = [(event.clientX - x) / width, (event.clientY - y) / height];
    const [right, low] = [event.clientX - now.from[0], event.clientY - now.from[1]];
    now.gesture.to((start) => {
      const { kind } = now.gesture;
      if (kind === "around") return around(start, right, low);
      if (kind === "shift") return shifted(start, at);
      if (kind === "nearer") return nearer(start, -low * PULL, false, ground());
      if (kind === "dolly") return dollied(start, low * PULL);
      return kind === "lean" ? leaned(start, right) : turned(start, at);
    });
  };
  const up = (how: "commit" | "cancel") => (event: PointerEvent) => {
    event.stopPropagation();
    if (hand.current?.pointer === event.pointerId) over(how);
  };

  const wheel = useSteady((event: WheelEvent) => {
    // The browser would make the whole page larger, or go back to another one.
    event.preventDefault();
    event.stopPropagation();
    if (hand.current?.pointer !== undefined) return;
    const isLens = event.ctrlKey || event.metaKey;
    const isBoth = isLens && event.altKey;
    const by = isBoth ? "dolly" : isLens ? "lens" : event.altKey ? "through" : "wheel";
    const kind = isBoth ? "dolly" : isLens ? "lens" : "nearer";
    const now = take(by, kind, [event.clientX, event.clientY]);
    if (!now) return;
    now.way[0] += event.deltaY * (event.deltaMode === 1 ? LINE : 1);
    const [so] = now.way;
    now.gesture.to((start) => {
      if (isBoth) return dollied(start, so);
      return isLens ? zoomed(start, so) : nearer(start, so, by === "through", ground());
    });
    restSoon();
  });
  const key = useSteady((event: KeyboardEvent) => {
    if (takesText(event.target)) return;
    const arrow = ARROWS[event.key];
    const isEnd = event.key === "Escape";
    if (!isEnd && (!arrow || event.ctrlKey || event.metaKey || event.altKey)) return;
    if (arrow && tool === "focus") return;
    // They choose something in there.
    if (arrow && (event.target as Partial<HTMLElement> | null)?.tagName === "SELECT") return;
    event.preventDefault();
    event.stopPropagation();
    if (isEnd) return hand.current ? over("cancel") : end();
    if (!arrow || tool === "focus" || hand.current?.pointer !== undefined) return;
    const { x, y, width, height } = boxOf();
    const now = take(`keys ${tool}`, tool, [x + width / 2, y + height / 2]);
    if (!now) return;
    const much = event.shiftKey ? 10 : 1;
    now.way[0] += arrow[0] * much;
    now.way[1] += arrow[1] * much;
    const [right, high] = now.way;
    now.gesture.to((start) => nudged(start, tool, right, high));
    restSoon();
  });
  const letGo = useSteady(() => over("commit"));
  useEffect(() => {
    const at = place.current;
    const page = at?.ownerDocument.defaultView;
    const how = { passive: false };
    at?.addEventListener("wheel", wheel, how);
    // Before the page hears of it, where the same keys go through the film.
    page?.addEventListener("keydown", key, true);
    return () => {
      at?.removeEventListener("wheel", wheel);
      page?.removeEventListener("keydown", key, true);
      letGo();
    };
  }, [wheel, key, letGo]);
  // Another camera is on screen, and what a hand began was about the one before.
  // biome-ignore lint/correctness/useExhaustiveDependencies: only then
  useEffect(() => letGo, [camera, letGo]);

  // How far what is in the middle is, as soon as it stays as it is.
  const { p, q, lens } = sight;
  const view = JSON.stringify([p, q, lens]);
  // biome-ignore lint/correctness/useExhaustiveDependencies: `view` is what is seen
  useEffect(() => {
    let gone = false;
    const { width, height } = boxOf();
    const asks = setTimeout(async () => {
      const now = hands.now();
      if (!now || !engine || !height) return;
      const ask = { ...now.ask, point: [0.5, 0.5] as Spot, aspect: width / height, pinned: true };
      const said = await engine.ask("view.pick", ask).catch(() => undefined);
      if (gone || !said) return;
      const hit = "hits" in said ? said.hits[0]?.at : undefined;
      setFar(hit && Math.hypot(...hit.map((x, i) => x - (p[i] ?? 0))));
    }, RESTS);
    return () => {
      gone = true;
      clearTimeout(asks);
    };
  }, [view, camera, engine]);

  const level = () => {
    const now = hands.now();
    const [high, side] = is.e;
    const args = { camera, ...now?.when, q: turnOfAimed({ ...is, e: [high, side, 0] }) };
    if (now) run({ name: "camera.aim", args, seenShot: now.shot } as Command);
  };
  return (
    // biome-ignore lint/a11y/noStaticElementInteractions: the arrow keys do the same
    <div
      ref={place}
      className="aiming"
      data-do="view.aim"
      data-aiming={tool}
      onPointerDown={down}
      onPointerMove={move}
      onPointerUp={up("commit")}
      onPointerCancel={up("cancel")}
      onContextMenu={(event) => event.preventDefault()}
    >
      <p>
        {TOOLS.map(([name, label]) => (
          <Do key={name} name="view.aim" given={{ with: name }} aria-pressed={name === tool}>
            {label}
          </Do>
        ))}{" "}
        <span data-aimed>{saidOf(is, far)}</span>{" "}
        {Math.abs(is.e[2]) >= 0.05 && (
          <Do name="camera.aim" onClick={level}>
            Level
          </Do>
        )}
      </p>
    </div>
  );
}
