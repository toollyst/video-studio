import { type Slide, useSteady } from "@kopfkino/ui";
import {
  type MouseEvent,
  memo,
  type PointerEvent,
  useEffect,
  useMemo,
  useRef,
  useState,
} from "react";
import type { Engine } from "../bridge/engine.ts";
import type { FilmFrames, Name, Outline } from "../bridge/messages.ts";
import { FLICKS_PER_SECOND, lengthText, nearestFrame, timecode } from "../bridge/time.ts";
import { Do } from "../Do.tsx";
import { placementName, quietCamera } from "../names.ts";
import { SmallPicture } from "../view/SmallPicture.tsx";

/** So far a hand may tremble before a press becomes a drag, in CSS pixels. */
const TREMBLE = 4;
/** In a block that is narrower nobody can see a picture. */
const NARROW = 24;
/** How wide the place between two blocks is that can be pressed. */
const JOINT = 8;
/** So near to its ends a block is made longer or shorter, and one that has room for that. */
const EDGE = 12;
const HAS_EDGES = 4 * EDGE;

type Shot = Outline["shots"][number];
type Film = Outline["films"][number];
/** Two shots with nothing in between. */
export type Joint = { front: string; back: string };
/** What a hand moves: where a shot begins or ends, or the cut between two. */
export type Edge = { shot: string; edge: "start" | "end" } | Joint;
/** Or all of a shot: what it shows of its scene, or where it stands between its neighbours. */
export type Body = { slip: string } | { slide: string };

type Props = {
  engine: Engine | undefined;
  outline: Outline;
  film: Film;
  frames: FilmFrames | undefined;
  /** The shot on screen, as long as nothing plays. */
  now: string | undefined;
  /** All that is chosen, which can be something else than shots. */
  chosen: string[];
  joint: Joint | undefined;
  tool: boolean;
  /** Whether only a part of all is seen. */
  isStretched: boolean;
  /** With `more` the others stay chosen. */
  press: (shot: string, more: boolean) => void;
  pressJoint: (joint: Joint) => void;
  /** How far from the beginning somebody pressed who wants to cut there: 1 is the end. */
  cut: (part: number) => void;
  /** `after` is `null` for the beginning. */
  reorder: (shot: string, after: string | null) => void;
  /**
   * Takes hold of an edge in a strip that is so many pixels wide. It is told how far the hand is
   * then: 1 is as long as the film.
   */
  trim: (edge: Edge | Body, wide: number) => Slide | undefined;
  /** Whether a hand that takes a shot moves what it shows, and with Alt where it stands. */
  slides: boolean;
};
type Held = {
  id: string;
  from: number;
  /** How wide all of them were then. */
  wide: number;
  edge?: Edge | Body | undefined;
  slide?: Slide | undefined;
};

const isMore = (event: MouseEvent) => event.ctrlKey || event.metaKey;

/**
 * All shots of a film. There can be thousands, so they are only gone through when something
 * about them is new, and never because a film plays.
 */
