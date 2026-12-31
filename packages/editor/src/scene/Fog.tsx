import { use, useState } from "react";
import type { Engine } from "../bridge/engine.ts";
import type { Color, Command, Outline } from "../bridge/messages.ts";
import { ColorField } from "../ColorField.tsx";
import { Do } from "../Do.tsx";
import { defaults } from "../defaults/defaults.ts";
import { useWatch } from "../use.ts";
import { CellsContext } from "../values/cells.ts";
import { brief, Numbers, useTimeText } from "../values/Numbers.tsx";
import type { Now } from "../values/OverTime.tsx";

type Props = {
  engine: Engine | undefined;
  scene: Outline["scenes"][number];
  now: Now;
};

/** What is lost on each meter for so far as one sees, as the engine counts it. */
const SIGHT = 3.912;
const far = (sight: number) => `${brief(sight, sight < 10 ? 2 : 0)}`;

/** The fog of a scene: how far one sees in it, how high it is, and its color. */
export function Fog({ engine, scene, now }: Props) {
  const cells = use(CellsContext);
  const timeText = useTimeText();
  const isHere = now.scene === scene.id && now.moment !== undefined;
  const t = isHere ? (now.t ?? 0) : 0;
  const next = useWatch(engine, "scene.fog", { scene: scene.id, t });
  // Until the answer for another moment is there, the fields stay with what somebody types.
  const [last, setLast] = useState(next);
  if (next && next !== last) setLast(next);
  const said = next ?? last;
  if (!said || "refused" in said) return null;

  const { is, density, sight, height, falloff, start, sunGlow, max, dims, ahead, color, keys } =
    said;
  const does = "scene.setFog";
  const runs = keys.length > 0;
  const moment = isHere ? now.moment?.when : { t };
  const when = runs ? moment : undefined;
  const seen = isHere && runs ? now.moment?.shot : undefined;
  const its = (to: object) => ({ scene: scene.id, ...when, ...to });
  const run = (name: string, to: object, seenShot?: string) =>
    void cells?.run({ name, args: { scene: scene.id, ...to }, seenShot } as Command);
  const check = (says: string, checked: boolean, set: (to: boolean) => void) => (
    <label>
      <input
        type="checkbox"
        data-do={does}
        checked={checked}
        onChange={({ target }) => set(target.checked)}
      />
      {says}
    </label>
  );
  const field = (label: string, value: number, name: string, how: object) => (
    <Numbers
      as="number"
      step={0.1}
      min={0}
      about={now.about}
      show={(x) => brief(x, 2)}
      {...how}
      labels={[label]}
      values={[value]}
      does={does}
      seen={seen}
      args={([to]) => its({ [name]: to })}
    />
  );
  return (
    <div data-fog>
      {check("Fog", is, (to) => run(to ? does : "scene.deleteFog", {}))}
      {is && (
        <>
          <p>
            <Numbers
              as="length"
              step={Math.max((sight ?? 1000) / 100, 0.01)}
              min={0.4}
              about={now.about}
              labels={["One sees"]}
              values={[sight ?? Number.NaN]}
              empty
              hint="Without a number one sees without end"
              show={far}
              does={does}
              seen={seen}
              args={([to = Number.NaN]) => its({ sight: Number.isNaN(to) ? null : to })}
            />{" "}
            {field("It begins after", start, "start", { as: "length" })}{" "}
            {field("It hides at most", max, "max", { step: 0.01, max: 1 })}{" "}
            {field("It takes from lights", dims, "dims", { unit: "times", max: 1000 })}
          </p>
          <p>
            {falloff !== null && (
              <>
                {field("As thick up to", height, "height", {
                  as: "length",
                  unit: "m up",
                  min: -1e5,
                })}{" "}
                {field("Half of it after", falloff, "falloff", {
                  as: "length",
                  unit: "m more",
                  min: 0.01,
                })}{" "}
              </>
            )}
            {check("The same at any height", falloff === null, (to) =>
              run(does, { falloff: to ? null : 20 }),
            )}
          </p>
          <p>
            {check("A color of its own", color !== null, (to) =>
              run(does, {
                color: to ? { space: "srgb", v: defaults.value.editor.colors.fog } : null,
              }),
            )}{" "}
            {color !== null ? (
              <ColorField
                engine={engine}
                label="Color of the fog"
                does={does}
                color={color as Color}
                args={(color) => ({ scene: scene.id, color })}
              />
            ) : (
              scene.sky !== "color" && (
                <>
                  {field("Around the sun", sunGlow, "sunGlow", { step: 0.01, max: 1 })}{" "}
                  {field("How close to it", ahead, "ahead", { step: 0.01, min: -0.99, max: 0.99 })}
                </>
              )
            )}
          </p>
          {check("The fog changes over time", runs, (to) => {
            const all = { density, height, ...(falloff !== null && { falloff }) };
            if (!to) return run(does, { ...all, start, sunGlow, max, dims, ahead });
            run(does, { density, ...moment }, isHere ? now.moment?.shot : undefined);
          })}
          {runs && (
            <ul aria-label="Fog of the scene">
              {keys.map((key) => (
                <li key={key.t}>
                  {timeText(key.t)}:{" "}
                  {[
                    key.density !== null &&
                      (key.density > 0
                        ? `one sees ${far(SIGHT / key.density)} m`
                        : "one sees without end"),
                    key.start !== null && `after ${brief(key.start, 2)} m`,
                    key.max !== null && `at most ${brief(key.max, 2)}`,
                    key.dims !== null && `${brief(key.dims, 2)} times from lights`,
                    key.height !== null && `up to ${brief(key.height, 2)} m`,
                    key.falloff !== null && `half after ${brief(key.falloff, 2)} m more`,
                    key.sunGlow !== null && `around the sun ${brief(key.sunGlow, 2)}`,
                    key.ahead !== null && `as close as ${brief(key.ahead, 2)}`,
                  ]
                    .filter(Boolean)
                    .join(", ")}{" "}
                  <Do name="scene.deleteFog" given={{ scene: scene.id, t: key.t }}>
                    Take out
                  </Do>
                </li>
              ))}
            </ul>
          )}
        </>
      )}
    </div>
  );
}
