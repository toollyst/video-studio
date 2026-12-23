import { type PointerEvent, useEffect, useRef, useState } from "react";
import type { Engine } from "../bridge/engine.ts";
import { newId } from "../bridge/id.ts";
import type { Command, FilmFrames, FilmLook, Look, Outline } from "../bridge/messages.ts";
import { FLICKS_PER_SECOND, flicks } from "../bridge/time.ts";
import { Choice } from "../Choice.tsx";
import { byId, kindOf, placementName, quietCamera } from "../names.ts";
import type { Seen } from "../seen.ts";
import { useValue } from "../use.ts";

/** So far a hand may tremble before a press becomes a drag, in CSS pixels. */
const TREMBLE = 4;
/** In a block that is narrower nobody can see a picture. */
const NARROW = 24;
const NEW_LENGTH = 2 * FLICKS_PER_SECOND;

export type StripProps = {
  engine: Engine | undefined;
  outline: Outline;
  film: Outline["films"][number];
  /** The frames of this film, as soon as they are known. */
  frames: FilmFrames | undefined;
  /** What is on screen, which can be a scene. */
  seen: Seen;
  look: Look | FilmLook;
  seconds: number;
  chosen: string;
  choose: (id: string) => void;
  /** Shows this frame of the film. */
  go: (n: number) => void;
  run: (command: Command) => Promise<boolean>;
  disabled: boolean;
};

/**
 * The shots of a film from the first to the last, each as wide as it is long. The big number
 * says where a shot stands, and the small one is its own and never changes. Those that are off
 * have no length, so they stand in lines of their own below, and as many lines as they need.
 */
