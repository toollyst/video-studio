import type { Command, Outline, Point } from "../bridge/messages.ts";
import { Fields, numberIn } from "./Fields.tsx";
import { BELOW } from "./OverTime.tsx";

type Props = {
  placement: Outline["placements"][number];
  run: (command: Command) => Promise<boolean>;
};

const short = (x: number) => String(Math.round(x * 1000) / 1000 + 0);

/**
 * How it is turned, as three angles in degrees that stay as somebody gave them. With `alone` its
 * path stays as it is, and it always does when nobody touched `turn y`.
 */
export function Angles({ placement, alone, run }: Props & { alone: boolean }) {
  const { id, turn } = placement;
  const moves = placement.moves && !placement.follows;
  if (!turn) return <p>direction: not a fixed value</p>;
  const shown = turn.e.map(short);
  const enter = (texts: string[]) => {
    // One that was not touched stays as exact as it is.
    const e = texts.map((text, at) => (text === shown[at] ? turn.e[at] : numberIn(text))) as Point;
    const only = alone || (moves && texts[1] === shown[1]) ? { alone: true } : {};
    return run({ name: "placement.rotate", args: { placement: id, e, ...only } });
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
