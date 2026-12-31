import { Choice } from "@kopfkino/ui";
import { use, useState } from "react";
import type { Engine } from "../bridge/engine.ts";
import type { Answers, Args, Command, Outline } from "../bridge/messages.ts";
import { Do } from "../Do.tsx";
import {
  APP,
  at,
  defaults,
  free,
  type World as Given,
  isGroup,
  type Json,
  looksLike,
} from "../defaults/defaults.ts";
import { useDefaults, useWatch } from "../use.ts";
import { CellsContext } from "../values/cells.ts";
import { type As, brief, Numbers, useTimeText } from "../values/Numbers.tsx";
import type { Now } from "../values/OverTime.tsx";
import { clock } from "./Sky.tsx";

type Props = {
  engine: Engine | undefined;
  scene: Outline["scenes"][number];
  now: Now;
};
type WorldNow = Exclude<Answers["scene.world"], { refused: unknown }>;
type SunNow = WorldNow["suns"][number];
type Way = NonNullable<Args["sky.setSun"]["way"]>;

const PER_KM = { unit: "per km", step: 0.0002 };
/** Numbers of a world: what they are called, the way to them, what is there when nothing is said. */
type Row = [
  labels: string[],
  path: string,
  usual: number[],
  how: { as?: As; unit?: string; step: number },
];
const AIR: Row[] = [
  [["Red, green and blue light it scatters", "green", "blue"], "air/scatters", [0, 0, 0], PER_KM],
  [["Air gets thinner every"], "air/falloff", [8], { unit: "km", step: 0.05 }],
  [["It ends"], "air/height", [100], { unit: "km up", step: 0.5 }],
];
const DUST: Row[] = [
  [["Light the dust scatters", "green", "blue"], "air/dust/scatters", [0, 0, 0], PER_KM],
  [["Light it takes", "green", "blue"], "air/dust/takes", [0, 0, 0], PER_KM],
  [["Dust gets thinner every"], "air/dust/falloff", [1], { unit: "km", step: 0.01 }],
  [["It goes on ahead", "green", "blue"], "air/dust/ahead", [0, 0, 0], { step: 0.005 }],
];
const REST: Row[] = [
  [["How large the world is"], "ground/radius", [6360], { unit: "km to its middle", step: 10 }],
  [["Ground far away", "green", "blue"], "ground/color", [0.2, 0.2, 0.2], { step: 0.005 }],
  [["Light at night"], "night/lux", [0], { unit: "lux", step: 0.005 }],
  [["Its color", "green", "blue"], "night/color", [1, 1, 1], { step: 0.01 }],
  [["Stars"], "stars", [1], { unit: "times as bright", step: 0.05 }],
  [["Turned at first", "It turns"], "spin", [0, 0], { as: "angle", unit: "° in 24 h", step: 1 }],
  [["Through full clouds"], "through", [0.2], { unit: "of the light", step: 0.005 }],
  [["Exposure looks at the sky"], "exposure/sky", [0.45], { step: 0.005 }],
];

const WAYS: [Way, string][] = [
  ["still", "stays where it is"],
  ["circle", "goes around"],
  ["calendar", "goes by the date and the place"],
];

/** What is there, as many numbers as it has. */
function numbersAt(all: Json, path: string, usual: number[]): number[] {
  const is = at(all, path);
  const list = Array.isArray(is) ? is : [is];
  return usual.map((one, n) => (typeof list[n] === "number" ? list[n] : one));
}
/** `{ground: {radius: 1}}` */
const inside = (path: string, is: Json): object =>
  path.split("/").reduceRight<Json>((is, name) => ({ [name]: is }), is) as object;

