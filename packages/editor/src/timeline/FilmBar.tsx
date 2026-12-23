import { useLayoutEffect, useRef, useState } from "react";
import type { FilmFrames, FilmLook, Look, Outline } from "../bridge/messages.ts";
import { placementName, quietCamera } from "../names.ts";

type FilmBarProps = {
  outline: Outline;
  frames: FilmFrames;
  /** The frame that is wanted, and what is on screen by now. */
  n: number;
  look: Look | FilmLook;
  go: (n: number) => void;
  playing: boolean;
  /** How many frames there was no time for. */
  missed: number;
  toggle: () => void;
  disabled: boolean;
};

/** The time of a film in frames, with a block for every shot below it. */
export function FilmBar(props: FilmBarProps) {
  const { outline, frames, n, look, go, playing, missed, toggle, disabled } = props;
  /** What was typed in the box for the frame since somebody is in there. */
  const [typed, setTyped] = useState<{ text: string; n: number }>();
  // A film that plays does not write over it. One that stands does when it goes elsewhere.
  const kept = typed && (playing || typed.n === n) ? typed.text : undefined;
  const box = useRef<HTMLInputElement>(null);
  // Another number loses what was selected, and what is typed next would be added to it.
  // biome-ignore lint/correctness/useExhaustiveDependencies: the other number is when
  useLayoutEffect(() => {
    if (kept === undefined && document.activeElement === box.current) box.current?.select();
  }, [kept, n]);
  const [perSecond, seconds] = frames.fps;
  const last = frames.frames - 1;
  const shots = new Map(outline.shots.map((shot) => [shot.id, shot]));
  const now = "shot" in look ? shots.get(look.shot) : undefined;
  return (
    <fieldset disabled={disabled}>
      <button type="button" data-do="play.toggle" aria-pressed={playing} onClick={toggle}>
        {playing ? "Stop" : "Play"}
      </button>{" "}
      {missed > 0 && <span data-missed>Missed frames {missed}</span>}
      <input
        type="range"
        aria-label="Time"
        data-do="play.seek"
        min={0}
        max={last}
        value={n}
        onChange={({ target }) => go(target.valueAsNumber)}
      />
      <div style={{ display: "flex" }}>
        {frames.shots.map(({ shot, start, first, frames: count }, at) => {
          const end = frames.shots[at + 1]?.start ?? frames.length;
          return (
            <button
              key={shot}
              type="button"
              data-shot={shot}
              data-do="view.frame"
              aria-current={shot === now?.id}
              disabled={count === 0}
              onClick={() => go(first)}
              style={{
                flex: `${end - start} 0 0`,
                padding: 0,
                // A border would take more room than a short shot has.
                border: 0,
                boxShadow: "inset 0 0 0 1px gray",
                fontWeight: shot === now?.id ? "bold" : undefined,
                overflow: "hidden",
                whiteSpace: "nowrap",
              }}
            >
              {shots.get(shot)?.number}
            </button>
          );
        })}
      </div>
      Frame{" "}
      <input
        ref={box}
        type="number"
        aria-label="Frame"
        data-do="view.frame"
        value={kept ?? n}
        // Unlike a change, this also comes when the number that just ran by is typed.
        onInput={({ currentTarget: { value, valueAsNumber } }) => {
          const wanted = Math.round(valueAsNumber);
          const to = Number.isFinite(wanted) ? Math.min(Math.max(wanted, 0), last) : n;
          setTyped({ text: value, n: to });
          if (Number.isFinite(wanted)) go(to);
        }}
        // There is no place for the caret in a number that runs.
        onClick={({ currentTarget }) => playing && kept === undefined && currentTarget.select()}
        onBlur={() => setTyped(undefined)}
      />{" "}
      {((n * seconds) / perSecond).toFixed(2)} s
      {now && "shot" in look && (
        <p data-now-shot={now.id}>
          {[`Shot ${now.number}`, shows(outline, now, look.nothing)].filter(Boolean).join(" · ")}
        </p>
      )}
    </fieldset>
  );
}

/** The camera of a shot, or why there is none. Nothing when it is not spoken of. */
function shows(
  outline: Outline,
  { kind, camera, scene }: Outline["shots"][number],
  nothing: string | null,
): string | undefined {
  if (kind === "live" && !camera) return "No camera";
  if (nothing) return nothing;
  if (kind === "blank") return "blank";
  if (quietCamera(outline, scene)?.id === camera) return undefined;
  return placementName(outline, camera);
}
