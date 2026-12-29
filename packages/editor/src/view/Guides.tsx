import { Choice } from "@kopfkino/ui";
import type { Guiding } from "./guiding.ts";

const RATIOS = ["1.43", "16:9", "1.85", "2.39", "4:3", "1:1", "9:16"];
const COLORS = ["#fd4", "#4df"];
/** What every screen shows of a picture, and where letters are safe (EBU R 95). */
const SAFE = [0.93, 0.9];

/** The ratio that `16:9`, `2.39` or `1920/800` means, or nothing. */
export function ratioOf(text: string): number | undefined {
  const [, wide, high = "1"] = /^\s*(\d*\.?\d+)\s*(?:[:/x×]\s*(\d*\.?\d+)\s*)?$/.exec(text) ?? [];
  const ratio = Number(wide) / Number(high);
  return ratio >= 0.05 && ratio <= 20 ? ratio : undefined;
}

/** The largest frame of this ratio in the middle of a picture: x, y, width and height. */
export function frameIn([wide, high]: [number, number], ratio: number) {
  const [w, h] = wide / high > ratio ? [high * ratio, high] : [wide, wide / ratio];
  return { x: (wide - w) / 2, y: (high - h) / 2, width: w, height: h };
}

type LinesProps = { guides: Guiding; size: [number, number] };

/** The lines themselves. */
export function Guides({ guides, size: [wide, high] }: LinesProps) {
  const one = Math.max(wide, high) / 1000;
  const line = (x1: number, y1: number, x2: number, y2: number) => (
    <line key={`${x1} ${y1} ${x2} ${y2}`} {...{ x1, y1, x2, y2 }} />
  );
  const part = (much: number) => frameIn([wide * much, high * much], wide / high);
  return (
    <svg className="guides" viewBox={`0 0 ${wide} ${high}`} data-guides aria-hidden="true">
      <g stroke="#fff" strokeOpacity={0.6} strokeWidth={one} fill="none">
        {guides.thirds &&
          [1 / 3, 2 / 3].flatMap((at) => [
            line(wide * at, 0, wide * at, high),
            line(0, high * at, wide, high * at),
          ])}
        {guides.middle && (
          <g data-guide="middle">
            {line(wide / 2 - 30 * one, high / 2, wide / 2 + 30 * one, high / 2)}
            {line(wide / 2, high / 2 - 30 * one, wide / 2, high / 2 + 30 * one)}
          </g>
        )}
        {guides.safe &&
          SAFE.map((much) => {
            const { width, height } = part(much);
            const [x, y] = [(wide - width) / 2, (high - height) / 2];
            return <rect key={much} data-guide="safe" {...{ x, y, width, height }} />;
          })}
      </g>
      {guides.frames.map((text, at) => {
        const ratio = ratioOf(text);
        if (!ratio) return null;
        const is = frameIn([wide, high], ratio);
        const color = COLORS[at % 2];
        return (
          <g key={text} data-guide={text}>
            <rect {...is} stroke={color} strokeWidth={2 * one} fill="none" />
            <text x={is.x + 8 * one} y={is.y + 24 * one} fontSize={20 * one} fill={color}>
              {text}
            </text>
          </g>
        );
      })}
    </svg>
  );
}

type ChoicesProps = Guiding & { change: (to: Partial<Guiding>) => void };

/** Which of them are there. */
export function GuideChoices({ thirds, middle, safe, frames, change }: ChoicesProps) {
  const box = (label: string, name: "thirds" | "middle" | "safe", checked: boolean) => (
    <label>
      <input
        type="checkbox"
        data-do="view.setGuides"
        checked={checked}
        onChange={() => change({ [name]: !checked })}
      />
      {label}{" "}
    </label>
  );
  const frame = (label: string, at: 0 | 1) => {
    const now = frames[at] ?? "";
    const all = now === "" || RATIOS.includes(now) ? RATIOS : [...RATIOS, now];
    return (
      <Choice
        label={label}
        does="view.setGuides"
        value={now}
        options={[["", "None"], ...all.map((is): [string, string] => [is, is])]}
        choose={(is) => {
          const next = at === 0 ? [is, frames[1] ?? ""] : [frames[0] ?? "", is];
          change({ frames: [...new Set(next)].filter((one) => one !== "") });
        }}
      />
    );
  };
  return (
    <>
      {box("Thirds", "thirds", thirds)}
      {box("Middle of it", "middle", middle)}
      {box("Safe areas", "safe", safe)}
      {frame("Also as", 0)} {frames.length > 0 && frame("and as", 1)}{" "}
    </>
  );
}
