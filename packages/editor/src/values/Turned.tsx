import { anglesOf, turnOf } from "../angles.ts";
import type { Command, Outline } from "../bridge/messages.ts";
import { Fields, numberIn } from "./Fields.tsx";

type Props = {
  placement: Outline["placements"][number];
  run: (command: Command) => Promise<boolean>;
};

const short = (x: number) => String(Math.round(x * 1000) / 1000 + 0);

/** How it is turned, as three angles in degrees. */
export function Angles({ placement: { id, q, moves }, run }: Props) {
  if (!q) return <p>direction: not a fixed value</p>;
  const angles = anglesOf(q);
  const shown = angles.map(short);
  // One that was not touched stays as exact as it is.
  const exact = (text: string, at: number) => (text === shown[at] ? angles[at] : numberIn(text));
  const enter = (texts: string[]) => {
    const typed = texts.map(exact);
    // Nothing would become 0 in the calculation.
    const q = turnOf(typed.map((x) => x ?? Number.NaN));
    return run({ name: "placement.rotate", args: { placement: id, q } });
  };
  return (
    <p>
      <Fields
        labels={["turn x", "turn y", "turn z"]}
        values={shown}
        does="placement.rotate"
        enter={enter}
      />
      {moves && "turns the whole path"}
    </p>
  );
}

/** How many times bigger it is. One number when it is the same in all directions. */
export function Size({ placement: { id, s }, run }: Props) {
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
