import { Choice, Texts } from "@kopfkino/ui";
import { useEffect, useRef } from "react";
import type { Engine } from "../bridge/engine.ts";
import type { JobList } from "../bridge/job-list.ts";
import type { Command, Outline } from "../bridge/messages.ts";
import { FLICKS_PER_SECOND } from "../bridge/time.ts";
import { Do } from "../Do.tsx";
import { Panel } from "../Panel.tsx";
import { useValue } from "../use.ts";
import { Numbers } from "../values/Numbers.tsx";
import { Along } from "./Along.tsx";
import { BUSES, nameOf, type Sound, type Track, useSounds } from "./Lanes.tsx";
import { cutSilence } from "./put.ts";
import { Speakers } from "./Speakers.tsx";

type Props = {
  engine: Engine | undefined;
  film: Outline["films"][number] | undefined;
  chosen: string;
  /** How long nobody hears anything of the one that was added last, in flicks. */
  added: { sound: string; silence: number } | undefined;
  jobs: JobList;
  /** The moment of the film that is on screen. */
  at: number | undefined;
  run: (command: Command) => Promise<boolean>;
  /** Whether a film plays, and how to stop it. */
  playing: boolean;
  stop: () => void;
};

/** Brings sounds into the film, says everything about the chosen one, and lets all be heard. */
export function Sounds(props: Props) {
  const { engine, film, chosen, added, jobs, at, run, playing, stop } = props;
  return (
    <Panel is="sounds" label="Sounds">
      <Do name="sound.add">Add a sound file</Do>{" "}
      {BUSES.map(([bus, name]) => (
        <Do key={bus} name="audio.addTrack" given={{ name, bus }}>
          + {name}
        </Do>
      ))}
      <Listen {...{ jobs, playing, stop }} />
      <Speakers device={engine?.device} />
      {film && <Chosen key={film.id} {...{ engine, run, chosen, added, at }} film={film.id} />}
    </Panel>
  );
}

/** All of the film as it was at the last press. */
function Listen({ jobs, playing, stop }: Pick<Props, "jobs" | "playing" | "stop">) {
  const player = useRef<HTMLAudioElement>(null);
  // Nobody wants to hear both at once, so what begins later is heard.
  useEffect(() => {
    if (playing) player.current?.pause();
  }, [playing]);
  const all = useValue(jobs) ?? [];
  const mine = all.filter(({ id }) => jobs.asked(id)?.as === "listen");
  const last = mine.find(({ state }) => state === "done");
  const file = last && jobs.file(last.id);
  const failed = mine[0]?.state === "failed" && mine[0].why;
  const isOn = mine.some(({ state }) => state !== "done" && state !== "failed");
  return (
    <p>
      <Do name="sound.listen">Listen</Do> <Do name="export.sound">Make a WAV file</Do>{" "}
      {isOn && "All sounds are put together…"}
      {failed && <span role="alert">{failed}</span>}
      {file && (
        <>
          {/* biome-ignore lint/a11y/useMediaCaption: whoever made these sounds hears them */}
          <audio
            key={file.url}
            ref={player}
            onPlay={stop}
            controls
            autoPlay
            src={file.url}
            aria-label="The film"
          />{" "}
          <output>{last.made}</output>
        </>
      )}
    </p>
  );
}

type ChosenProps = Omit<Props, "film" | "jobs" | "playing" | "stop"> & { film: string };

function Chosen({ engine, film, chosen, added, at, run }: ChosenProps) {
  const all = useSounds(engine, film);
  const sound = all?.sounds.find(({ sound }) => sound === chosen);
  if (!all?.sounds.length) return null;
  if (!sound) return <p>Choose a sound to change it</p>;
  const silence = added?.sound === chosen ? added.silence : 0;
  return (
    <One key={chosen} {...{ engine, film, sound, silence, run }} now={at} tracks={all.tracks} />
  );
}