export const Blocks = memo(function Blocks(props: Props) {
  const { engine, outline, film, frames, now, chosen, joint, tool } = props;
  const { press, pressJoint, cut, reorder, trim } = props;
  const does: Name = tool ? "shot.split" : "view.frame";
  const bar = useRef<HTMLDivElement>(null);
  const [width, setWidth] = useState(0);
  const held = useRef<Held>(undefined);
  /** Whether the last press became a drag. Then the click at its end is none. */
  const moved = useRef(false);
  /** How many blocks stand before the place where the held one would go. */
  const [to, setTo] = useState<number>();
  /** The shot whose end is held, how long it was, and how long all were: nothing jumps then. */
  const [was, setWas] = useState<{ id: string; length: string; whole: number }>();

  // The outline alone says what is on and how long, because other answers come a bit later.
  const row = outline.shots.filter((shot) => shot.film === film.id);
  const all = row.map((shot, at) => ({ shot, number: at + 1 }));
  const off = all.filter(({ shot }) => shot.off);
  let whole = 0;
  const on = all.flatMap(({ shot, number }) => {
    if (shot.off) return [];
    const length = Math.max(shot.length, 0);
    whole += length;
    return [{ shot, number, length, end: whole }];
  });
  // As long as all is seen its place stays as wide as it is, and otherwise every second does.
  const part = (length: number) => length / ((!props.isStretched && was?.whole) || whole || 1);
  const known = useMemo(() => new Map(frames?.shots.map((is) => [is.shot, is])), [frames]);
  const isOn = new Set(chosen);

  useEffect(() => {
    const observer = new ResizeObserver(([entry]) => setWidth(entry?.contentRect.width ?? 0));
    if (bar.current) observer.observe(bar.current);
    return () => observer.disconnect();
  }, []);

  const end = useSteady((how: "commit" | "cancel" = "cancel") => {
    held.current?.slide?.[how]();
    held.current = undefined;
    setTo(undefined);
    setWas(undefined);
  });
  // Nobody can let go of what is not there any more.
  useEffect(() => () => end(), [end]);
  // Before anybody else hears it: a hand that drags a block presses no other keys.
  useEffect(() => {
    const hear = (event: KeyboardEvent) => {
      if (!held.current) return;
      event.stopPropagation();
      if (event.key === "Escape") end();
    };
    // The one it is in, which can be the second one.
    const there = bar.current?.ownerDocument.defaultView;
    there?.addEventListener("keydown", hear, true);
    return () => there?.removeEventListener("keydown", hear, true);
  });

  const place = (x: number) =>
    [...(bar.current?.children ?? [])].filter((block) => {
      const { left, width } = block.getBoundingClientRect();
      return block.matches("[data-shot]") && left + width / 2 < x;
    }).length;
  const edgeAt = ({ clientX, currentTarget }: PointerEvent): "start" | "end" | undefined => {
    const { left, right, width } = currentTarget.getBoundingClientRect();
    if (tool || width < HAS_EDGES) return undefined;
    if (clientX - left < EDGE) return "start";
    return right - clientX < EDGE ? "end" : undefined;
  };
  const down = useSteady((event: PointerEvent, id: string, between?: Joint) => {
    if (event.button !== 0 || tool || held.current) return;
    moved.current = false;
    const edge = between ? undefined : edgeAt(event);
    const body = props.slides ? (event.altKey ? { slide: id } : { slip: id }) : undefined;
    const its = between ?? (edge ? { shot: id, edge } : body);
    held.current = { id, from: event.clientX, wide: width || 1, edge: its };
    // Then the hand may leave the block.
    event.currentTarget.setPointerCapture(event.pointerId);
  });
  const move = useSteady((event: PointerEvent) => {
    const { clientX, currentTarget } = event;
    const mine = held.current;
    if (!mine) {
      const cursor = edgeAt(event) ? "ew-resize" : "";
      if (currentTarget instanceof HTMLElement) currentTarget.style.cursor = cursor;
      return;
    }
    const begins = !moved.current && Math.abs(clientX - mine.from) > TREMBLE;
    moved.current ||= begins;
    if (!moved.current) return;
    if (!mine.edge) return setTo(place(clientX));
    if (begins) {
      mine.slide = trim(mine.edge, mine.wide);
      const is = on.find(({ shot }) => shot.id === mine.id);
      const isBody = "slip" in mine.edge || "slide" in mine.edge;
      if (mine.slide && is && !isBody)
        setWas({ id: mine.id, length: lengthText(is.length, film.fps), whole });
    }
    mine.slide?.update((clientX - mine.from) / mine.wide);
  });
  const letGo = useSteady(({ clientX }: PointerEvent) => {
    const { id: shot, edge } = held.current ?? {};
    end("commit");
    if (!shot || !moved.current || edge) return;
    const [is, at] = [on.findIndex((one) => one.shot.id === shot), place(clientX)];
    // With several that go together, the engine knows whether anything changes.
    const several = isOn.has(shot) && isOn.size > 1;
    if (several || (at !== is && at !== is + 1)) reorder(shot, on[at - 1]?.shot.id ?? null);
  });
  const click = useSteady((id: string, event: MouseEvent) => {
    const { left, width } = bar.current?.getBoundingClientRect() ?? { left: 0, width: 0 };
    if (tool) cut((event.clientX - left) / width);
    else if (!moved.current) press(id, isMore(event));
    moved.current = false;
  });
  const letLoose = () => end();
  const isHeld = was && on.find(({ shot }) => shot.id === was.id);

  return (
    <>
      <div ref={bar} className="blocks" data-tool={tool || undefined}>
        {on.map(({ shot, number, length, end: to }) => (
          <Block
            key={shot.id}
            {...{ engine, does, shot, number, down, move, letGo, end, click }}
            wide={was ? `0 0 ${part(length) * 100}%` : `${length} 0 0`}
            waits={waitsOf(known.get(shot.id))}
            jump={known.get(shot.id)?.jump ?? 0}
            fps={film.fps}
            camera={camera(outline, shot)}
            time={timeOf(shot.length, to - length, film)}
            isNow={shot.id === now}
            isChosen={isOn.has(shot.id)}
            isWide={width * part(length) >= NARROW}
          />
        ))}
        {on.slice(1).map((next, at) => {
          const { shot, length, end } = on[at] ?? next;
          const [front, back] = [shot.id, next.shot.id];
          // It leaves at least half of a short block free.
          const wide = Math.min(JOINT, (width * part(Math.min(length, next.length))) / 2);
          return (
            <Do
              key={front}
              name="view.choose"
              data-joint={front}
              aria-label={`Between ${shot.number} and ${next.shot.number}`}
              aria-pressed={joint?.front === front && joint.back === back}
              style={{ left: `calc(${part(end) * 100}% - ${wide / 2}px)`, width: wide }}
              onPointerDown={(event) => down(event, front, { front, back })}
              onPointerMove={(event) => held.current && move(event)}
              onPointerUp={letGo}
              onPointerCancel={() => letLoose()}
              onClick={() => {
                if (!moved.current) pressJoint({ front, back });
                moved.current = false;
              }}
            />
          );
        })}
        {to !== undefined && (
          <i data-drop={to} style={{ left: `${part(on[to - 1]?.end ?? 0) * 100}%` }} />
        )}
      </div>
      {isHeld && (
        <div className="trims">
          <output data-trims>
            {isHeld.shot.number}: {was.length} → {lengthText(isHeld.length, film.fps)}
          </output>
        </div>
      )}
      {off.length > 0 && (
        <div className="off">
          {off.map(({ shot: { id, number: its }, number }) => (
            <Do
              key={id}
              name="view.choose"
              data-off={id}
              aria-pressed={isOn.has(id)}
              onClick={(event) => press(id, isMore(event))}
            >
              {number} <small>{its}</small>
            </Do>
          ))}
        </div>
      )}
    </>
  );
});