/** What the sky at an hour is made of: every sun, the air, the ground and the night. */
export function World({ engine, scene, now }: Props) {
  const { worlds } = useDefaults();
  const [called, setCalled] = useState("");
  const isHere = now.scene === scene.id && now.moment !== undefined;
  const t = isHere ? (now.t ?? 0) : 0;
  const next = useWatch(engine, "scene.world", { scene: scene.id, t });
  // Until the answer for another moment is there, the fields stay with what somebody types.
  const [last, setLast] = useState(next);
  if (next && next !== last) setLast(next);
  const said = next ?? last;
  if (!said || "refused" in said) return null;

  const world = said.world as { [name: string]: Json };
  const { name = "", ...made } = world;
  const does = "sky.setWorld";
  const set = (to: object) => ({ scene: scene.id, ...to });
  const row = ([labels, path, usual, how]: Row) => (
    <span key={path}>
      <Numbers
        as="number"
        {...how}
        labels={labels}
        values={numbersAt(world, path, usual)}
        show={(x) => brief(x, 5)}
        does={does}
        args={(is) => set(inside(path, usual.length > 1 ? is : (is[0] ?? 0)))}
      />{" "}
    </span>
  );
  // Air of one that is given is a beginning. It can be changed to anything.
  const some = Object.values(worlds).find(({ air }) => air)?.air ?? {};
  const own = called.trim();
  const like = Object.entries(worlds).find(([, { label }]) => looksLike(label) === looksLike(own));
  // Those of the app have a name inside that nobody sees, such as "moon" for "No air".
  const [there = free(own, worlds)] = like ?? [];
  const cannot = () => {
    if (own === "") return "It needs a name";
    if (own.includes("/")) return `"${own}" cannot be a name here: it has a "/" in it`;
    if (like && Object.hasOwn(APP.worlds, there)) {
      return `"${like[1].label}" comes with the app: take another name`;
    }
  };
  return (
    <details data-world>
      <summary data-do="view.hide">
        Made of: {String(name) || "nothing with a name"}, {said.suns.length}{" "}
        {said.suns.length === 1 ? "sun" : "suns"}
      </summary>
      <p>
        Take{" "}
        {Object.entries(worlds).map(([given, { label, says }]) => (
          <span key={given}>
            <Do name={does} given={{ scene: scene.id, given }} aria-description={says}>
              {label}
            </Do>{" "}
          </span>
        ))}
      </p>
      {said.suns.map((sun) => (
        <Sun key={sun.sun} {...{ scene, now, t, isHere }} is={sun} made={made} />
      ))}
      <p>
        <Do name="sky.addSun" given={{ scene: scene.id }}>
          One more sun
        </Do>
      </p>
      <p>
        <Check
          label="There is air"
          does={does}
          is={isGroup(world.air)}
          args={(is) => set({ air: is ? some : null })}
        />{" "}
        {isGroup(world.air) && AIR.map(row)}
        {isGroup(world.air) && isGroup(world.air.dust) && DUST.map(row)}
      </p>
      <p>{REST.map(row)}</p>
      <p>
        <input
          data-do="defaults.set"
          aria-label="What to call this sky"
          placeholder="What to call this sky"
          value={called}
          onChange={({ target }) => setCalled(target.value)}
        />{" "}
        <Do
          name="defaults.set"
          given={{ path: `worlds/${there}`, value: { label: own, says: "", ...made } }}
          off={cannot()}
        >
          {like && !cannot() ? `Put it in the place of "${like[1].label}"` : "Keep as one to take"}
        </Do>{" "}
        {own !== "" && cannot()}
      </p>
    </details>
  );
}

type CheckProps = {
  label: string;
  does: Command["name"];
  is: boolean;
  args: (is: boolean) => object;
  /** The shot on screen, when it is about the moment there. */
  seen?: string | undefined;
};

function Check({ label, does, is, args, seen }: CheckProps) {
  const cells = use(CellsContext);
  return (
    <label>
      <input
        type="checkbox"
        data-do={does}
        checked={is}
        onChange={({ target }) =>
          void cells?.run({ name: does, args: args(target.checked), seenShot: seen } as Command)
        }
      />
      {label}
    </label>
  );
}

type SunProps = Omit<Props, "engine"> & {
  t: number;
  isHere: boolean;
  is: SunNow;
  /** All of the world, as it is written. */
  made: { [name: string]: Json };
};

/** The first one that is given in which a sun goes by the date. */
function calendarOf(worlds: Record<string, Given>): Json | undefined {
  const suns = Object.values(worlds).flatMap((is) => Object.values(is.suns));
  return suns.map((sun) => at(sun as Json, "way/calendar")).find(isGroup);
}

