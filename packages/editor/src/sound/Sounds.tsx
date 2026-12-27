import { Choice, Texts } from "@kopfkino/ui";
import type { Engine } from "../bridge/engine.ts";
import type { JobList } from "../bridge/job-list.ts";
import type { Command, Outline } from "../bridge/messages.ts";
import { FLICKS_PER_SECOND } from "../bridge/time.ts";
import { Do } from "../Do.tsx";
import { Panel } from "../Panel.tsx";
import { useValue } from "../use.ts";
import { Numbers } from "../values/Numbers.tsx";
import { BUSES, nameOf, type Sound, type Track, useSounds } from "./Lanes.tsx";
import { cutSilence } from "./put.ts";

type Props = {
  engine: Engine | undefined;
  film: Outline["films"][number] | undefined;
  chosen: string;
  /** How long nobody hears anything of the one that was added last, in flicks. */
  added: { sound: string; silence: number } | undefined;
  jobs: JobList;
  run: (command: Command) => Promise<boolean>;
};

/** Brings sounds into the film, says everything about the chosen one, and lets all be heard. */
export function Sounds({ engine, film, chosen, added, jobs, run }: Props) {
  return (
    <Panel is="sounds" label="Sounds">
      <Do name="sound.add">Add a sound file</Do>{" "}
      {BUSES.map(([bus, name]) => (
        <Do key={bus} name="audio.addTrack" given={{ name, bus }}>
          + {name}
        </Do>
      ))}
      <Listen jobs={jobs} />
      {film && <Chosen key={film.id} {...{ engine, run, chosen, added }} film={film.id} />}
    </Panel>
  );
}

/** All of the film as it was at the last press. */
function Listen({ jobs }: Pick<Props, "jobs">) {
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
          <audio key={file.url} controls autoPlay src={file.url} aria-label="The film" />{" "}
          <output>{last.made}</output>
        </>
      )}
    </p>
  );
}

type ChosenProps = Omit<Props, "film" | "jobs"> & { film: string };

function Chosen({ engine, film, chosen, added, run }: ChosenProps) {
  const all = useSounds(engine, film);
  const sound = all?.sounds.find(({ sound }) => sound === chosen);
  if (!all?.sounds.length) return null;
  if (!sound) return <p>Choose a sound to change it</p>;
  const silence = added?.sound === chosen ? added.silence : 0;
  return <One key={chosen} {...{ film, sound, silence, run }} tracks={all.tracks} />;
}

const ENDS: [id: string, name: string][] = [
  ["goOn", "it goes on"],
  ["cut", "it ends too"],
];

/** Shorter than this nobody notices, in flicks: a hundredth of a second. */
const SHORT = 7_056_000;

type OneProps = Pick<Props, "run"> & {
  film: string;
  sound: Sound;
  tracks: Track[];
  silence: number;
};

function One({ sound, tracks, silence, run }: OneProps) {
  const { sound: clip, at, from, len, to, gain } = sound;
  // It was cut there.
  const [before = 0, after = 0] = sound.faded;
  const set = (args: object) => run({ name: "audio.setClip", args: { clip, ...args } });
  const goes: [string, string][] = [
    ["film", "the film"],
    ["shot", "the shot there"],
  ];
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
        <Choice
          label="Goes along with"
          does="audio.setClip"
          value={to}
          options={goes.some(([id]) => id === to) ? goes : [[to, to], ...goes]}
          choose={(to) => set({ to })}
        />{" "}
        <Numbers
          as="shift"
          labels={["Begins"]}
          values={[at]}
          does="audio.setClip"
          args={([at = 0]) => ({ clip, at })}
        />
        {to === "shot" && " after its first picture"}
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
        {after > 0 && " A part of the fade out is in the next sound."}
      </p>
      {to === "shot" && (
        <Choice
          label="At the end of the shot"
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
