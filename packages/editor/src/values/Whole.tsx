import { useState } from "react";
import { newId } from "../bridge/id.ts";
import type { Command, Name, Outline } from "../bridge/messages.ts";
import { flicks } from "../bridge/time.ts";
import { Choice } from "../Choice.tsx";
import { Do } from "../Do.tsx";
import { byId, placementName } from "../names.ts";
import { targetsOf } from "./Facing.tsx";
import { Fields, numberIn } from "./Fields.tsx";
import type { Now } from "./OverTime.tsx";

type Props = {
  outline: Outline;
  placement: Outline["placements"][number];
  /** Whether anything about it changes with time. */
  moves: boolean;
  /** The one whose motion was copied. Only the page knows that. */
  copied: string | undefined;
  copy: (id: string) => void;
  now: Now;
  run: (command: Command) => Promise<boolean>;
};
// The first ones are usual, and nobody has to say them.
const WHERE: [string, string][] = [
  ["", "start here"],
  ["keep", "same place"],
];
const AXES: [string, string][] = [
  ["", "x"],
  ["y", "y"],
  ["z", "z"],
];

/** What can be done with all that moves something at once. */
export function Whole({ outline, placement: one, moves, copied, copy, now, run }: Props) {
  const [axis, setAxis] = useState("");
  const [where, setWhere] = useState("");
  const [onto, setOnto] = useState<string[]>([]);
  const placement = one.id;
  const from = byId(outline.placements, copied)?.id;
  if (!moves && !from) return null;
  const others = targetsOf(outline, one);
  const to = onto.filter((id) => others.some(([other]) => other === id));
  const tell = (name: Name, args: object) => run({ name, args } as Command);
  const paste = (to: string[], place: string) => () =>
    tell("motion.paste", { from, to, ...(place && { place }), seed: newId("sd") });
  const { when, shot: seenShot } = now.moment ?? {};
  const stay = () =>
    run({ name: "motion.clear", args: { placement, keep: "now", ...when }, seenShot } as Command);
  return (
    <fieldset aria-label="Whole motion">
      <legend>Whole motion</legend>
      {moves && (
        <Do name="motion.paste" onClick={() => copy(placement)}>
          Copy motion
        </Do>
      )}{" "}
      {from && <span>Copied: {placementName(outline, from)}</span>}
      {from && from !== placement && (
        <p>
          <Do name="motion.paste" onClick={paste([placement], "")}>
            Paste: start here
          </Do>{" "}
          <Do name="motion.paste" onClick={paste([placement], "keep")}>
            Paste: same place
          </Do>
        </p>
      )}
      {from === placement && others.length > 0 && (
        <p>
          {others.map(([id, name]) => (
            <label key={id}>
              <input
                type="checkbox"
                data-do="motion.paste"
                aria-label={`Onto ${name}`}
                checked={to.includes(id)}
                onChange={({ target }) =>
                  setOnto(target.checked ? [...to, id] : to.filter((is) => is !== id))
                }
              />
              {name}{" "}
            </label>
          ))}
          <Choice
            label="They"
            does="motion.paste"
            value={where}
            options={WHERE}
            choose={setWhere}
          />{" "}
          <Do
            name="motion.paste"
            off={to.length ? undefined : "Choose some of them first"}
            onClick={paste(to, where)}
          >
            Paste onto these
          </Do>
        </p>
      )}
      {moves && (
        <>
          <p>
            <Do name="motion.reverse" onClick={() => tell("motion.reverse", { placement })}>
              Reverse
            </Do>{" "}
            <Do
              name="motion.mirror"
              onClick={() => tell("motion.mirror", { placement, ...(axis && { axis }) })}
            >
              Mirror left and right
            </Do>{" "}
            <Choice
              label="Along"
              does="motion.mirror"
              value={axis}
              options={AXES}
              choose={setAxis}
            />
          </p>
          <p>
            <Fields
              labels={["Length %"]}
              values={["100"]}
              does="motion.stretch"
              enter={([text = ""]) =>
                tell("motion.stretch", { placement, rate: numberIn(text) / 100 })
              }
            />
            <Fields
              labels={["Motion later by"]}
              values={["0"]}
              does="motion.shift"
              enter={([text = ""]) =>
                tell("motion.shift", { placement, by: flicks(numberIn(text)) })
              }
            />
            s
          </p>
          <p>
            <Do name="motion.clear" off={when ? undefined : "Another scene is seen"} onClick={stay}>
              Clear: stay here
            </Do>{" "}
            <Do
              name="motion.clear"
              onClick={() => tell("motion.clear", { placement, keep: "start" })}
            >
              Clear: back to the start
            </Do>
          </p>
        </>
      )}
    </fieldset>
  );
}
