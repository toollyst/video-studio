import { Choice, Texts, useHand, useSteady } from "@kopfkino/ui";
import { memo, useRef, useState } from "react";
import type { Engine } from "../bridge/engine.ts";
import { newId } from "../bridge/id.ts";
import type { Answers, Command, Refused } from "../bridge/messages.ts";
import { Do } from "../Do.tsx";
import { Wide } from "../timeline/Stretching.tsx";
import { useWatch } from "../use.ts";
import { Along } from "./Along.tsx";

type Film = Exclude<Answers["film.sounds"], Refused>;
export type Track = Film["tracks"][number];
export type Sound = Film["sounds"][number];
type Time = Sound["times"][number];
type Run = (command: Command) => Promise<boolean>;

/** At least so much of a sound is left, in flicks, as in the engine: a millisecond. */
const LEAST = 705_600;

export const BUSES: [id: string, name: string][] = [
  ["dialogue", "Dialogue"],
  ["effects", "Effects"],
  ["ambience", "Ambience"],
  ["music", "Music"],
];

/** The tracks and sounds of a film, as soon as they are known. */
export function useSounds(engine: Engine | undefined, film: string): Film | undefined {
  const said = useWatch(engine, "film.sounds", { film });
  return said && "tracks" in said ? said : undefined;
}

export const nameOf = ({ name, sound }: Sound) => name || sound;

/** How high a row of sounds is, in CSS pixels. */
const HIGH = 34;

/** Puts what is heard at the same time below each other, so that nothing covers anything. */
export function inRows<T extends { start: number | null; end: number | null }>(
  sounds: T[],
): [all: [sound: T, row: number][], rows: number] {
  const ends: number[] = [];
  const all = sounds
    .toSorted((a, b) => (a.start ?? 0) - (b.start ?? 0))
    .map((sound): [T, number] => {
      const free = ends.findIndex((end) => end <= (sound.start ?? 0));
      const row = free < 0 ? ends.length : free;
      ends[row] = sound.end ?? Number.POSITIVE_INFINITY;
      return [sound, row];
    });
  return [all, Math.max(ends.length, 1)];
}

type Props = {
  engine: Engine | undefined;
  film: string;
  /** How long the film is, in flicks: as wide as the strip of its shots. */
  whole: number;
  chosen: string;
  choose: (sound: string) => void;
  run: Run;
  /** Where in the film the picture is, from 0 to 1. */
  at: number | undefined;
};

/** The sounds of a film right below its shots, one line for every track. */
export function Lanes({ at, choose, ...more }: Props) {
  return (
    <Wide>
      <div className="lanes">
        <Tracks {...more} choose={useSteady(choose)} />
        {at !== undefined && <i data-head style={{ left: `${at * 100}%` }} />}
      </div>
    </Wide>
  );
}

/** Not drawn again only because a film plays. */
const Tracks = memo(function Tracks(props: Omit<Props, "at">) {
  const { engine, film, whole, run, ...more } = props;
  const all = useSounds(engine, film);
  if (!all) return null;
  const { tracks, sounds } = all;
  const inFilm = ({ start, end }: Pick<Time, "start" | "end">) =>
    start < whole && (end === null || end > 0);
  const isIn = ({ times }: Sound) => times.some(inFilm);
  /** One for every time that it is heard. */
  const eachTime = (sound: Sound) =>
    sound.times
      .map((time, n) => ({ sound, time, n, start: time.start, end: time.end }))
      .filter(inFilm);
  const there = new Set(tracks.map(({ track }) => track));
  const on = Map.groupBy(sounds, (one) => (isIn(one) && there.has(one.track) ? one.track : ""));
  const out = on.get("") ?? [];
  return (
    <>
      {tracks.length === 0 && <p>No track for sounds yet</p>}
      <ul aria-label="Tracks">
        {tracks.map((track) => {
          const [its, rows] = inRows((on.get(track.track) ?? []).flatMap(eachTime));
          return (
            <li key={track.track} data-track={track.track} data-quiet={!track.heard || undefined}>
              <Head film={film} is={track} run={run} />
              <div className="lane" style={{ height: rows * HIGH }}>
                {its.map(([{ sound, time, n }, row]) => (
                  <Block
                    key={`${sound.sound} ${n}`}
                    {...{ engine, film, sound, time, row, whole, run, ...more }}
                    held={track.locked}
                  />
                ))}
              </div>
            </li>
          );
        })}
      </ul>
      {out.length > 0 && (
        <p>
          Not in the film as it is now:{" "}
          {out.map((sound) => (
            <Do
              key={sound.sound}
              name="view.choose"
              given={{ id: sound.sound }}
              aria-pressed={sound.sound === more.chosen}
            >
              {nameOf(sound)}
            </Do>
          ))}
        </p>
      )}
    </>
  );
});

