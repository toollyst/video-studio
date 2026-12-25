import { anglesOf, turnOf } from "../angles.ts";
import type { Command, Outline, Point, Turn } from "../bridge/messages.ts";
import { Fields, numberIn } from "./Fields.tsx";
import { BELOW } from "./OverTime.tsx";

type Props = {
  placement: Outline["placements"][number];
  run: (command: Command) => Promise<boolean>;
};

const short = (x: number) => String(Math.round(x * 1000) / 1000 + 0);

/** Three angles in degrees, short enough to read, and the turn that new ones make. */
export function turning(q: Turn | null | undefined) {
  const angles = q ? anglesOf(q) : [];
  const shown = angles.map(short);
  // One that was not touched stays as exact as it is.
  const exact = (text: string, at: number) => (text === shown[at] ? angles[at] : numberIn(text));
  return { shown, say: (texts: string[]) => turnOf(texts.map(exact) as Point) };
}

/**
 * How it is turned, as three angles in degrees. With `alone` its path stays as it is, and it
 * always does when nobody touched `turn y`.
 */
export function Angles({ placement: { id, q, moves }, alone, run }: Props & { alone: boolean }) {
  if (!q) return <p>direction: not a fixed value</p>;
  const { shown, say } = turning(q);
  const enter = (texts: string[]) => {
    const q = say(texts);
    const only = alone || (moves && texts[1] === shown[1]) ? { alone: true } : {};
    return run({ name: "placement.rotate", args: { placement: id, q, ...only } });
  };
  return (
    <Fields
      labels={["turn x", "turn y", "turn z"]}
      values={shown}
      does="placement.rotate"
      enter={enter}
    />
  );
}

/** How many times bigger it is. One number when it is the same in all directions. */
export function Size({ placement: { id, s }, changes, run }: Props & { changes: boolean }) {
  if (changes) return <p>size: {BELOW}</p>;
  if (!s) return <p>size: not a fixed value</p>;
  if (s.some((x) => x !== s[0])) return <p>size {s.join(", ")}</p>;
  return (
    <p>
      <Fields
        labels={["size"]}
        values={[String(s[0])]}
        does="placement.scale"
        enter={([text = ""]) => {
          const x = numberIn(text);
          return run({ name: "placement.scale", args: { placement: id, s: [x, x, x] } });
        }}
      />
    </p>
  );
}
