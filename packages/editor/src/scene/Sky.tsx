import { Choice } from "@kopfkino/ui";
import { use, useState } from "react";
import { chooseFile, type Engine } from "../bridge/engine.ts";
import type { Color, Command, Outline } from "../bridge/messages.ts";
import { ColorField } from "../ColorField.tsx";
import { Do } from "../Do.tsx";
import { defaults, lookOf } from "../defaults/defaults.ts";
import { byId } from "../names.ts";
import { useDefaults, useWatch } from "../use.ts";
import { CellsContext } from "../values/cells.ts";
import { brief, Numbers, short, useTimeText } from "../values/Numbers.tsx";
import type { Now } from "../values/OverTime.tsx";
import { shapeOf } from "../values/table.ts";
import { Corners } from "./Corners.tsx";
import { Fog } from "./Fog.tsx";
import { World } from "./World.tsx";

type Props = {
  engine: Engine | undefined;
  outline: Outline;
  scene: Outline["scenes"][number];
  now: Now;
};

const BLACK: Color = { space: "srgb", v: [0, 0, 0] };
/** What a day looks like behind everything. */
const day = () => ({ space: "srgb", v: defaults.value.editor.colors.day }) as Color;
export const SKIES: [string, string][] = [
  ["day", "A plain day"],
  ["hour", "The sky at an hour"],
  ["photo", "A photo of all around"],
  ["color", "One color"],
];
/** What `scene.setSky` takes for one of them. */
export const skyOf = (kind: string, color: Color | null | undefined) =>
  kind === "color" ? { kind, color: color ?? day() } : { kind };

/** `18:30`, and what is after the first midnight. */
export function clock(time: number): string {
  const minutes = Math.round(time / 60);
  const days = Math.floor(minutes / 1440);
  const two = (x: number) => String(x).padStart(2, "0");
  const is = `${two(Math.floor(minutes / 60) % 24)}:${two(minutes % 60)}`;
  if (days === 0) return is;
  return `${is}, ${days} ${days === 1 ? "day" : "days"} later`;
}

const WINDS = ["north", "north-east", "east", "south-east", "south", "south-west", "west"];
WINDS.push("north-west");

/** Where the sun is. */
export function sayWhere([around = 0, high = 0]: number[]): string {
  const wind = WINDS[Math.round(around / 45) % 8];
  if (high < -18) return "It is night";
  return high < 0
    ? `The sun is ${short(-high, 1)}° below the horizon in the ${wind}`
    : `The sun is ${short(high, 1)}° high in the ${wind}`;
}

/** What is behind everything in a scene, and the light of its day. */
export function Sky({ engine, outline, scene, now }: Props) {
  const cells = use(CellsContext);
  const [why, setWhy] = useState("");
  const { nights } = useDefaults();
  // A photo of a sky is only there once somebody chose its file.
  const choosePhoto = async () => {
    const file = await chooseFile("picture");
    if (!file || !engine) return;
    setWhy("");
    try {
      const is = await engine.addPicture(file);
      if ("refused" in is) return setWhy(is.refused.say);
      const { asset, name } = is;
      await cells?.run({ name: "scene.setSkyPhoto", args: { scene: scene.id, asset, name } });
    } catch (error) {
      setWhy(error instanceof Error ? error.message : String(error));
    }
  };
  return (
    <div data-sky>
      <Choice
        label="Behind everything"
        does="scene.setSky"
        // What only a newer version knows looks like a day here.
        value={scene.sky ?? "day"}
        options={SKIES}
        choose={(kind) => {
          if (kind === "photo" && !scene.skyPhoto) return void choosePhoto();
          const sky = skyOf(kind, scene.skyColor);
          void cells?.run({ name: "scene.setSky", args: { scene: scene.id, sky } });
        }}
      />{" "}
      {scene.sky === "color" && (
        <ColorField
          key={scene.id}
          engine={engine}
          label="Color behind everything"
          does="scene.setSky"
          color={scene.skyColor ?? day()}
          args={(color) => ({ scene: scene.id, sky: skyOf("color", color) })}
        />
      )}
      {scene.sky === "photo" && scene.skyPhoto && (
        <Photo key={scene.id} {...{ engine, outline, scene, choosePhoto }} is={scene.skyPhoto} />
      )}
      {(scene.sky ?? "day") === "day" && <PlainDay key={scene.id} scene={scene} />}
      {why && <span role="alert">{why}</span>}
      {scene.sky === "hour" && <Hour key={scene.id} {...{ engine, outline, scene, now }} />}
      {scene.sky === "hour" && <World key={`world ${scene.id}`} {...{ engine, scene, now }} />}
      <p>
        {Object.entries(nights).map(([name, night]) => (
          <Do key={name} name="scene.applyLook" given={{ scene: scene.id, ...lookOf(night) }}>
            {night.label}
          </Do>
        ))}
      </p>
      <Exposed key={`exposed ${scene.id}`} {...{ engine, scene, now }} />
      <Fog key={`fog ${scene.id}`} {...{ engine, scene, now }} />
      <Corners key={`corners ${scene.id}`} {...{ engine, scene, now }} />
    </div>
  );
}

