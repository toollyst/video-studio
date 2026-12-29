import { Choice } from "@kopfkino/ui";
import { useState } from "react";
import type { Engine } from "../bridge/engine.ts";
import { newId } from "../bridge/id.ts";
import type { Args, Command, Outline, ValueOverTime } from "../bridge/messages.ts";
import { Do } from "../Do.tsx";
import { type Chosen, into } from "../move/layer.ts";
import { placementName } from "../names.ts";
import { useWatch } from "../use.ts";
import { useLayerName, useStillTime } from "./Covered.tsx";
import { Numbers, useTimeText } from "./Numbers.tsx";
import type { Now } from "./OverTime.tsx";
import { ValueRows } from "./ValueRows.tsx";

type Asked = Args["motion.setFacing"];
type Props = {
  engine: Engine | undefined;
  outline: Outline;
  placement: Outline["placements"][number];
  entity: Outline["entities"][number];
  layer: Chosen | undefined;
  now: Now;
  rows: ValueOverTime[];
  run: (command: Command) => Promise<boolean>;
};

export const LOOKS: [Asked["kind"], string][] = [
  ["stand", "As placed"],
  ["along", "Where it goes"],
  ["at", "At something"],
];

/** The same as the first one, when another layer says where it looks. */
const NOTHING = "Nothing in this layer";

/** Where something looks while its path has not begun. */
const EARLY: [string, string][] = [
  ["start", "As placed"],
  ["always", "Where it will go"],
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

/** Makes it its own mirror image along one of its axes, which no hand does by chance. */
function Flip({ placement: { id, s } }: Pick<Props, "placement">) {
  if (!s) return null;
  return (
    <p>
      Flip{" "}
      {(["x", "y", "z"] as const).map((axis, at) => {
        const other = s.map((x, i) => (i === at ? -x : x)) as typeof s;
        return (
          <Do
            key={axis}
            name="placement.scale"
            aria-label={`Flip ${axis}`}
            aria-pressed={(s[at] ?? 1) < 0}
            given={{ placement: id, s: other }}
          >
            {axis}
          </Do>
        );
      })}
    </p>
  );
}

/** What the head of a camera looks at now, whichever way that is turned itself. */
function useHead(engine: Engine | undefined, placement: string, t: number | undefined) {
  const said = useWatch(t === undefined ? undefined : engine, "camera.explain", { placement, t });
  const levels = said && "levels" in said ? said.levels : [];
  const head = levels.find(({ level, counts }) => level === "head" && counts);
  const now = head?.spans.filter(({ weight }) => weight > 0) ?? [];
  return now.length > 0 && now.every(({ kind }) => kind === "look") ? now.at(-1) : undefined;
}

/** How it is turned by hand, and what else decides which way it looks. */
export function Direction(props: Props) {
  const { engine, outline, entity, placement, layer, now, rows, run } = props;
  const { id } = placement;
  const moves = placement.moves && !placement.follows;
  const t = useStillTime(now.t);
  const asked = { placement: id, t };
  const said = useWatch(engine, "motion.facing", into("motion.facing", asked, layer));
  const ways = useWatch(engine, "project.calc")?.ways;
  const is = said && "kind" in said ? said : undefined;
  // Another layer can decide, and then that is what is seen.
  const by = is && (is.coveredBy ?? (is.kind === "stand" ? is.decides : null));
  const other = useWatch(by ? engine : undefined, "motion.facing", { ...asked, into: by });
  const seen = by && other && "kind" in other ? other : is;
  const byName = useLayerName(engine, id, t, by);
  const head = useHead(entity.kind === "camera" ? engine : undefined, id, t);
  /** "At something" was chosen, and not yet at what. */
  const [asks, setAsks] = useState(false);
  const textOf = useTimeText();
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
  const only = alone && moves;
  /** What turning it by hand does not do, because something else decides that. */
  let hidden: string | undefined;
  const looksAt = (id: string | null | undefined) =>
    placementName(outline, id ?? "") || "something";
  if (head || seen?.kind === "at") {
    const looks = head
      ? `Its head looks at ${looksAt(head.target)}:`
      : `It looks at ${looksAt(seen?.at?.target)}:`;
    hidden =
      moves && !only
        ? `${looks} turn y turns only the path, turn x and z do not show`
        : `${looks} turning it does not show`;
  } else if (seen?.kind === "along" && moves) {
    hidden = only
      ? "turn y does not show while it looks where it goes"
      : "It looks where it goes: turn y turns only the path";
    const way = ways?.find((way) => way.name === "facing");
    if (way && way.is < 3) {
      hidden += `. Turn x and z show only in the new way of "${way.title}" (Ways of calculating)`;
    }
  }
  const looksNow = seen?.kind === "at" ? `At ${looksAt(seen.at?.target)}` : "Where it goes";
  const names: [string, string][] = [["", "…"], ...targetsOf(outline, placement)];
  return (
    <div data-facing={is?.kind}>
      <ValueRows
        kind="placement"
        {...{ engine, now }}
        of={{ id, entity, placement, rows, alone: only }}
      />
      <Flip placement={placement} />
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
          options={is?.kind === "stand" && by ? [["stand", NOTHING], ...LOOKS.slice(1)] : LOOKS}
          choose={(kind) => (kind === "at" ? setAsks(true) : set({ kind: kind as Asked["kind"] }))}
        />{" "}
        {by && !asks && (
          <span data-covered-by={by}>
            {is?.coveredBy
              ? `${byName} covers it: ${looksNow}`
              : `${looksNow}, from ${byName}`}{" "}
          </span>
        )}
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
            <Numbers
              about={layer?.id}
              as="length"
              labels={["Turns over"]}
              values={[is.along.reach]}
              min={0}
              does="motion.setFacing"
              args={([reach], { ids }) => ({ placement: id, kind: "along", reach, ...ids })}
            />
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
                  options={
                    early === "here"
                      ? [
                          ...EARLY,
                          ["here", `Where it will go, from ${textOf(is.along.from ?? 0)} on`],
                        ]
                      : EARLY
                  }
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
