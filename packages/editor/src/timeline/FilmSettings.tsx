import { Choice, Texts } from "@kopfkino/ui";
import { memo, useState } from "react";
import type { Command, FilmFrames, Outline, Recount } from "../bridge/messages.ts";
import { FLICKS_PER_SECOND, leftOut, timecode } from "../bridge/time.ts";
import { defaults } from "../defaults/defaults.ts";
import { useDefaults } from "../use.ts";
import { type ReadTime, TimeField } from "../values/TimeField.tsx";
import { ratioOf } from "../view/ratio.ts";

type Pair = [number, number];
type Options = [id: string, name: string][];

/** How large films usually are. */
export const sizes = () => defaults.value.editor.sizes as Pair[];
export const ASPECTS: [name: string, Pair][] = [
  ["1.43", [143, 100]],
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

/** Two whole numbers with this ratio, or as near to it as four digits are. */
const sidesOf = (ratio: number): Pair => [Math.round(ratio * 10_000), 10_000];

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
  read: ReadTime;
};

/**
 * Size, ratio, rate and first timecode of a film, and how many frames that gives its shots. There
 * can be thousands of those, and the time that passes changes nothing here.
 */
export const FilmSettings = memo(function FilmSettings(props: Props) {
  useDefaults();
  const { film, shots, frames, recount, run, read } = props;
  const [wrong, setWrong] = useState("");
  const set = (what: object) => run({ name: "film.setFormat", args: { film: film.id, ...what } });
  const does = "film.setFormat";
  const pair = (text: string) => text.split("/").map(Number);
  const aspect = aspectOf(film.size);
  const start = film.startTimecode;
  const isDrop = start[8] === ";";
  const setStart = (startTimecode: string) => set({ startTimecode });
  /** The same start, or the nearest one there is, counted in the other way. */
  const setDrop = async (drop: boolean) => {
    const text = start.slice(0, 8) + (drop ? ";" : ":") + start.slice(9);
    const said = await read({ text, as: "start", film: film.id });
    if (said) setStart(said.text);
  };
  return (
    <fieldset>
      <legend>Film settings</legend>
      <Choice
        label="Size"
        does={does}
        value={film.size.join("/")}
        options={choices(
          [film.size.join("/"), film.size.join("×")],
          sizes().map((size) => [size.join("/"), size.join("×")]),
        )}
        choose={(size) => set({ size: pair(size) })}
      />{" "}
      <Texts
        key={film.id}
        labels={["Width", "Height"]}
        values={film.size.map(String)}
        does={does}
        whole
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
      <Texts
        key={`${film.id} ${aspect}`}
        labels={["Ratio of the sides"]}
        values={[aspect]}
        does={does}
        enter={([text = ""]) => {
          const ratio = ratioOf(text);
          setWrong(ratio ? "" : `"${text}" is no ratio from 0.05 to 20. Write 16:9 or 2.39`);
          return ratio ? set({ aspect: sidesOf(ratio) }) : Promise.resolve(false);
        }}
      />{" "}
      {wrong && <span role="status">{wrong} </span>}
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
      <TimeField
        key={`${film.id} start`}
        label="Start"
        as="start"
        film={film.id}
        value={start}
        does={does}
        read={read}
        enter={({ text }) => setStart(text)}
      />
      <Choice
        label="First hour"
        does={does}
        value={start}
        options={choices(
          [start, start],
          ["00", "01", "10"].map((hour) => {
            const text = `${hour}:00:00${isDrop ? ";" : ":"}00`;
            return [text, text];
          }),
        )}
        choose={setStart}
      />{" "}
      {leftOut(film.fps) > 0 && (
        <label>
          <input
            type="checkbox"
            data-do={does}
            checked={isDrop}
            onChange={({ target }) => setDrop(target.checked)}
          />{" "}
          Drop frame
        </label>
      )}
      <table>
        <thead>
          <tr>
            <th>Shot</th>
            <th>Starts</th>
            <th>Seconds</th>
            <th>Frames</th>
          </tr>
        </thead>
        <tbody>
          {frames?.shots.map(({ shot: id, first, frames: count }) => {
            const shot = shots.find((one) => one.id === id);
            const before = recount?.shots.find((one) => one.shot === id)?.before;
            return (
              <tr key={id}>
                <td>{shot?.number}</td>
                <td>{timecode(first, film.fps, start)}</td>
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
