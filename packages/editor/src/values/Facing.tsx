import { useState } from "react";
import type { Engine } from "../bridge/engine.ts";
import { newId } from "../bridge/id.ts";
import type { Args, Command, Outline } from "../bridge/messages.ts";
import { Choice } from "../Choice.tsx";
import { Do } from "../Do.tsx";
import { type Chosen, into } from "../move/layer.ts";
import { placementName } from "../names.ts";
import { useWatch } from "../use.ts";
import { Fields, numberIn } from "./Fields.tsx";
import { Angles } from "./Turned.tsx";

type Asked = Args["motion.setFacing"];
type Props = {
  engine: Engine | undefined;
  outline: Outline;
  placement: Outline["placements"][number];
  layer: Chosen | undefined;
  run: (command: Command) => Promise<boolean>;
};

export const LOOKS: [Asked["kind"], string][] = [
  ["stand", "As placed"],
  ["along", "Where it goes"],
  ["at", "At something"],
];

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
export function Direction({ engine, outline, placement, layer, run }: Props) {
  const { id } = placement;
  const moves = placement.moves && !placement.follows;
  const said = useWatch(engine, "motion.facing", into("motion.facing", { placement: id }, layer));
  const ways = useWatch(engine, "project.calc")?.ways;
  const is = said && "kind" in said ? said : undefined;
  /** "At something" was chosen, and not yet at what. */
  const [asks, setAsks] = useState(false);
  const [alone, setAlone] = useState(false);
  const set = (facing: Omit<Asked, "placement">) => {
    setAsks(false);
    const ids = { take: newId("tk"), layer: newId("ly") };
    return run({ name: "motion.setFacing", args: { placement: id, ...facing, ...ids } });
  };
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
          </>
        )}
      </p>
    </div>
  );
}
