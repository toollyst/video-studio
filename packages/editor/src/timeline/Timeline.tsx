import { Choice } from "@kopfkino/ui";
import { type ReactNode, use } from "react";
import type { FilmLook, Look, Outline } from "../bridge/messages.ts";
import { called, countOf, FLICKS_PER_SECOND, flicks, startOf } from "../bridge/time.ts";
import { Do } from "../Do.tsx";
import { nextFilm } from "../names.ts";
import { Panel } from "../Panel.tsx";
import type { Seen } from "../seen.ts";
import { CellsContext } from "../values/cells.ts";
import { type ReadTime, TimeField } from "../values/TimeField.tsx";
import { FilmBar } from "./FilmBar.tsx";
import { type Shown, Stretching } from "./Stretching.tsx";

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
  /** How long the film is, in flicks. */
  whole: number;
  /** Which part of it somebody asked to see. */
  shown: Shown | undefined;
  /** When all has happened in the scene that is seen alone, in its own flicks. */
  until: number;
  go: (to: Partial<Time>) => void;
  read: ReadTime;
  playing: boolean;
  missed: number;
} & Pick<Parameters<typeof FilmBar>[0], "silent" | "rate" | "part" | "again" | "atOnce"> & {
    disabled: boolean;
    /** The shots, right below the slider. */
    strip: ReactNode;
    /** What makes the scene on screen longer or shorter. */
    gap: ReactNode;
    /** What puts a part of a scene into the film. */
    into: ReactNode;
    children: ReactNode;
  };

export function Timeline(props: Props) {
  const { outline, seen, look, seconds, until, go, playing, missed, disabled } = props;
  const { film, frames, n, waiting } = seen;
  const name = nextFilm(outline.films.map(({ name }) => name));
  const inside = (
    <>
      <Choice
        label="Film"
        does="film.choose"
        value={props.film ?? ""}
        options={outline.films.map(({ id, name }) => [id, name])}
        choose={props.chooseFilm}
      />{" "}
      <Do name="film.create" given={{ name }}>
        New film
      </Do>{" "}
      {props.gap}
      {props.into}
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
          silent={props.silent}
          rate={props.rate}
          part={props.part}
          again={props.again}
          atOnce={props.atOnce}
          disabled={disabled}
          whole={props.whole}
        >
          {props.strip}
        </FilmBar>
      )}
      {!frames && !waiting && <InScene {...{ seconds, until, go, disabled }} read={props.read} />}
      {!frames && props.strip}
      {props.children}
    </>
  );
  const rate = frames?.fps ?? [24, 1];
  // A scene alone has another time than the shots, and what is in it is stretched by itself.
  return (
    <Panel is="timeline" label="Timeline">
      <Stretching
        of={props.film}
        whole={film && frames && film.id === props.film ? props.whole : 0}
        rate={rate}
        at={startOf(n, rate)}
        shown={props.shown}
      >
        {inside}
      </Stretching>
    </Panel>
  );
}

type InSceneProps = Pick<Props, "seconds" | "until" | "go" | "read" | "disabled">;

/** The time of a scene alone, which begins at 0. */
function InScene({ seconds, until, go, read, disabled }: InSceneProps) {
  const { count = countOf() } = use(CellsContext) ?? {};
  const now = flicks(seconds);
  const { text, between, exact } = called(now, count);
  return (
    <fieldset disabled={disabled}>
      <input
        type="range"
        aria-label="Time"
        data-do="view.time"
        min={0}
        max={Math.max(10, until / FLICKS_PER_SECOND)}
        step={0.01}
        value={seconds}
        onChange={({ target }) => go({ seconds: target.valueAsNumber })}
      />
      <TimeField
        label="Timecode"
        as="scene"
        film={undefined}
        value={text}
        now={now}
        does="view.time"
        read={read}
        enter={({ t = now }) => {
          go({ seconds: t / FLICKS_PER_SECOND });
          return true;
        }}
      />
      <span title={exact}>{between && "~"} in the scene</span>
    </fieldset>
  );
}
