import { useState } from "react";
import type { Engine } from "../bridge/engine.ts";
import { newId } from "../bridge/id.ts";
import type { Args, Command, Outline } from "../bridge/messages.ts";
import { Choice } from "../Choice.tsx";
import { Do } from "../Do.tsx";
import { type Chosen, into } from "../move/layer.ts";
import { placementName } from "../names.ts";
import { useWatch } from "../use.ts";
import { seconds } from "./Clock.tsx";
import { Fields, numberIn } from "./Fields.tsx";
import type { Now } from "./OverTime.tsx";
import { Angles } from "./Turned.tsx";

type Asked = Args["motion.setFacing"];
type Props = {
  engine: Engine | undefined;
  outline: Outline;
  placement: Outline["placements"][number];
  now: Now;
  layer: Chosen | undefined;
  run: (command: Command) => Promise<boolean>;
};

export const LOOKS: [Asked["kind"], string][] = [
  ["stand", "As placed"],
  ["along", "Where it goes"],
  ["at", "At something"],
];

/** Where something looks while its path has not begun. */
const EARLY: [string, string][] = [
  ["start", "As placed"],
  ["always", "Where it will go"],
];

const since = (t: number | null) => `Where it will go, from ${seconds(t ?? 0)} s on`;

/** All that something can look at: whatever else stands in its scene. */
export function targetsOf(
  outline: Outline | undefined,
  placement: Outline["placements"][number] | undefined,
): [id: string, name: string][] {
  if (!outline || !placement) return [];
  const { id, scene } = placement;
  const others = outline.placements.filter((one) => one.scene === scene && one.id !== id);
  return others.map((one) => [one.id, placementName(outline, one.id)]);
}

/** How it is turned by hand, and what else decides which way it looks. */
export function Direction({ engine, outline, placement, now, layer, run }: Props) {
  const { id } = placement;
  const moves = placement.moves && !placement.follows;
  const said = useWatch(engine, "motion.facing", into("motion.facing", { placement: id }, layer));
  const ways = useWatch(engine, "project.calc")?.ways;
  const is = said && "kind" in said ? said : undefined;
  /** "At something" was chosen, and not yet at what. */
  const [asks, setAsks] = useState(false);
  const [alone, setAlone] = useState(false);
  const { when = { t: 0 }, shot: seenShot } = now.moment ?? {};
  const set = (facing: Omit<Asked, "placement">, seen = {}) => {
    setAsks(false);
    const ids = { take: newId("tk"), layer: newId("ly") };
    const args = { placement: id, ...facing, ...ids };
    return run({ name: "motion.setFacing", args, ...seen } as Command);
  };
  const early = is?.along?.early;
  const target = is?.at?.target ?? "";
  const name = placementName(outline, target);
  const only = alone && moves;
  /** What turning it by hand does not do, because something else decides that. */
  let hidden: string | undefined;
  if (is?.kind === "at") {
    const looks = `It looks at ${name || "something"}:`;
    hidden =
      moves && !only
        ? `${looks} turn y turns only the path, turn x and z do not show`
        : `${looks} turning it does not show`;
  } else if (is?.kind === "along" && moves) {
    hidden = only
      ? "turn y does not show while it looks where it goes"
      : "It looks where it goes: turn y turns only the path";
    const way = ways?.find((way) => way.name === "facing");
    if (way && way.is < 3) {
      hidden += `. Turn x and z show only in the new way of "${way.title}" (Ways of calculating)`;
    }
  }
  const names: [string, string][] = [["", "…"], ...targetsOf(outline, placement)];
  return (
    <div data-facing={is?.kind}>
      <Angles placement={placement} alone={only} run={run} />
      {moves && (
        <Choice
          label="Turn y turns"
          does="placement.rotate"
          value={alone ? "alone" : "whole"}
          options={[
            ["whole", "the whole path"],
            ["alone", "only the thing"],
          ]}
          choose={(how) => setAlone(how === "alone")}
        />
      )}{" "}
      {hidden}
      <p>
        <Choice
          label="Looks"
          does="motion.setFacing"
          value={asks ? "at" : (is?.kind ?? "stand")}
          options={LOOKS}
          choose={(kind) => (kind === "at" ? setAsks(true) : set({ kind: kind as Asked["kind"] }))}
        />{" "}
        {(asks || is?.kind === "at") && (
          <Choice
            label="At"
            does="motion.setFacing"
            value={asks || is?.targetGone ? "" : target}
            options={names}
            choose={(target) => target && set({ kind: "at", target })}
          />
        )}
        {!asks && is?.targetGone && " gone, still looks where it was"}
        {!asks && is?.along && (
          <>
            <Fields
              labels={["Turns over"]}
              values={[String(is.along.reach)]}
              does="motion.setFacing"
              enter={([text = ""]) => set({ kind: "along", reach: numberIn(text) })}
            />
            m{" "}
            <Do
              name="motion.setFacing"
              aria-pressed={is.along.backwards}
              onClick={() => set({ kind: "along", backwards: !is.along?.backwards })}
            >
              Backwards
            </Do>{" "}
            <Do
              name="motion.setFacing"
              aria-pressed={is.along.tilt}
              onClick={() => set({ kind: "along", tilt: !is.along?.tilt })}
            >
              Tilts uphill
            </Do>
            {!moves && " It has no path yet"}
            {early && (
              <>
                {" "}
                <Choice
                  label="Before it starts"
                  does="motion.setFacing"
                  value={early}
                  options={early === "here" ? [...EARLY, ["here", since(is.along.from)]] : EARLY}
                  choose={(how) =>
                    how !== "here" && set({ kind: "along", early: how as Asked["early"] })
                  }
                />{" "}
                {now.scene === placement.scene && (
                  <Do
                    name="motion.setFacing"
                    onClick={() => set({ kind: "along", early: "here", ...when }, { seenShot })}
                  >
                    Looks there from here on
                  </Do>
                )}
              </>
            )}
          </>
        )}
      </p>
    </div>
  );
}
