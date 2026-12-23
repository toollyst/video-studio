import { memo, type ReactNode, useState } from "react";
import type { FilmLook, Look, Outline } from "../bridge/messages.ts";
import { FLICKS_PER_SECOND, startOf } from "../bridge/time.ts";
import { Panel } from "../Panel.tsx";
import type { Seen } from "../seen.ts";
import { FilmBar } from "./FilmBar.tsx";

/**
 * The time on screen: the moment of the film in flicks, and for a scene alone its own seconds.
 * The number of the frame follows from the moment, because at another rate it is another one.
 */
export type Time = { moment: number; seconds: number };

type Props = {
  outline: Outline;
  seen: Seen;
  look: Look | FilmLook;
  seconds: number;
  go: (to: Partial<Time>) => void;
  playing: boolean;
  missed: number;
  /** Plays the film, or stops it. */
  toggle: () => void;
  disabled: boolean;
  children: ReactNode;
};

export function Timeline(props: Props) {
  const { outline, seen, look, seconds, go, playing, missed, toggle, disabled, children } = props;
  const { frames, n, waiting } = seen;
  return (
    <Panel is="timeline" label="Timeline">
      {frames && (
        <FilmBar
          outline={outline}
          frames={frames}
          n={n}
          look={look}
          go={(n) => go({ moment: startOf(n, frames.fps) })}
          playing={playing}
          missed={missed}
          toggle={toggle}
          disabled={disabled}
        />
      )}
      {!frames && !waiting && (
        <Seconds seconds={seconds} go={(seconds) => go({ seconds })} disabled={disabled} />
      )}
      <Shots outline={outline} />
      {children}
    </Panel>
  );
}

/** There can be thousands, and the time that passes changes nothing about them. */
const Shots = memo(function Shots({ outline }: { outline: Outline }) {
  return (
    <>
      <h2>Shots</h2>
      <ul aria-label="Shots">
        {outline.films
          .flatMap((film) => outline.shots.filter((shot) => shot.film === film.id))
          .map(({ id, number, length }) => (
            <li key={id}>
              {number} · {(length / FLICKS_PER_SECOND).toFixed(2)} s
            </li>
          ))}
      </ul>
    </>
  );
});

type SecondsProps = { seconds: number; go: (seconds: number) => void; disabled: boolean };

function Seconds({ seconds, go, disabled }: SecondsProps) {
  /** What stands in the box for the time while it is typed. */
  const [typed, setTyped] = useState<string>();
  return (
    <fieldset disabled={disabled}>
      <input
        type="range"
        aria-label="Time"
        min={0}
        max={10}
        step={0.01}
        value={seconds}
        onChange={({ target }) => go(target.valueAsNumber)}
      />
      <input
        type="number"
        step={0.01}
        aria-label="Seconds"
        data-do="view.time"
        value={typed ?? seconds}
        onChange={({ target }) => {
          setTyped(target.value);
          if (Number.isFinite(target.valueAsNumber)) go(target.valueAsNumber);
        }}
        onBlur={() => setTyped(undefined)}
      />{" "}
      s
    </fieldset>
  );
}