/** Whether the scene is as bright as its sky says, or as somebody did. */
function Exposed({ engine, scene, now }: Omit<Props, "outline">) {
  const cells = use(CellsContext);
  const isHere = now.scene === scene.id && now.moment !== undefined;
  const t = isHere ? (now.t ?? 0) : 0;
  /** What was in the picture that has no light, until anything is another way. */
  const [dark, setDark] = useState<{ scene: Outline["scenes"][number]; seen: string }>();
  const said = useWatch(engine, "scene.sky", { scene: scene.id, t });
  if (!said || "refused" in said) return null;
  const { ev } = said;
  const does = "scene.setExposure";
  const set = (to: object) =>
    void cells?.run({ name: does, args: { scene: scene.id, ...to } } as Command);
  const seen = JSON.stringify(now.moment?.ask ?? null);
  // Once, and from then on it stays: a picture that sets itself would flicker.
  const fit = async () => {
    const ask = now.moment && { ...now.moment.ask, size: [480, 270] as [number, number] };
    const meter = ask && (await engine?.ask("view.meter", ask));
    if (!meter || "refused" in meter) return;
    setDark(meter.stops === null ? { scene, seen } : undefined);
    if (meter.stops !== null) set({ ev: Number((ev + meter.stops).toFixed(2)) });
  };
  return (
    <p data-exposed>
      <label>
        <input
          type="checkbox"
          data-do={does}
          checked={scene.exposureAuto}
          onChange={({ target }) =>
            set(target.checked ? { auto: true } : { ev: Number(brief(ev, 2)) })
          }
        />
        The exposure follows the sky
      </label>{" "}
      {scene.exposureAuto && `Now it is ${brief(ev, 1)} EV. `}
      {isHere && (
        <Do name={does} onClick={fit}>
          Fit to this picture
        </Do>
      )}{" "}
      {isHere && dark?.scene === scene && dark.seen === seen && (
        <span role="status">There is no light to measure in this picture.</span>
      )}
    </p>
  );
}

/** Says that a sun of the scene comes before that of its sky, and takes it out. */
function OwnSun({ outline, scene }: { outline: Outline; scene: string }) {
  const suns = outline.placements.filter(({ entity, ...is }) => {
    const parts = byId(outline.entities, entity)?.parts ?? [];
    return is.scene === scene && parts.some((part) => part.on && shapeOf(part) === "shape.sun");
  });
  return (
    <>
      A sun stands in the scene, and that one says where it is.{" "}
      {suns.map(({ id, entity }) => (
        <Do key={id} name="placement.delete" given={{ placement: id }}>
          Take out {byId(outline.entities, entity)?.name}
        </Do>
      ))}
    </>
  );
}

type Plain = Outline["scenes"][number]["skyPlain"];
type Row = {
  name: keyof Plain;
  labels: string[];
  unit?: string;
  step: number;
  min?: number;
  max?: number;
};
/** Red, green and blue, as light. */
const RGB = { step: 0.01, min: 0 };
const PLAIN: Row[] = [
  { name: "lux", labels: ["Its sun"], unit: "lux", step: 500, min: 0 },
  { name: "toward", labels: ["Comes from the right", "from above", "from behind"], step: 0.02 },
  { name: "size", labels: ["Wide"], unit: "°", step: 0.05, min: 0.001, max: 90 },
  { name: "color", labels: ["Color of the sun, red", "green", "blue"], ...RGB },
  { name: "around", labels: ["From all around"], unit: "lux", step: 100, min: 0 },
  { name: "aroundColor", labels: ["Color of that, red", "green", "blue"], ...RGB },
  { name: "behind", labels: ["The sky, red", "green", "blue"], ...RGB },
];

/** The light of a day without an hour. */
function PlainDay({ scene }: Pick<Props, "scene">) {
  return (
    <details data-plain>
      <summary data-do="view.hide">What this day is like</summary>
      {PLAIN.map(({ name, ...how }) => (
        <span key={name}>
          <Numbers
            as="number"
            {...how}
            values={[scene.skyPlain[name]].flat()}
            show={(x) => brief(x, 3)}
            does="scene.setPlainDay"
            args={(is) => ({ scene: scene.id, [name]: is.length > 1 ? is : is[0] })}
          />{" "}
        </span>
      ))}
    </details>
  );
}