/** Which part of a shot is before its scene begins. */
const waitsOf = (is: FilmFrames["shots"][number] | undefined) =>
  is && is.frames > 0 ? is.before / is.frames : 0;

/** What a cut leaves out of the scene, or shows twice. Less than half a frame is none. */
const jumpText = (jump: number, fps: Film["fps"]) => {
  if (nearestFrame(Math.abs(jump), fps) === 0) return "";
  const seconds = `${Math.round((Math.abs(jump) / FLICKS_PER_SECOND) * 100) / 100} s`;
  return jump > 0 ? `skips ${seconds}` : `${seconds} again`;
};

type BlockProps = {
  engine: Engine | undefined;
  does: Name;
  shot: Shot;
  number: number;
  /** How much room it takes. */
  wide: string;
  waits: number;
  jump: number;
  fps: Film["fps"];
  camera: string;
  /** When it begins and how long it is. */
  time: string;
  isNow: boolean;
  isChosen: boolean;
  /** Whether a picture can be seen in it. */
  isWide: boolean;
  down: (event: PointerEvent, id: string) => void;
  move: (event: PointerEvent) => void;
  letGo: (event: PointerEvent) => void;
  end: (how?: "cancel") => void;
  click: (id: string, event: MouseEvent) => void;
};

/** One shot. It is drawn again when something about it is new, whatever happens to the others. */
const Block = memo(function Block(props: BlockProps) {
  const { engine, does, shot, number, wide, camera, time, isNow, isChosen, isWide } = props;
  const { waits, down, move, letGo, end, click } = props;
  const jumps = jumpText(props.jump, props.fps);
  return (
    <Do
      name={does}
      data-shot={shot.id}
      aria-current={isNow}
      aria-pressed={isChosen}
      style={{ flex: wide }}
      onPointerDown={(event) => down(event, shot.id)}
      onPointerMove={move}
      onPointerUp={letGo}
      onPointerCancel={() => end()}
      onClick={(event) => click(shot.id, event)}
    >
      {isWide && <SmallPicture engine={engine} of={{ shot: shot.id }} />}
      {waits > 0 && <i data-waits style={{ width: `${waits * 100}%` }} />}
      <b>{number}</b> <small>{shot.number}</small> {shot.name}
      <br />
      {jumps && <span data-jump>{jumps} · </span>}
      {camera} {time}
    </Do>
  );
});

/** `start` is where it begins in the film, and is missing for a shot that is not in there. */
export function timeOf(length: number, start: number | undefined, { fps, startTimecode }: Film) {
  const begins =
    start !== undefined && `${timecode(nearestFrame(start, fps), fps, startTimecode)} · `;
  return `${begins || ""}${lengthText(length, fps, start)}`;
}

function camera(outline: Outline, { kind, scene, camera }: Shot): string {
  if (kind !== "live") return kind;
  if (camera && quietCamera(outline, scene)?.id === camera) return "";
  return placementName(outline, camera) || "No camera";
}
