import { use, useState } from "react";
import type { Engine } from "../bridge/engine.ts";
import type { Command, Outline } from "../bridge/messages.ts";
import { Do } from "../Do.tsx";
import { useWatch } from "../use.ts";
import { CellsContext } from "../values/cells.ts";
import { brief, Numbers, useTimeText } from "../values/Numbers.tsx";
import type { Now } from "../values/OverTime.tsx";

type Props = {
  engine: Engine | undefined;
  scene: Outline["scenes"][number];
  now: Now;
};

/** How dark it is where the things of a scene are near each other. */
export function Corners({ engine, scene, now }: Props) {
  const cells = use(CellsContext);
  const timeText = useTimeText();
  const isHere = now.scene === scene.id && now.moment !== undefined;
  const t = isHere ? (now.t ?? 0) : 0;
  const next = useWatch(engine, "scene.corners", { scene: scene.id, t });
  // Until the answer for another moment is there, the fields stay with what somebody types.
  const [last, setLast] = useState(next);
  if (next && next !== last) setLast(next);
  const said = next ?? last;
  if (!said || "refused" in said) return null;

  const { reach, amount, keys } = said;
  const does = "scene.setCorners";
  const runs = keys.length > 0;
  const moment = isHere ? now.moment?.when : { t };
  const when = runs ? moment : undefined;
  const seen = isHere && runs ? now.moment?.shot : undefined;
  const run = (to: object, seenShot?: string) =>
    void cells?.run({ name: does, args: { scene: scene.id, ...to }, seenShot } as Command);
  const field = (label: string, name: "reach" | "amount", how: object) => (
    <Numbers
      as="number"
      min={0}
      about={now.about}
      show={(x) => brief(x, 2)}
      {...how}
      labels={[label]}
      values={[said[name]]}
      does={does}
      seen={seen}
      args={([to]) => ({ scene: scene.id, ...when, [name]: to })}
    />
  );
  return (
    <div data-corners>
      <p>
        {field("Dark corners", "amount", { step: 0.05, max: 10 })}{" "}
        {field("They reach", "reach", { step: 0.05, as: "length" })}{" "}
        <Do name="scene.resetCorners" given={{ scene: scene.id }}>
          As at first
        </Do>
      </p>
      <label>
        <input
          type="checkbox"
          data-do={does}
          checked={runs}
          onChange={({ target }) =>
            target.checked
              ? run({ amount, ...moment }, isHere ? now.moment?.shot : undefined)
              : run({ reach, amount })
          }
        />
        The corners change over time
      </label>
      {runs && (
        <ul aria-label="Corners of the scene">
          {keys.map((key) => (
            <li key={key.t}>
              {timeText(key.t)}:{" "}
              {[
                key.amount !== null && brief(key.amount, 2),
                key.reach !== null && `${brief(key.reach, 2)} m`,
              ]
                .filter(Boolean)
                .join(", ")}{" "}
              <Do name="scene.resetCorners" given={{ scene: scene.id, t: key.t }}>
                Take out
              </Do>
            </li>
          ))}
        </ul>
      )}
    </div>
  );
}