const FINDS = [
  { name: "glare", label: "It shines within", unit: "°", step: 0.05, min: 0.1, max: 90 },
  { name: "beside", label: "The sky beside it up to", unit: "°", step: 0.05, min: 0.1, max: 180 },
  { name: "brighter", label: "Brighter than that", unit: "times at least", step: 0.5, min: 1 },
  { name: "part", label: "Its light, of all on the floor, at least", step: 0.005, min: 0, max: 1 },
  { name: "size", label: "Wide", unit: "°", step: 0.05, min: 0.001, max: 90 },
] as const;

type PhotoProps = Pick<Props, "engine" | "outline" | "scene"> & {
  is: NonNullable<Props["scene"]["skyPhoto"]>;
  choosePhoto: () => void;
};

/** The photo that is around a scene, and what of its light. */
function Photo({ engine, outline, scene, is, choosePhoto }: PhotoProps) {
  const cells = use(CellsContext);
  const said = useWatch(engine, "scene.sky", { scene: scene.id, t: 0 });
  const found = said && !("refused" in said) ? said.photo : null;
  const does = "scene.setSkyPhoto";
  const its = (to: object) => ({ scene: scene.id, ...to });
  const check = (name: "shown" | "sun", says: string) => (
    <label>
      <input
        type="checkbox"
        data-do={does}
        checked={is[name]}
        onChange={({ target }) =>
          void cells?.run({ name: does, args: its({ [name]: target.checked }) } as Command)
        }
      />
      {says}
    </label>
  );
  const [turn = 0, high = 0] = found?.sun ?? [];
  const side = turn < 0 ? "left" : "right";
  return (
    <p data-sky-photo>
      {is.name || "A photo"} {found && found.width > 0 && `${found.width} × ${found.height} `}
      {found?.state === "waiting" && "is read… "}
      <Do name="picture.add" onClick={choosePhoto} aria-label="Another photo of all around">
        Another…
      </Do>{" "}
      <Numbers
        as="number"
        unit="° to the right"
        step={0.5}
        min={-360}
        max={360}
        labels={["Turned"]}
        values={[is.turn]}
        show={(x) => brief(x, 2)}
        does={does}
        args={([turn]) => its({ turn })}
      />{" "}
      <Numbers
        as="number"
        unit="lux"
        step={Math.max(is.lux / 200, 0.01)}
        min={0}
        max={1e6}
        labels={["Light on the floor"]}
        values={[is.lux]}
        show={(x) => brief(x, 2)}
        does={does}
        args={([lux]) => its({ lux })}
      />{" "}
      {check("shown", "Show it behind everything")}{" "}
      {!is.shown && (
        <ColorField
          engine={engine}
          label="Color behind everything"
          does={does}
          color={scene.skyColor ?? BLACK}
          args={(color) => its({ color })}
        />
      )}{" "}
      {check("sun", "Its sun throws shadows")}{" "}
      {found?.state === "ready" && (
        <span data-sun>
          {found.sun
            ? `It is ${short(high, 1)}° high and ${short(Math.abs(turn), 1)}° to the ${side}.`
            : "No sun was found in it."}
        </span>
      )}
      {is.sun && said && "own" in said && said.own && <OwnSun outline={outline} scene={scene.id} />}
      {is.sun && (
        <details data-finds>
          <summary data-do="view.hide">What of it is its sun</summary>
          {FINDS.map(({ name, label, ...how }) => (
            <span key={name}>
              <Numbers
                as="number"
                {...how}
                labels={[label]}
                values={[is.finds[name]]}
                show={(x) => brief(x, 3)}
                does={does}
                args={([to]) => its({ [name]: to })}
              />{" "}
            </span>
          ))}
        </details>
      )}
      {found?.why && <span role="alert">{found.why}</span>}
    </p>
  );
}

