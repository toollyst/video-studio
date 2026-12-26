import { useSteady } from "@kopfkino/ui";
import { memo, type PointerEvent, useEffect, useRef, useState } from "react";
import type { Engine } from "../bridge/engine.ts";
import type { Name, Outline } from "../bridge/messages.ts";
import { lengthText, nearestFrame, timecode } from "../bridge/time.ts";
import { Do } from "../Do.tsx";
import { placementName, quietCamera } from "../names.ts";
import { useValue } from "../use.ts";

/** So far a hand may tremble before a press becomes a drag, in CSS pixels. */
const TREMBLE = 4;
/** In a block that is narrower nobody can see a picture. */
const NARROW = 24;
/** How wide the place between two blocks is that can be pressed. */
const JOINT = 8;

type Shot = Outline["shots"][number];
type Film = Outline["films"][number];
/** Two shots with nothing in between. */
export type Joint = { front: string; back: string };

type Props = {
  engine: Engine | undefined;
  outline: Outline;
  film: Film;
  /** The shot on screen, as long as nothing plays. */
  now: string | undefined;
  chosen: string;
  joint: Joint | undefined;
  tool: boolean;
  press: (shot: string) => void;
  pressJoint: (joint: Joint) => void;
  /** How far from the beginning somebody pressed who wants to cut there: 1 is the end. */
  cut: (part: number) => void;
  /** `after` is `null` for the beginning. */
  reorder: (shot: string, after: string | null) => void;
};

/**
 * All shots of a film. There can be thousands, so they are only gone through when something
 * about them is new, and never because a film plays.
 */
export const Blocks = memo(function Blocks(props: Props) {
  const { engine, outline, film, now, chosen, joint, tool, press, pressJoint, cut, reorder } =
    props;
  const does: Name = tool ? "shot.split" : "view.frame";
  const bar = useRef<HTMLDivElement>(null);
  const [width, setWidth] = useState(0);
  const held = useRef<{ id: string; from: number }>(undefined);
  /** Whether the last press became a drag. Then the click at its end is none. */
  const moved = useRef(false);
  /** How many blocks stand before the place where the held one would go. */
  const [to, setTo] = useState<number>();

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
  const part = (length: number) => length / (whole || 1);

  useEffect(() => {
    const observer = new ResizeObserver(([entry]) => setWidth(entry?.contentRect.width ?? 0));
    if (bar.current) observer.observe(bar.current);
    return () => observer.disconnect();
  }, []);

  const end = useSteady(() => {
    held.current = undefined;
    setTo(undefined);
  });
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
  const down = useSteady((event: PointerEvent, id: string) => {
    if (event.button !== 0 || tool) return;
    moved.current = false;
    held.current = { id, from: event.clientX };
    // Then the hand may leave the block.
    event.currentTarget.setPointerCapture(event.pointerId);
  });
  const move = useSteady(({ clientX }: PointerEvent) => {
    if (!held.current) return;
    moved.current ||= Math.abs(clientX - held.current.from) > TREMBLE;
    if (moved.current) setTo(place(clientX));
  });
  const letGo = useSteady(({ clientX }: PointerEvent) => {
    const shot = held.current?.id;
    end();
    if (!shot || !moved.current) return;
    const [is, at] = [on.findIndex((one) => one.shot.id === shot), place(clientX)];
    if (at !== is && at !== is + 1) reorder(shot, on[at - 1]?.shot.id ?? null);
  });
  const click = useSteady((id: string, x: number) => {
    const { left, width } = bar.current?.getBoundingClientRect() ?? { left: 0, width: 0 };
    if (tool) cut((x - left) / width);
    else if (!moved.current) press(id);
    moved.current = false;
  });

  return (
    <>
      <div ref={bar} className="blocks" data-tool={tool || undefined}>
        {on.map(({ shot, number, length, end: to }) => (
          <Block
            key={shot.id}
            {...{ engine, does, shot, number, length, down, move, letGo, end, click }}
            camera={camera(outline, shot)}
            time={timeOf(shot.length, to - length, film)}
            isNow={shot.id === now}
            isChosen={shot.id === chosen}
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
              onClick={() => pressJoint({ front, back })}
            />
          );
        })}
        {to !== undefined && (
          <i data-drop={to} style={{ left: `${part(on[to - 1]?.end ?? 0) * 100}%` }} />
        )}
      </div>
      {off.length > 0 && (
        <div className="off">
          {off.map(({ shot: { id, number: its }, number }) => (
            <Do
              key={id}
              name="view.choose"
              data-off={id}
              aria-pressed={id === chosen}
              onClick={() => press(id)}
            >
              {number} <small>{its}</small>
            </Do>
          ))}
        </div>
      )}
    </>
  );
});

type BlockProps = {
  engine: Engine | undefined;
  does: Name;
  shot: Shot;
  number: number;
  length: number;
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
  end: () => void;
  click: (id: string, x: number) => void;
};

/** One shot. It is drawn again when something about it is new, whatever happens to the others. */
const Block = memo(function Block(props: BlockProps) {
  const { engine, does, shot, number, length, camera, time, isNow, isChosen, isWide } = props;
  const { down, move, letGo, end, click } = props;
  return (
    <Do
      name={does}
      data-shot={shot.id}
      aria-current={isNow}
      aria-pressed={isChosen}
      style={{ flex: `${length} 0 0` }}
      onPointerDown={(event) => down(event, shot.id)}
      onPointerMove={move}
      onPointerUp={letGo}
      onPointerCancel={end}
      onClick={({ clientX }) => click(shot.id, clientX)}
    >
      {isWide && <Small engine={engine} shot={shot.id} />}
      <b>{number}</b> <small>{shot.number}</small> {shot.name}
      <br />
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

/** The middle of a shot. Empty until the engine had time for it. */
function Small({ engine, shot }: { engine: Engine | undefined; shot: string }) {
  const canvas = useRef<HTMLCanvasElement>(null);
  const small = useValue(engine?.shotPicture(shot));
  useEffect(() => {
    if (!small || !canvas.current) return;
    const { width, height, points } = small;
    // Also the same size again would make the browser lay out the page once more.
    const { width: wide, height: high } = canvas.current;
    if (wide !== width || high !== height) Object.assign(canvas.current, { width, height });
    const image = new ImageData(new Uint8ClampedArray(points.buffer), width, height);
    canvas.current.getContext("2d")?.putImageData(image, 0, 0);
  }, [small]);
  return <canvas ref={canvas} data-drawn={small?.drawn ?? 0} />;
}
