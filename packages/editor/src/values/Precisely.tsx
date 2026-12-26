import { Choice } from "@kopfkino/ui";
import { useState } from "react";
import type { Engine } from "../bridge/engine.ts";
import { newId } from "../bridge/id.ts";
import type { Args, Command, Outline, ValueOverTime } from "../bridge/messages.ts";
import { FLICKS_PER_SECOND } from "../bridge/time.ts";
import { Do } from "../Do.tsx";
import { type Chosen, into } from "../move/layer.ts";
import { byId } from "../names.ts";
import { useWatch } from "../use.ts";
import { FIXED, KEYED, Numbers } from "./Numbers.tsx";
import type { Now } from "./OverTime.tsx";
import { numbersNow } from "./value.ts";

type Order = NonNullable<Args["placement.rotate"]["order"]>;
type Props = {
  engine: Engine | undefined;
  placement: Outline["placements"][number];
  layer: Chosen | undefined;
  rows: ValueOverTime[];
  now: Now;
  run: (command: Command) => Promise<boolean>;
};

const ORDERS: Order[] = ["XYZ", "XZY", "YXZ", "YZX", "ZXY", "ZYX"];
/** Other tools have the same letters the other way around, so it says which one is outside. */
const nameOf = ([a, b, c]: string) => `${a} outside, ${b}, ${c} inside (${a}${b}${c})`;

/** The three angles at the moment on screen, each with its own keys, and their order. */
export function Precisely(props: Props) {
  const [open, setOpen] = useState(false);
  return (
    <details onToggle={({ currentTarget }) => setOpen(currentTarget.open)}>
      <summary data-do="motion.gimbal">Precisely</summary>
      {open && <Turning {...props} />}
    </details>
  );
}

function Turning({ engine, placement, layer, rows, now, run }: Props) {
  const { id, turn, moves } = placement;
  const { t } = now;
  const asked = into("motion.gimbal", { placement: id, t: t ?? 0 }, layer);
  const said = useWatch(t === undefined ? undefined : engine, "motion.gimbal", asked);
  if (!turn) return <p>direction: not a fixed value</p>;
  const { when = { t: 0 }, shot: seenShot } = now.moment ?? {};
  /** "Over time" can be pressed just before a number is typed, and `rows` only come after that. */
  const hasKeys = async (is: string) => {
    const all = await engine?.ask(
      "value.overTime",
      into("value.overTime", { of: id, t: t ?? 0 }, layer),
    );
    return all && "all" in all && all.all.some(({ field, keys }) => field === is && keys !== null);
  };
  /** Another angle can have been typed just before. */
  const anglesNow = () =>
    byId(engine?.watch("project.outline").value?.placements ?? [], id)?.turn?.e ?? turn.e;
  const axes = ["x", "y", "z"].map((axis, at) => {
    const row = rows.find(({ field }) => field === `turn.${axis}`);
    const has = row?.keys != null;
    const is = has && typeof row?.value === "number" ? row.value : (turn.e[at] ?? 0);
    // Without a number it begins as it is, or with nothing in a layer that adds.
    const begin = () => {
      const ids = { take: newId("tk"), layer: newId("ly") };
      const args = { of: id, ...when, field: `turn.${axis}`, ...ids };
      return run({ name: "motion.setValueKey", args, seenShot } as Command);
    };
    return (
      <div key={axis}>
        <Numbers
          about={now.about}
          ask={async () => (has ? numbersNow(engine, now, id, `turn.${axis}`) : undefined)}
          as="angle"
          labels={[`Precise turn ${axis}`]}
          values={[is]}
          mark={has ? KEYED : FIXED}
          does={has ? "motion.setValueKey" : "placement.rotate"}
          now={async () =>
            (await hasKeys(`turn.${axis}`)) ? "motion.setValueKey" : "placement.rotate"
          }
          seen={seenShot}
          args={([v = 0], { does, ids }) => {
            if (does === "motion.setValueKey")
              return { of: id, ...when, field: `turn.${axis}`, v, ...ids };
            const only = moves && axis !== "y" ? { alone: true } : {};
            return { placement: id, e: anglesNow().with(at, v), ...only };
          }}
        />
        {!has && (
          <Do name="motion.setValueKey" aria-label={`Turn ${axis} over time`} onClick={begin}>
            Over time
          </Do>
        )}
      </div>
    );
  });
  const seen = said && "order" in said ? said : undefined;
  const worst = seen?.worstAt ?? undefined;
  const percent = (much: number) => String(Math.round(much));
  const why = new Set(rows.flatMap(({ field, say }) => (field.startsWith("turn.") && say) || []));
  return (
    <>
      {axes}
      <Choice
        label="Order of turning"
        does="motion.setRotationOrder"
        value={seen?.order ?? turn.order}
        options={ORDERS.map((order) => [order, nameOf(order)])}
        choose={(order) => {
          const args = { placement: id, order: order as Order };
          run({ name: "motion.setRotationOrder", args });
        }}
      />{" "}
      {seen && (
        <span data-overlap>
          Axes overlap {percent(seen.now)}
          {worst !== undefined && (
            <>
              , at most {percent(seen.worst)} at{" "}
              <Do name="view.time" onClick={() => now.toSeconds(worst / FLICKS_PER_SECOND)}>
                {(worst / FLICKS_PER_SECOND).toFixed(1)} s
              </Do>
            </>
          )}
        </span>
      )}
      {[...why].map((say) => (
        <p key={say}>{say}</p>
      ))}
    </>
  );
}
