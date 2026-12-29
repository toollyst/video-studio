import { useState } from "react";
import type { Engine } from "../bridge/engine.ts";
import { newId } from "../bridge/id.ts";
import type { Command, Outline, ValueOverTime } from "../bridge/messages.ts";
import { Do } from "../Do.tsx";
import { type Chosen, into } from "../move/layer.ts";
import { byId } from "../names.ts";
import { Covered } from "./Covered.tsx";
import { FIXED, KEYED, Numbers, short } from "./Numbers.tsx";
import type { Now } from "./OverTime.tsx";
import { hasKeysNow, numbersNow } from "./value.ts";

type Props = {
  engine: Engine | undefined;
  placement: Outline["placements"][number];
  layer: Chosen | undefined;
  rows: ValueOverTime[];
  now: Now;
  run: (command: Command) => Promise<boolean>;
};

/** Where it is along each axis at the moment on screen, each with its own keys, or as a path. */
export function PerAxis({ engine, placement, layer, rows, now, run }: Props) {
  const { id, p, moves } = placement;
  const [tried, setTried] = useState<{ of: ValueOverTime[]; said: string }>();
  const all = rows.filter(({ field }) => field.startsWith("place."));
  if (!p || all.length < 3) return null;
  const { when = { t: 0 }, shot: seenShot } = now.moment ?? {};
  // A path, or something that it follows, says all three at once.
  const why = all.find(({ say }) => say)?.say;
  const has = all.some(({ keys }) => keys !== null);
  /** Another axis can have been typed just before. */
  const placeNow = () => byId(engine?.watch("project.outline").value?.placements ?? [], id)?.p ?? p;
  const axes = all.map((is, at) => {
    const { field, value, keys } = is;
    const axis = field.at(-1) ?? "";
    const begin = () => {
      const args = { of: id, ...when, field, take: newId("tk"), layer: newId("ly") };
      return run({ name: "motion.setValueKey", args, seenShot } as Command);
    };
    return (
      <div key={field}>
        <Numbers
          about={now.about}
          ask={async () => (keys ? numbersNow(engine, now, id, field) : undefined)}
          as="length"
          show={short}
          labels={[`Precise place ${axis}`]}
          values={[keys && typeof value === "number" ? value : (p[at] ?? 0)]}
          mark={keys ? KEYED : FIXED}
          does={keys ? "motion.setValueKey" : "placement.move"}
          now={async () =>
            (await hasKeysNow(engine, now, id, field)) ? "motion.setValueKey" : "placement.move"
          }
          seen={seenShot}
          args={([v = 0], { does, ids }) =>
            does === "motion.setValueKey"
              ? { of: id, ...when, field, v, ...ids }
              : { placement: id, p: placeNow().with(at, v) }
          }
        />{" "}
        <Covered {...{ engine, is }} placement={id} t={now.t} />
        {!keys && (
          <Do name="motion.setValueKey" aria-label={`Place ${axis} over time`} onClick={begin}>
            Over time
          </Do>
        )}
      </div>
    );
  });
  const change = (name: "motion.toAxes" | "motion.toPath") =>
    run({ name, args: into(name, { placement: id }, layer) } as Command);
  const attempt = async () => {
    const as = has ? "path" : "axes";
    const said = await engine?.ask(
      "motion.tryAs",
      into("motion.tryAs", { placement: id, as }, layer),
    );
    if (!said) return;
    if ("refused" in said) return setTried({ of: rows, said: said.refused.say });
    const [mm, degrees] = [said.most.m * 1000, said.most.degrees].map((x) => x.toFixed(2));
    setTried({ of: rows, said: `${said.keys} keys, at most ${mm} mm and ${degrees}° away` });
  };
  return (
    <>
      {why ? <p>{why}</p> : axes}
      {(moves || has) && (
        <p>
          {has ? (
            <Do name="motion.toPath" onClick={() => change("motion.toPath")}>
              As a path
            </Do>
          ) : (
            <Do name="motion.toAxes" onClick={() => change("motion.toAxes")}>
              Each axis alone
            </Do>
          )}{" "}
          <Do name="motion.tryAs" onClick={attempt}>
            How close?
          </Do>{" "}
          {tried?.of === rows && <span role="status">{tried.said}</span>}
        </p>
      )}
    </>
  );
}
