import { type ReactNode, useState } from "react";
import type { FilmLook, Look, Outline } from "../bridge/messages.ts";
import { startOf } from "../bridge/time.ts";
import { Choice } from "../Choice.tsx";
import { Do } from "../Do.tsx";
import { nextName } from "../names.ts";
import { Panel } from "../Panel.tsx";
import type { Seen } from "../seen.ts";
import type { ReadTime } from "../values/TimeField.tsx";
import { FilmBar } from "./FilmBar.tsx";

/**
 * The time on screen: the moment of the film in flicks, and for a scene alone its own seconds.
 * The number of the frame follows from the moment, because at another rate it is another one.
 */
export type Time = { moment: number; seconds: number };

type Props = {
  outline: Outline;
  /** The film that this is about. What is on screen can be something else. */
  film: string | undefined;
  chooseFilm: (id: string) => void;
  seen: Seen;
  look: Look | FilmLook;
  seconds: number;
  go: (to: Partial<Time>) => void;
  read: ReadTime;
  playing: boolean;
  missed: number;
  disabled: boolean;
  /** The shots, right below the slider. */
  strip: ReactNode;
  children: ReactNode;
};

export function Timeline(props: Props) {
  const { outline, seen, look, seconds, go, playing, missed, disabled } = props;
  const { film, frames, n, waiting } = seen;
  const names = outline.films.map(({ name }) => name);
  const name = names.length === 0 ? "Film" : nextName("Film", ["Film 1", ...names]);
  return (
    <Panel is="timeline" label="Timeline">
      <Choice
        label="Film"
        does="film.choose"
        value={props.film ?? ""}
        options={outline.films.map(({ id, name }) => [id, name])}
        choose={props.chooseFilm}
      />{" "}
      <Do name="film.create" given={{ name }}>
        New film
      </Do>
      {film && frames && (
        <FilmBar
          outline={outline}
          film={film}
          frames={frames}
          n={n}
          look={look}
          go={(n) => go({ moment: startOf(n, frames.fps) })}
          read={props.read}
          playing={playing}
          missed={missed}
          disabled={disabled}
        >
          {props.strip}
        </FilmBar>
      )}
      {!frames && !waiting && (
        <Seconds seconds={seconds} go={(seconds) => go({ seconds })} disabled={disabled} />
      )}
      {!frames && props.strip}
      {props.children}
    </Panel>
  );
}

type SecondsProps = { seconds: number; go: (seconds: number) => void; disabled: boolean };

function Seconds({ seconds, go, disabled }: SecondsProps) {
  /** What stands in the box for the time while it is typed. */
  const [typed, setTyped] = useState<string>();
  return (
    <fieldset disabled={disabled}>
      <input
        type="range"
        aria-label="Time"
        data-do="view.time"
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
