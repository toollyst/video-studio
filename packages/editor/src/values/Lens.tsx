import { Choice } from "@kopfkino/ui";
import { use, useState } from "react";
import type { Engine } from "../bridge/engine.ts";
import { newId } from "../bridge/id.ts";
import type { Command, Outline } from "../bridge/messages.ts";
import { defaults } from "../defaults/defaults.ts";
import { useDefaults, useLastly } from "../use.ts";
import { CellsContext } from "./cells.ts";
import { brief, Numbers, short } from "./Numbers.tsx";
import type { Now } from "./OverTime.tsx";
import { its } from "./table.ts";

const SIDES = ["across", "up", "corner"] as const;
type Side = (typeof SIDES)[number];

/** The next one of them that is longer, or shorter. At the end it stays. */
export function nextLens(lens: number, way: 1 | -1): number | undefined {
  const lenses = defaults.value.editor.lenses.toSorted((a, b) => a - b);
  const all = way > 0 ? lenses : lenses.toReversed();
  return all.find((one) => (one - lens) * way > 1e-6);
}

type Props = {
  engine: Engine | undefined;
  outline: Outline;
  placement: Outline["placements"][number];
  /** How long it is at the moment on screen, when keys say so. */
  value: unknown;
  now: Now;
  run: (command: Command) => Promise<boolean>;
};

/** The sensor of a camera, its lens, and how much it sees with them. */
export function Lens({ engine, outline, placement, value, now, run }: Props) {
  const [side, setSide] = useState<Side>("across");
  const cells = use(CellsContext);
  const entity = outline.entities.find(({ id }) => id === placement.entity);
  const eye = entity?.parts.find(({ part }) => part === entity.camera);
  const body = eye?.body && "sensor" in eye.body ? eye.body : undefined;
  const own = { entity: entity?.id ?? "", ...its(eye?.part) };
  const lens = typeof value === "number" ? value : body?.lens;
  const film = outline.films.find(({ id }) => id === now.film?.id) ?? outline.films[0];
  const [wide, high] = film?.size ?? [16, 9];
  const sensor = body?.sensor ?? [36, 24];
  const of = { sensor, aspect: wide / high };
  const said = useLastly(engine, "camera.lens", { ...of, lens: lens ?? 35 });
  const { lenses, ...usual } = useDefaults().editor;
  const sensors = Object.entries(usual.sensors);
  if (!entity || !body || lens === null || lens === undefined) return null;

  const isHere = placement.scene === now.scene && now.moment;
  const setLens = (to: number, ids: { take: string; layer: string }) =>
    isHere
      ? { camera: placement.id, ...now.moment?.when, lens: to, ...ids }
      : { ...own, body: { lens: to } };
  const does = isHere ? "camera.aim" : "entity.setBody";
  const seen = isHere ? now.moment?.shot : undefined;
  const take = (lens: number) => {
    const args = setLens(lens, { take: newId("tk"), layer: newId("ly") });
    run({ name: does, args, seenShot: seen } as Command);
  };
  const setSensor = (sensor: number[]) => ({ ...own, body: { sensor } });
  const named = sensors.find(([, [w, h]]) => w === sensor[0] && h === sensor[1]);
  const angles = said && "angles" in said ? said.angles : undefined;
  const parts = said && "used" in said ? said.used.map((is, at) => is / (sensor[at] ?? 1)) : [];
  const percent = (part = 1) => `${short(Math.min(100 * part, 100), 0)}%`;
  return (
    <>
      <p>
        <Choice
          label="Sensor"
          does="entity.setBody"
          value={named?.[0] ?? ""}
          options={[
            ...(named ? [] : [["", "Another one"] as [string, string]]),
            ...sensors.map(([name, [w, h]]): [string, string] => [
              name,
              `${name} · ${w} × ${h} mm`,
            ]),
          ]}
          choose={(name) => {
            const sensor = sensors.find(([is]) => is === name)?.[1];
            if (sensor) run({ name: "entity.setBody", args: setSensor(sensor) } as Command);
          }}
        />{" "}
        <Numbers
          as="lens"
          labels={["sensor width", "sensor height"]}
          values={[...sensor]}
          min={1}
          max={100}
          does="entity.setBody"
          args={(sensor) => setSensor(sensor)}
        />
      </p>
      <p>
        <Numbers
          as="lens"
          labels={["Length of the lens"]}
          values={[lens]}
          show={(x) => brief(x, 2)}
          min={8}
          max={1000}
          does={does}
          seen={seen}
          args={([to = lens], { ids }) => setLens(to, ids)}
        />{" "}
        <Choice
          label="A usual one"
          does={does}
          value={lenses.includes(lens) ? String(lens) : ""}
          options={[
            ...(lenses.includes(lens) ? [] : [["", "None"] as [string, string]]),
            ...lenses.map((is): [string, string] => [String(is), `${is} mm`]),
          ]}
          choose={(is) => is && take(Number(is))}
        />
      </p>
      {angles && (
        <p>
          <Numbers
            as="angle"
            labels={["How much it sees"]}
            values={[angles[SIDES.indexOf(side)] ?? 0]}
            show={(x) => brief(x, 1)}
            min={2}
            max={130}
            does={does}
            seen={seen}
            args={async ([angle], { ids }) => {
              const said = await engine?.ask("camera.lens", { ...of, angle: angle ?? 0, side });
              const is = cells?.understood(said);
              return is && setLens(Math.round(is.lens * 1e4) / 1e4, ids);
            }}
          />{" "}
          <Choice
            label="from"
            does={does}
            value={side}
            options={[
              ["across", "left to right"],
              ["up", "top to bottom"],
              ["corner", "corner to corner"],
            ]}
            choose={(is) => setSide(is as Side)}
          />
        </p>
      )}
      {angles && (
        <p data-lens>
          {`Sees ${short(angles[0], 1)}° across and ${short(angles[1], 1)}° up. `}
          {`The picture takes ${percent(parts[0])} of the width of the sensor and `}
          {`${percent(parts[1])} of its height.`}
        </p>
      )}
    </>
  );
}
