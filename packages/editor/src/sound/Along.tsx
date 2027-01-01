import { Choice } from "@kopfkino/ui";
import type { Engine } from "../bridge/engine.ts";
import type { Command } from "../bridge/messages.ts";
import { nameOf, useMarkers } from "../markers/markers.ts";
import type { Sound } from "./Lanes.tsx";

const GOES: [id: string, name: string][] = [
  ["film", "the film"],
  ["shot", "the shot there"],
  ["scene", "the scene there"],
];

type Props = {
  engine: Engine | undefined;
  film: string;
  sound: Sound;
  /** The moment on screen. One that is nowhere in the film comes to it. */
  now: number | undefined;
  run: (command: Command) => Promise<boolean>;
  label?: string;
};

/** What a sound goes along with: with that it is moved, cut and heard again. */
export function Along({ engine, film, sound, now, run, label = "Goes along with" }: Props) {
  const markers = useMarkers(engine, film) ?? [];
  const goes: [string, string][] = [
    ...GOES,
    ...markers.map((one): [string, string] => [one.marker, `the marker ${nameOf(one)}`]),
  ];
  const { to, of } = sound;
  // Once it was the own time of a shot, and that still can be in a file.
  const known = to === "marker" ? (of ?? to) : to === "map" ? "shot" : to;
  // What is not in the film is none of them, so that each can be chosen once more.
  const isIn = sound.times.length > 0;
  const is = isIn || to === "film" ? known : "gone";
  return (
    <Choice
      label={label}
      does="audio.setClip"
      value={is}
      options={goes.some(([id]) => id === is) ? goes : [[is, "what is not in the film"], ...goes]}
      choose={(id) => {
        const to = id.startsWith("mk_") ? { to: "marker", of: id } : { to: id };
        const args = { clip: sound.sound, ...to, ...(!isIn && now !== undefined && { t: now }) };
        run({ name: "audio.setClip", args } as Command);
      }}
    />
  );
}
