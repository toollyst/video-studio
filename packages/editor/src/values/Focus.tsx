import { Choice } from "@kopfkino/ui";
import type { Engine } from "../bridge/engine.ts";
import { newId } from "../bridge/id.ts";
import type { Command, Outline } from "../bridge/messages.ts";
import { Do } from "../Do.tsx";
import { type Chosen, into } from "../move/layer.ts";
import { placementName } from "../names.ts";
import { useLastly } from "../use.ts";
import { targetsOf } from "./Facing.tsx";
import { Numbers, short, useTimeText } from "./Numbers.tsx";
import type { Now } from "./OverTime.tsx";

type Props = {
  engine: Engine | undefined;
  outline: Outline;
  placement: Outline["placements"][number];
  now: Now;
  layer?: Chosen | undefined;
  run: (command: Command) => Promise<boolean>;
};

const does = "camera.setFocus";
/** What stands there when it is no other thing. */
const FAR = "distance";

const meters = (x: number) => `${short(x, x < 10 ? 2 : x < 100 ? 1 : 0)} m`;

/** On what a camera is sharp, from where to where, and how that goes over to the next. */
export function Focus({ engine, outline, placement, now, layer, run }: Props) {
  const isHere = placement.scene === now.scene && now.moment !== undefined;
  const t = isHere ? (now.t ?? 0) : 0;
  const shot = isHere ? now.moment?.shot : undefined;
  const asks = into("camera.focus", { camera: placement.id, t, shot }, layer);
  const said = useLastly(engine, "camera.focus", asks);
  const textOf = useTimeText();
  if (!said || "refused" in said) return null;

  const { spans, distance, near, far } = said;
  const when = isHere ? now.moment?.when : { t };
  const of = { camera: placement.id };
  /** The one that counts most right now. */
  const main = spans.reduce(
    (one: (typeof spans)[number] | undefined, is) => (is.weight > (one?.weight ?? 0) ? is : one),
    undefined,
  );
  const set = (to: object) => {
    const ids = { take: newId("tk"), layer: newId("ly") };
    run({ name: does, args: { ...of, ...when, ...to, ...ids }, seenShot: shot } as Command);
  };
  return (
    <div data-focus={distance === null ? "all" : "one"}>
      <p>
        <Numbers
          as="length"
          labels={["Sharp at"]}
          values={[distance ?? Number.NaN]}
          show={(x) => short(x, 2)}
          min={0.01}
          does={does}
          seen={shot}
          args={([to], { ids }) => ({ ...of, ...when, distance: to, ...ids })}
        />{" "}
        <Choice
          label="On"
          does={does}
          value={main?.target ?? (distance === null ? "" : FAR)}
          options={[
            ...(distance === null ? [["", "Everything"] as [string, string]] : []),
            [FAR, "A distance"],
            ...targetsOf(outline, placement),
          ]}
          choose={(on) => on && set(on === FAR ? { distance: distance ?? 3 } : { target: on })}
        />{" "}
        <Do name="view.aim" given={{ with: "focus" }}>
          Press what is sharp
        </Do>
      </p>
      <p data-sharp>
        {distance === null || near === null
          ? "All is sharp."
          : `From ${meters(near)} ${far === null ? "on" : `to ${meters(far)}`} it looks sharp.`}
      </p>
      {spans.map(({ span, range, blend, target, distance }) => (
        <p key={span} data-span={span}>
          {range[0] === null ? "Always" : `From ${textOf(range[0])} on`}{" "}
          {target
            ? `on ${placementName(outline, target) || "something that is gone"}`
            : `at ${distance === null ? "a distance over time" : meters(distance)}`}
          {span > 0 && (
            <>
              {" "}
              <Numbers
                about={String(span)}
                as="span"
                labels={["takes"]}
                values={[blend]}
                min={0}
                does={does}
                args={([blend]) => ({ ...of, span, blend })}
              />
            </>
          )}{" "}
          <Do name="camera.deleteFocus" given={{ ...of, span }}>
            Delete
          </Do>
        </p>
      ))}
    </div>
  );
}