function Hour({ engine, outline, scene, now }: Props) {
  const cells = use(CellsContext);
  const timeText = useTimeText();
  const isHere = now.scene === scene.id && now.moment !== undefined;
  const t = isHere ? (now.t ?? 0) : 0;
  const next = useWatch(engine, "scene.sky", { scene: scene.id, t });
  // Until the answer for another moment is there, the fields stay with what somebody types.
  const [last, setLast] = useState(next);
  if (next && next !== last) setLast(next);
  const said = next ?? last;
  const place = byId(outline.locations, scene.location);
  if (!said || "refused" in said) return null;

  const { time, date, haze, clouds, sun, own, keys } = said;
  const runs = keys.length > 0;
  const does = "scene.setHour";
  const when = runs ? (isHere ? now.moment?.when : { t }) : undefined;
  const seen = isHere && runs ? now.moment?.shot : undefined;
  const its = (to: object) => ({ scene: scene.id, ...when, ...to });
  const minutes = Math.floor(time / 60);
  const toRun = (command: object) => void cells?.run(command as Command);
  return (
    <>
      <p>
        <Numbers
          as="number"
          step={0.05}
          min={0}
          max={24}
          about={now.about}
          labels={["Hour", "Minute"]}
          values={[time / 3600, time / 60 - Math.floor(minutes / 60) * 60]}
          shows={(x, at) => (at ? brief(x, 2) : String(Math.floor(x + 1e-9)))}
          does={does}
          seen={seen}
          args={([hour = 0, minute = 0], { at, hand }) => {
            // Half an hour that is typed or dragged says all, and the minutes that were there go.
            const isAll = at === 0 && (hand || !Number.isInteger(hour));
            return its({
              time: (isAll ? hour : Math.floor(hour + 1e-9)) * 3600 + (isAll ? 0 : minute * 60),
            });
          }}
        />{" "}
        <label>
          Date{" "}
          <input
            // Written by a hand digit by digit, and only sent when that is over.
            key={date}
            type="date"
            data-do={does}
            defaultValue={date}
            onBlur={({ target }) => {
              if (!target.value) target.value = date;
              if (target.value !== date)
                toRun({ name: does, args: { scene: scene.id, date: target.value } });
            }}
            onKeyDown={({ key, currentTarget }) => key === "Enter" && currentTarget.blur()}
          />
        </label>{" "}
        <Numbers
          as="number"
          unit="of the sky"
          step={0.01}
          min={0}
          max={1}
          about={now.about}
          labels={["Clouds"]}
          values={[clouds]}
          show={(x) => brief(x, 3)}
          does={does}
          seen={seen}
          args={([clouds]) => its({ clouds })}
        />{" "}
        <Numbers
          as="number"
          step={0.05}
          min={0}
          max={10}
          about={now.about}
          labels={["Haze"]}
          values={[haze]}
          show={(x) => brief(x, 2)}
          does={does}
          seen={seen}
          args={([haze]) => its({ haze })}
        />{" "}
        1 is a clear day{" "}
        <label>
          <input
            type="checkbox"
            data-do={does}
            checked={runs}
            onChange={({ target }) => {
              const args = target.checked
                ? { time, ...(isHere ? now.moment?.when : { t }) }
                : { time, haze, clouds };
              const seenShot = target.checked && isHere ? now.moment?.shot : undefined;
              toRun({ name: does, args: { scene: scene.id, ...args }, seenShot });
            }}
          />
          The hour changes over time
        </label>
      </p>
      {runs && (
        <ul aria-label="Hours of the scene">
          {keys.map((key) => (
            <li key={key.t}>
              {timeText(key.t)}:{" "}
              {[
                key.time !== null && clock(key.time),
                key.clouds !== null && `clouds ${brief(key.clouds, 3)}`,
                key.haze !== null && `haze ${brief(key.haze, 2)}`,
              ]
                .filter(Boolean)
                .join(", ")}{" "}
              <Do name="scene.deleteHour" given={{ scene: scene.id, t: key.t }}>
                Take out
              </Do>
            </li>
          ))}
        </ul>
      )}
      <p data-sun>
        {sun && `${sayWhere(sun)}. `}
        {own && <OwnSun outline={outline} scene={scene.id} />}
      </p>
      {place && (
        <p>
          <Numbers
            as="number"
            unit="°"
            step={0.1}
            min={-90}
            max={90}
            labels={["North of the equator", "East of Greenwich"]}
            values={place.latlong ?? [37.5, 0]}
            show={(x) => brief(x, 3)}
            does="location.setEarth"
            args={(latlong) => ({ location: place.id, latlong })}
          />{" "}
          <Numbers
            as="number"
            unit="° to the right"
            step={0.5}
            min={-180}
            max={180}
            labels={["North is"]}
            values={[place.north]}
            show={(x) => brief(x, 2)}
            does="location.setEarth"
            args={([north]) => ({ location: place.id, north })}
          />{" "}
          <Numbers
            as="number"
            unit="h"
            step={0.05}
            min={-12}
            max={14}
            labels={["Clocks ahead of Greenwich"]}
            values={[place.zone ?? Math.floor((place.latlong?.[1] ?? 0) / 15 + 0.5)]}
            show={(x) => brief(x, 2)}
            does="location.setEarth"
            args={([zone]) => ({ location: place.id, zone })}
          />
        </p>
      )}
    </>
  );
}