type HeadProps = { film: string; is: Track; run: Run };

/** What a track is called and for, and whether it is heard. */
function Head({ film, is, run }: HeadProps) {
  const { track, name, bus } = is;
  const does = "audio.setTrack";
  const set = (args: object) => {
    const buses = { newBus: newId("bu"), newMaster: newId("bu") };
    return run({ name: does, args: { film, track, ...buses, ...args } });
  };
  const says = name || "Track";
  const whether = (what: "on" | "solo" | "locked", label: string) => (
    <label>
      <input
        type="checkbox"
        aria-label={`${says}: ${label}`}
        data-do={does}
        checked={is[what]}
        onChange={({ target }) => set({ [what]: target.checked })}
      />{" "}
      {label}{" "}
    </label>
  );
  return (
    <div>
      <Texts
        labels={["Track name"]}
        values={[name]}
        does={does}
        enter={([name = ""]) => set({ name })}
      />
      <Choice
        label="for"
        does={does}
        value={bus ?? ""}
        options={BUSES}
        choose={(bus) => set({ bus })}
      />{" "}
      {whether("on", "On")}
      {whether("solo", "Only this")}
      {whether("locked", "Locked")}
      <Do name="audio.deleteTrack" given={{ film, track }} aria-label={`Delete ${says}`}>
        Delete
      </Do>
    </div>
  );
}

type BlockProps = Omit<Props, "at"> & {
  sound: Sound;
  /** One of the times that it is heard. */
  time: Time;
  /** In which row of its track it is. */
  row: number;
  /** Whether its track is locked. */
  held: boolean;
};
type Part = "move" | "start" | "end";

/** One sound, as wide as it is long. It is dragged by its middle and made shorter by its ends. */
const Block = memo(function Block({ sound, time, row, held, ...more }: BlockProps) {
  const { whole, chosen, choose, run, engine, film } = more;
  const { sound: clip, from, say } = sound;
  const box = useRef<HTMLDivElement>(null);
  /** What a hand does to it, and until when that is only seen here. */
  const [hand, setHand] = useState<{ part: Part; by: number; of: Sound }>();
  if (hand && hand.of !== sound) setHand(undefined);
  const { start, late } = time;
  const end = time.end ?? Math.max(whole, start + LEAST);
  /** How far that is, within what can be. */
  const within = (part: Part, by: number) => {
    if (part === "start") return Math.min(Math.max(by, -from), end - start - LEAST);
    return part === "end" ? Math.max(by, start + LEAST - end) : by;
  };
  const slide = useSteady((part: Part) => {
    const width = box.current?.parentElement?.getBoundingClientRect().width || 1;
    let by = 0;
    return Promise.resolve({
      update: (x: number) => {
        by = Math.round(within(part, (x / width) * whole));
        setHand({ part, by, of: sound });
      },
      commit: async () => {
        const trims = part === "start" ? { start: by } : { len: end + by - start + late };
        const done = await run(
          part === "move"
            ? { name: "audio.setClip", args: { clip, t: start - late + by } }
            : { name: "audio.trimClip", args: { clip, ...trims } },
        );
        // Otherwise it stays until the engine says the same.
        if (!done || by === 0) setHand(undefined);
      },
      cancel: () => setHand(undefined),
    });
  });
  const takes = (part: Part) => () => (held ? undefined : slide(part));
  const pick = () => choose(clip);
  const hands = {
    move: useHand(takes("move"), pick),
    start: useHand(takes("start"), pick),
    end: useHand(takes("end"), pick),
  };
  const shift = (part: Part) =>
    hand && (hand.part === "move" || hand.part === part) ? hand.by : 0;
  const [left, right] = [start + shift("start"), end + shift("end")];
  const part = (t: number) => `${(t / whole) * 100}%`;
  return (
    <div
      ref={box}
      className="sound"
      data-sound={clip}
      data-to={sound.to}
      data-quiet={!sound.heard || undefined}
      style={{ left: part(left), width: part(right - left), top: row * HIGH }}
    >
      <Do
        name="view.choose"
        aria-pressed={clip === chosen}
        aria-label={nameOf(sound)}
        onClick={pick}
        {...hands.move}
      >
        {say.length > 0 && "⚠ "}
        {nameOf(sound)}
      </Do>
      {!held && <i data-do="audio.trimClip" data-end="start" {...hands.start} />}
      {!held && time.end !== null && <i data-do="audio.trimClip" data-end="end" {...hands.end} />}
      {clip === chosen && (
        <span className="pin" title="What it goes along with">
          <Along {...{ engine, film, sound, run }} now={undefined} label="Pin" />
        </span>
      )}
    </div>
  );
});