export function Strip(props: StripProps) {
  const { engine, outline, film, frames, look, chosen, choose, go, run, disabled } = props;
  const bar = useRef<HTMLDivElement>(null);
  const [width, setWidth] = useState(0);
  const held = useRef<{ id: string; from: number }>(undefined);
  /** Whether the last press became a drag. Then the click at its end is none. */
  const moved = useRef(false);
  /** How many blocks stand before the place where the held one would go. */
  const [to, setTo] = useState<number>();

  // The outline alone says what is on and how long, because other answers come a bit later.
  const row = outline.shots.filter((shot) => shot.film === film.id);
  const on = row.filter((shot) => !shot.off);
  const off = row.filter((shot) => shot.off);
  const lengths = on.map(({ length }) => Math.max(length, 0));
  const sum = (count: number) => lengths.slice(0, count).reduce((all, one) => all + one, 0);
  const whole = sum(on.length) || 1;

  useEffect(() => {
    const observer = new ResizeObserver(([entry]) => setWidth(entry?.contentRect.width ?? 0));
    if (bar.current) observer.observe(bar.current);
    return () => observer.disconnect();
  }, []);

  const end = () => {
    held.current = undefined;
    setTo(undefined);
  };
  useEffect(() => {
    const press = ({ key }: KeyboardEvent) => key === "Escape" && end();
    window.addEventListener("keydown", press);
    return () => window.removeEventListener("keydown", press);
  });

  const place = (x: number) =>
    [...(bar.current?.children ?? [])].filter((block) => {
      const { left, width } = block.getBoundingClientRect();
      return block.matches("[data-shot]") && left + width / 2 < x;
    }).length;
  const move = ({ clientX }: PointerEvent) => {
    if (!held.current) return;
    moved.current ||= Math.abs(clientX - held.current.from) > TREMBLE;
    if (moved.current) setTo(place(clientX));
  };
  const letGo = ({ clientX }: PointerEvent) => {
    const shot = held.current?.id;
    end();
    if (!shot || !moved.current) return;
    const [is, at] = [on.findIndex(({ id }) => id === shot), place(clientX)];
    if (at === is || at === is + 1) return;
    run({ name: "shot.reorder", args: { shot, after: on[at - 1]?.id ?? null } });
  };
  const press = (id: string) => {
    if (moved.current) {
      moved.current = false;
      return;
    }
    choose(id);
    const is = frames?.shots.find(({ shot }) => shot === id);
    if (is && is.frames > 0) go(is.first);
  };

  const now = "shot" in look ? look.shot : undefined;
  return (
    <fieldset disabled={disabled} aria-label="Shots">
      <div ref={bar} className="strip">
        {on.map((shot, at) => (
          <button
            key={shot.id}
            type="button"
            data-shot={shot.id}
            data-do="view.frame"
            aria-current={shot.id === now}
            aria-pressed={shot.id === chosen}
            style={{ flex: `${lengths[at]} 0 0` }}
            onPointerDown={(event) => {
              if (event.button !== 0) return;
              moved.current = false;
              held.current = { id: shot.id, from: event.clientX };
              // Then the hand may leave the block.
              event.currentTarget.setPointerCapture(event.pointerId);
            }}
            onPointerMove={move}
            onPointerUp={letGo}
            onPointerCancel={end}
            onClick={() => press(shot.id)}
          >
            {(width * (lengths[at] ?? 0)) / whole >= NARROW && (
              <Small engine={engine} shot={shot.id} />
            )}
            <b>{row.indexOf(shot) + 1}</b> <small>{shot.number}</small> {shot.name}
            <br />
            {camera(outline, shot)} {(shot.length / FLICKS_PER_SECOND).toFixed(2)} s
          </button>
        ))}
        {to !== undefined && <i data-drop={to} style={{ left: `${(sum(to) / whole) * 100}%` }} />}
      </div>
      {off.length > 0 && (
        <div className="off">
          {off.map(({ id, number }) => (
            <button
              key={id}
              type="button"
              data-off={id}
              data-do="view.choose"
              aria-pressed={id === chosen}
              onClick={() => choose(id)}
            >
              {row.findIndex((shot) => shot.id === id) + 1} <small>{number}</small>
            </button>
          ))}
        </div>
      )}
      <button
        type="button"
        data-do="shot.add"
        disabled={outline.scenes.length === 0}
        onClick={async () => {
          const args = { id: newId("sh"), film: film.id, ...whatIsSeen(props) };
          if (await run({ name: "shot.add", args })) choose(args.id);
        }}
      >
        + Shot
      </button>{" "}
      <Choice
        label="New numbers"
        does="project.setShotNumbers"
        value={outline.shotNumbers === "letters" ? "letters" : "tens"}
        options={[
          ["tens", "012-0030"],
          ["letters", "12A"],
        ]}
        choose={(style) => run({ name: "project.setShotNumbers", args: { style } })}
      />
    </fieldset>
  );
}

/** What a new shot has to show what is on screen: right after that shot, or the chosen one. */
function whatIsSeen({ outline, film, seen, look, seconds, chosen }: StripProps) {
  const shot = seen.film && "shot" in look ? byId(outline.shots, look.shot) : undefined;
  const scene = (shot ? shot.scene : seen.scene?.id) ?? outline.scenes[0]?.id;
  const wanted = shot ? shot.camera : seen.camera?.id;
  const cameras = outline.placements.filter(
    (one) => one.scene === scene && kindOf(outline, one.entity) === "camera",
  );
  const camera = (cameras.find(({ id }) => id === wanted) ?? cameras[0])?.id;
  const t = shot ? (shot.scene && "t" in look ? look.t : 0) : flicks(seconds);
  const beside = shot ?? byId(outline.shots, chosen);
  const after = beside?.film === film.id ? beside.id : undefined;
  return { scene, camera, t, length: NEW_LENGTH, after };
}

function camera(outline: Outline, { kind, scene, camera }: Outline["shots"][number]): string {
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
    Object.assign(canvas.current, { width, height });
    const image = new ImageData(new Uint8ClampedArray(points.buffer), width, height);
    canvas.current.getContext("2d")?.putImageData(image, 0, 0);
  }, [small]);
  return <canvas ref={canvas} data-drawn={small?.drawn ?? 0} />;
}