/** One sun of a sky, or a moon. */
function Sun({ scene, now, t, isHere, is, made }: SunProps) {
  const cells = use(CellsContext);
  const timeText = useTimeText();
  const does = "sky.setSun";
  const { sun, keys } = is;
  const written = at(made, `suns/${sun}`) ?? {};
  const said = (path: string, usual: number) => numbersAt(written, path, [usual])[0] ?? usual;
  const name = String(at(written, "name") ?? "") || sun;
  const way = String(at(written, "way/kind") ?? "still") as Way;
  const rounds = at(written, "rounds");
  const times = Array.isArray(rounds) ? rounds.join(", ") : "";
  const runs = keys.length > 0;
  const moment = isHere ? now.moment?.when : { t };
  const when = runs ? moment : undefined;
  const seen = isHere && runs ? now.moment?.shot : undefined;
  const of = { scene: scene.id, sun };
  const run = (to: object, seenShot?: string) =>
    cells?.run({ name: does, args: { ...of, ...to }, seenShot } as Command);
  type Value = "power" | "temperature" | "size" | "high" | "around";
  const value = (label: string, field: Value, how: object, places = 2) => (
    <Numbers
      as="number"
      about={now.about}
      {...how}
      labels={[label]}
      values={[is[field]]}
      show={(x) => brief(x, places)}
      does={does}
      seen={seen}
      args={([to]) => ({ ...of, ...when, [field]: to })}
    />
  );
  // How it goes is the same all the time.
  const hours = (label: string, field: "every" | "highest", usual: number) => (
    <Numbers
      as="number"
      unit="h"
      step={0.05}
      labels={[label]}
      values={[said(`way/${field}`, usual) / 3600]}
      show={(x) => brief(x, 3)}
      does={does}
      args={([to = 0]) => ({ ...of, [field]: to * 3600 })}
    />
  );
  const { power, temperature, size, high, around } = is;
  return (
    <fieldset aria-label={name}>
      <legend>
        {name}{" "}
        <Do name="sky.deleteSun" given={of} aria-label={`Take out ${name}`}>
          Take out
        </Do>
      </legend>
      {value("Lux without air", "power", { min: 0, step: Math.max(power / 200, 0.01) })}{" "}
      {value("Kelvins", "temperature", { as: "temperature", min: 1 }, 0)}{" "}
      {value("How wide it is", "size", { as: "angle", min: 0.001, max: 90, step: 0.01 }, 3)}{" "}
      <Choice
        label="It"
        does={does}
        value={way}
        options={WAYS}
        choose={(way) => {
          const has = at(written, "way/calendar");
          const calendar =
            way === "calendar" && !has ? calendarOf(defaults.value.worlds) : undefined;
          void run({ way, ...(calendar !== undefined && { calendar }) });
        }}
      />{" "}
      {way !== "calendar" && (
        <>
          {value(way === "still" ? "High" : "Highest", "high", { as: "angle", step: 0.25 })}{" "}
          {value("Around from the north", "around", { as: "angle" })}{" "}
        </>
      )}
      {way === "circle" && (
        <>
          {hours("Once around in", "every", 86_400)} {hours("Highest at", "highest", 43_200)}{" "}
          <Numbers
            as="angle"
            unit="° high"
            step={0.25}
            labels={["The pole it goes around is"]}
            values={[said("way/pole", 45)]}
            show={(x) => brief(x, 2)}
            does={does}
            args={([pole]) => ({ ...of, pole })}
          />{" "}
        </>
      )}
      <label>
        Each time as strong{" "}
        <input
          // Only sent when somebody is done with it.
          key={times}
          data-do={does}
          placeholder="1, 0.35"
          defaultValue={times}
          onBlur={async ({ target }) => {
            if (!cells || target.value === times) return;
            const rounds: number[] = [];
            for (const text of target.value.split(",").filter((one) => one.trim())) {
              const is = await cells.read({ text, as: "number" });
              if (is === undefined) {
                target.value = times;
                return;
              }
              rounds.push(is);
            }
            if (!(await run({ rounds }))) target.value = times;
          }}
          onKeyDown={({ key, currentTarget }) => key === "Enter" && currentTarget.blur()}
        />
      </label>{" "}
      <Check
        label="Shadows"
        does={does}
        is={at(written, "shadows") !== false}
        args={(shadows) => ({ ...of, shadows })}
      />{" "}
      <Check
        label="It changes over time"
        does={does}
        is={runs}
        seen={isHere && !runs ? now.moment?.shot : undefined}
        args={(is) => ({ ...of, power, temperature, size, high, around, ...(is && moment) })}
      />
      {runs && (
        <ul aria-label={`Moments of ${name}`}>
          {keys.map((key) => (
            <li key={key.t}>
              {timeText(key.t)}:{" "}
              {[
                key.power !== null && `${brief(key.power, 1)} lux`,
                key.temperature !== null && `${brief(key.temperature, 0)} K`,
                key.size !== null && `${brief(key.size, 3)}° wide`,
                key.high !== null && `${brief(key.high, 1)}° high`,
                key.around !== null && `${brief(key.around, 1)}° around`,
              ]
                .filter(Boolean)
                .join(", ")}{" "}
              <Do name="sky.deleteSun" given={{ ...of, t: key.t }}>
                Take out
              </Do>
            </li>
          ))}
        </ul>
      )}
      <p>
        {brief(is.at[1], 1)}° high now, {brief(is.lux, 1)} lux on the floor
        {is.rises !== null && `, up at ${clock(is.rises)}`}
        {is.sets !== null && `, down at ${clock(is.sets)}`}
      </p>
    </fieldset>
  );
}