const ENDS: [id: string, name: string][] = [
  ["goOn", "it goes on"],
  ["cut", "it ends too"],
  ["next", "it ends with the next shot"],
];

/** What the moment is counted from. */
const AFTER: Record<string, string> = {
  shot: " after its first picture",
  scene: " in the time of its scene",
  marker: " after the marker",
};

/** Shorter than this nobody notices, in flicks: a hundredth of a second. */
const SHORT = 7_056_000;

type OneProps = Pick<Props, "engine" | "run"> & {
  film: string;
  now: number | undefined;
  sound: Sound;
  tracks: Track[];
  silence: number;
};

function One({ engine, film, sound, tracks, silence, now, run }: OneProps) {
  const { sound: clip, at, from, len, to, gain } = sound;
  // It was cut there.
  const [before = 0, after = 0] = sound.faded;
  const set = (args: object) => run({ name: "audio.setClip", args: { clip, ...args } });
  const time = (label: string, what: "fadeIn" | "fadeOut") => (
    <Numbers
      as="span"
      labels={[label]}
      values={[sound[what]]}
      does="audio.setClip"
      min={0}
      args={([is = 0]) => ({ clip, [what]: is })}
    />
  );
  return (
    <fieldset>
      <legend>{nameOf(sound)}</legend>
      {sound.say.length > 0 && (
        <p role="alert">It is not heard as it should be: {sound.say.join(", ")}</p>
      )}
      {silence >= SHORT && from === 0 && (
        <p>
          Its first {Math.round(silence / (FLICKS_PER_SECOND / 1000))} ms are silent{" "}
          <Do name="audio.trimClip" onClick={() => run(cutSilence(sound, silence))}>
            Cut them off
          </Do>
        </p>
      )}
      <Texts
        labels={["Sound name"]}
        values={[sound.name]}
        does="audio.setClip"
        enter={([name = ""]) => set({ name })}
      />{" "}
      <Choice
        label="Track"
        does="audio.setClip"
        value={sound.track}
        options={tracks.map(({ track, name }) => [track, name || "Track"])}
        choose={(track) => set({ track })}
      />
      <p>
        <Along {...{ engine, film, sound, now, run }} />{" "}
        <Numbers
          as="shift"
          labels={["Begins"]}
          values={[at]}
          does="audio.setClip"
          args={([at = 0]) => ({ clip, at })}
        />
        {AFTER[to]}
        {sound.times.length > 1 && `. It is heard ${sound.times.length} times`}
      </p>
      <p>
        <Numbers
          as="span"
          labels={["Left out before"]}
          values={[from]}
          does="audio.trimClip"
          min={0}
          args={([is = 0]) => ({ clip, start: is - from })}
        />{" "}
        <Numbers
          as="span"
          labels={["Length"]}
          values={[len ?? Number.NaN]}
          hint="to the end of its file"
          does="audio.trimClip"
          min={0}
          args={([len = 0]) => ({ clip, len })}
        />
      </p>
      <p>
        <Numbers
          as="number"
          unit="dB"
          step={0.1}
          labels={["Gain"]}
          values={[gain ?? Number.NaN]}
          off={gain === null ? "It changes with time" : undefined}
          does="audio.setClip"
          args={([gain = 0]) => ({ clip, gain })}
        />{" "}
        {time("Fade in", "fadeIn")} {time("Fade out", "fadeOut")}
        {before > 0 && " A part of the fade in is in the sound before."}
        {after > 0 && " The fade out ends in the next sound."}
      </p>
      {to !== "film" && (
        <Choice
          label={to === "scene" ? "When its scene is over" : "At the end of the shot"}
          does="audio.setClip"
          value={sound.onShotEnd || "goOn"}
          options={ENDS}
          choose={(onShotEnd) => set({ onShotEnd })}
        />
      )}{" "}
      <Do name="audio.deleteClip" given={{ clip }}>
        Delete the sound
      </Do>
    </fieldset>
  );
}
