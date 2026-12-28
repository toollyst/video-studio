import { type ReactNode, useLayoutEffect, useRef, useState } from "react";
import type { FilmFrames, FilmLook, Look, Outline } from "../bridge/messages.ts";
import { startOf, timecode } from "../bridge/time.ts";
import { Do } from "../Do.tsx";
import { byId, placementName, quietCamera } from "../names.ts";
import { type ReadTime, TimeField } from "../values/TimeField.tsx";

type FilmBarProps = {
  outline: Outline;
  film: Outline["films"][number];
  frames: FilmFrames;
  /** The frame that is wanted, and what is on screen by now. */
  n: number;
  look: Look | FilmLook;
  go: (n: number) => void;
  read: ReadTime;
  playing: boolean;
  /** How many frames there was no time for. */
  missed: number;
  /** Whether it plays without a sound device. */
  silent: boolean;
  disabled: boolean;
  /** What belongs right below the slider and is as wide. */
  children: ReactNode;
};

/** The time of a film, as a timecode and in frames. */
export function FilmBar(props: FilmBarProps) {
  const { outline, film, frames, n, look, go, read, playing, missed, disabled, children } = props;
  /** What was typed in the box for the frame since somebody is in there. */
  const [typed, setTyped] = useState<{ text: string; n: number }>();
  // A film that plays does not write over it. One that stands does when it goes elsewhere.
  const kept = typed && (playing || typed.n === n) ? typed.text : undefined;
  const box = useRef<HTMLInputElement>(null);
  // Another number loses what was selected, and what is typed next would be added to it.
  // biome-ignore lint/correctness/useExhaustiveDependencies: the other number is when
  useLayoutEffect(() => {
    const { current } = box;
    if (kept === undefined && current?.ownerDocument.activeElement === current) current?.select();
  }, [kept, n]);
  const last = frames.frames - 1;
  /** The film can become longer after somebody typed, and before that is understood. */
  const end = useRef(last);
  useLayoutEffect(() => {
    end.current = last;
  }, [last]);
  /** The nearest frame that there is. */
  const within = (n: number) => Math.min(Math.max(n, 0), end.current);
  const now = "shot" in look ? byId(outline.shots, look.shot) : undefined;
  return (
    <fieldset disabled={disabled}>
      <Do name="play.toggle" aria-pressed={playing}>
        {playing ? "Stop" : "Play"}
      </Do>{" "}
      <TimeField
        key={film.id}
        label="Timecode"
        as="film"
        film={film.id}
        value={timecode(n, frames.fps, film.startTimecode)}
        now={startOf(n, frames.fps)}
        does="play.seek"
        read={read}
        enter={({ frame = n }) => {
          go(within(frame));
          return true;
        }}
      />
      {missed > 0 && <span data-missed>Missed frames {missed}</span>}
      {props.silent && <span data-silent>Plays without a sound device</span>}
      <input
        type="range"
        aria-label="Time"
        data-do="play.seek"
        min={0}
        max={last}
        value={n}
        onChange={({ target }) => go(target.valueAsNumber)}
      />
      {children}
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
          const to = Number.isFinite(wanted) ? within(wanted) : n;
          setTyped({ text: value, n: to });
          if (Number.isFinite(wanted)) go(to);
        }}
        // There is no place for the caret in a number that runs.
        onClick={({ currentTarget }) => playing && kept === undefined && currentTarget.select()}
        onBlur={() => setTyped(undefined)}
      />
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
