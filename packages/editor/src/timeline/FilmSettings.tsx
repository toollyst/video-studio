import { memo } from "react";
import type { Command, FilmFrames, Outline, Recount } from "../bridge/messages.ts";
import { FLICKS_PER_SECOND } from "../bridge/time.ts";
import { Choice } from "../Choice.tsx";
import { Fields } from "../values/Fields.tsx";

type Pair = [number, number];
type Options = [id: string, name: string][];

export const SIZES: Pair[] = [
  [1280, 720],
  [1920, 1080],
  [3840, 2160],
];
export const ASPECTS: [name: string, Pair][] = [
  ["16:9", [16, 9]],
  ["1.85", [37, 20]],
  ["2.39", [239, 100]],
  ["4:3", [4, 3]],
  ["1:1", [1, 1]],
  ["9:16", [9, 16]],
];
/** All rates that timecode is written in. */
export const RATES: Pair[] = [
  [24000, 1001],
  [24, 1],
  [25, 1],
  [30000, 1001],
  [30, 1],
  [48000, 1001],
  [48, 1],
  [50, 1],
  [60000, 1001],
  [60, 1],
];

export const rate = ([frames, seconds]: Pair) => `${Math.round((frames / seconds) * 1000) / 1000}`;

/** The name of the ratio a size has. Its sides are even, so they can be one point off. */
export function aspectOf([width, height]: Pair): string {
  const near = ([, [w, h]]: [string, Pair]) =>
    Math.abs(height - (width * h) / w) <= 1 || Math.abs(width - (height * w) / h) <= 1;
  return ASPECTS.find(near)?.[0] ?? (width / height).toFixed(2);
}

/** What is there is always one of the options. */
function choices(now: [string, string], all: Options): Options {
  return all.some(([id]) => id === now[0]) ? all : [now, ...all];
}

type Props = {
  film: Outline["films"][number];
  shots: Outline["shots"];
  frames: FilmFrames | undefined;
  /** What the last command made of the numbers of frames, when it was about them. */
  recount: Recount | undefined;
  run: (command: Command) => Promise<boolean>;
};

/**
 * Size, ratio and rate of a film, and how many frames that gives its shots. There can be
 * thousands of those, and the time that passes changes nothing here.
 */
export const FilmSettings = memo(function FilmSettings(props: Props) {
  const { film, shots, frames, recount, run } = props;
  const set = (what: object) => run({ name: "film.setFormat", args: { film: film.id, ...what } });
  const does = "film.setFormat";
  const pair = (text: string) => text.split("/").map(Number);
  const aspect = aspectOf(film.size);
  return (
    <fieldset>
      <legend>Film settings</legend>
      <Choice
        label="Size"
        does={does}
        value={film.size.join("/")}
        options={choices(
          [film.size.join("/"), film.size.join("×")],
          SIZES.map((size) => [size.join("/"), size.join("×")]),
        )}
        choose={(size) => set({ size: pair(size) })}
      />{" "}
      <Fields
        key={film.id}
        labels={["Width", "Height"]}
        values={film.size.map(String)}
        does={does}
        enter={(texts) => set({ size: texts.map(Number) })}
      />
      <Choice
        label="Aspect"
        does={does}
        value={aspect}
        options={choices(
          [aspect, aspect],
          ASPECTS.map(([name]) => [name, name]),
        )}
        choose={(name) => set({ aspect: ASPECTS.find((one) => one[0] === name)?.[1] })}
      />{" "}
      <Choice
        label="Frames per second"
        does={does}
        value={film.fps.join("/")}
        options={choices(
          [film.fps.join("/"), rate(film.fps)],
          RATES.map((fps) => [fps.join("/"), rate(fps)]),
        )}
        choose={(fps) => set({ fps: pair(fps) })}
      />{" "}
      <Fields
        key={`${film.id} start`}
        labels={["Start"]}
        values={[film.startTimecode]}
        does={does}
        enter={([startTimecode]) => set({ startTimecode })}
      />
      <table>
        <thead>
          <tr>
            <th>Shot</th>
            <th>Seconds</th>
            <th>Frames</th>
          </tr>
        </thead>
        <tbody>
          {frames?.shots.map(({ shot: id, frames: count }) => {
            const shot = shots.find((one) => one.id === id);
            const before = recount?.shots.find((one) => one.shot === id)?.before;
            return (
              <tr key={id}>
                <td>{shot?.number}</td>
                <td>{((shot?.length ?? 0) / FLICKS_PER_SECOND).toFixed(2)}</td>
                <td>
                  {before !== undefined && `${before} → `}
                  {count === 0 ? "0 (not seen)" : count}
                </td>
              </tr>
            );
          })}
        </tbody>
      </table>
    </fieldset>
  );
});
