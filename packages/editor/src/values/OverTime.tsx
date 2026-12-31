import { Choice, useSame, useSteady } from "@kopfkino/ui";
import { memo, useState } from "react";
import type { Engine } from "../bridge/engine.ts";
import { newId } from "../bridge/id.ts";
import type { Color, Command, Name, ValueKey } from "../bridge/messages.ts";
import { FLICKS_PER_SECOND } from "../bridge/time.ts";
import { ColorField } from "../ColorField.tsx";
import { Do } from "../Do.tsx";
import { defaults } from "../defaults/defaults.ts";
import type { Moment } from "../move/hand.ts";
import { type Chosen, into } from "../move/layer.ts";
import { useWatch, useWatchEach } from "../use.ts";
import { useClock } from "./Clock.tsx";
import { Covered, isOn, say } from "./Covered.tsx";
import { type As, Numbers, short } from "./Numbers.tsx";
import { MAIN } from "./table.ts";
import {
  BELOW,
  isColor,
  isEven,
  itsOwn,
  numbersIn,
  numbersNow,
  type Row,
  timeNow,
  withNumbers,
} from "./value.ts";

/** The moment that is on screen, and how to go to another one. */
export type Now = {
  /** The scene that is seen, and the moment in it. Nothing as long as it plays. */
  scene: string | undefined;
  t: number | undefined;
  /** What a command says about it. */
  moment: Moment | undefined;
  /** Says which moment it is, and which layer is chosen, for fields that go on to the next one. */
  about: string;
  layer: Chosen | undefined;
  /** The frames of the film in which the shot on screen is seen, when a film is. */
  film: { id: string; first: number; last: number } | undefined;
  toFrame: (n: number) => void;
  toSeconds: (seconds: number) => void;
};
type Run = (command: Command) => Promise<boolean>;

const NOTHING: Row[] = [];

/** All that can change of these placements. While it plays, what it was when that began. */
export function useOverTime(
  engine: Engine | undefined,
  ids: string[],
  now: Now,
  layer?: Chosen,
): Row[][] {
  const [t, setT] = useState(now.t);
  if (now.t !== undefined && now.t !== t) setT(now.t);
  const said = useWatchEach(
    engine,
    "value.overTime",
    t === undefined ? [] : ids.map((of) => into("value.overTime", { of, t }, layer)),
  );
  // What somebody types in stays there until the new numbers have come.
  const key = ids.join();
  const rowsOf = () => said.map((one) => (one && "all" in one ? one.all.map(itsOwn) : NOTHING));
  const [last, setLast] = useState(() => ({ key, said, rows: rowsOf() }));
  if (said !== last.said && said.length === ids.length && said.every((one) => one))
    setLast({ key, said, rows: rowsOf() });
  return ids.map((_, at) => (last.key === key && last.rows[at]) || NOTHING);
}

const LABELS: Record<string, string> = {
  "at.s": "Size",
  "show.picture": "Seen",
  "show.shadow": "Shadow",
  on: "There",
  "body.lens": "Lens",
  "body.exposure.aperture": "Aperture",
  "body.exposure.shutter": "Shutter",
  "body.exposure.motionBlur": "Motion blur",
  "body.exposure.opens": "Shutter opens",
  "body.exposure.iso": "Film speed",
  "body.exposure.filter": "Filter in stops",
  "body.exposure.brighter": "Brighter in stops",
  "body.params.power": "Power",
  "body.params.temperature": "Temperature",
  "body.params.color": "Color of the light",
  "body.params.reach": "Ends after",
  "body.params.cone": "Cone",
  "body.params.soft": "Soft edge",
  "body.params.shadows": "Shadows",
  "place.x": "Place x",
  "place.y": "Place y",
  "place.z": "Place z",
  "turn.x": "Turned x",
  "turn.y": "Turned y",
  "turn.z": "Turned z",
  "materials.main.base.base_color": "Color",
  "materials.main.base.specular_roughness": "Roughness",
  "materials.main.base.base_metalness": "Metal",
  "materials.main.base.coat_weight": "Coat",
  "materials.main.base.emission_luminance": "Glow",
  "materials.main.base.geometry_opacity": "Opacity",
};
/** A field, and which part of the entity or which of its materials it is about. */
function named(field: string): [of: string | undefined, field: string] {
  const [first, own = "", ...rest] = field.split(".");
  if (own === MAIN) return [undefined, field];
  if (first === "parts") return [own, rest.join(".")];
  return first === "materials" ? [own, ["materials", MAIN, ...rest].join(".")] : [undefined, field];
}
/** The usual name, or else the last word of the way to it. */
function labelOf(field: string): string {
  const [of, its] = named(field);
  const label = LABELS[its] ?? (its.split(".").at(-1) ?? its).replaceAll("_", " ");
  return of === undefined ? label : `${label} of ${of}`;
}
const isFirst = ({ field, keys }: Row) =>
  keys !== null || named(field)[1] in LABELS || !field.startsWith("materials.");

const FROM: Record<Row["from"], string> = {
  moment: "only this moment",
  shot: "only this shot",
  time: "over time",
  scene: "only this scene",
  placement: "here in the scene",
  variant: "of the version",
  entity: "of the entity",
  usual: "usual",
};
const SHAPES = { auto: "Auto", line: "Straight", step: "Step", jump: "Jump", free: "By hand" };

/** The key at this moment of its own time, the one it goes on from, and the one after that. */
function around(keys: ValueKey[], own: number, near: number) {
  const far = (key: ValueKey) => Math.abs(key.own - own);
  const [here] = keys.filter((key) => far(key) <= near).sort((a, b) => far(a) - far(b));
  const from = here ?? keys.findLast((key) => key.own <= own);
  return { here, from, next: from && keys[keys.indexOf(from) + 1] };
}

type Props = {
  engine: Engine | undefined;
  placement: string;
  scene: string;
  rows: Row[];
  now: Now;
  run: Run;
};

/** Every value of something in a scene that can be another one at another time. */
export function OverTime(props: Props) {
  const { engine, placement, scene, rows: all, now, run } = props;
  const [open, setOpen] = useState(false);
  const [toFrame, toSeconds] = [useSteady(now.toFrame), useSteady(now.toSeconds)];
  const kept = useSame({ ...now, toFrame, toSeconds });
  // The other ones are where it stands, and how it is turned.
  const rows = all.filter(({ field, keys }) => keys !== null || !/^(turn|place)\./.test(field));
  const { own = now.t ?? 0, speed = 1 } = useClock(engine, placement, now.t) ?? {};
  if (rows.length === 0) return null;
  const switches = [
    ["picture", "Visible"],
    ["shadow", "Throws a shadow"],
  ] as const;
  const row = (is: Row) => (
    <Value key={is.field} {...{ engine, placement, run, is, own, speed }} now={kept} />
  );
  const others = rows.filter((is) => !isFirst(is));
  return (
    <>
      {switches.map(([name, label]) => {
        const is = rows.find(({ field }) => field === `show.${name}`);
        if (!is) return null;
        return (
          <label key={name}>
            <input
              type="checkbox"
              data-do="value.set"
              checked={isOn(is.value)}
              disabled={is.keyed}
              onChange={({ target: { checked: to } }) => {
                const path = ["show", name];
                run({ name: "value.set", args: { of: placement, path, to } });
              }}
            />
            {label} {is.keyed && BELOW}{" "}
          </label>
        );
      })}
      <fieldset aria-label="Over time">
        <legend>Over time</legend>
        {now.scene !== scene ? (
          <p>Another scene is seen</p>
        ) : (
          <>
            {rows.filter(isFirst).map(row)}
            {others.length > 0 && (
              <details onToggle={({ currentTarget }) => setOpen(currentTarget.open)}>
                <summary data-do="value.overTime">All that can change</summary>
                {open && others.map(row)}
              </details>
            )}
          </>
        )}
      </fieldset>
    </>
  );
}

type ValueProps = Pick<Props, "engine" | "placement" | "now" | "run"> & {
  is: Row;
  /** The moment of its own time, and how fast that goes. */
  own: number;
  speed: number;
};

const Value = memo(function Value(props: ValueProps) {
  const { engine, placement: of, is, now, run, own, speed } = props;
  const { field, kind, unit, value, keys, off } = is;
  const ends = useEnds(engine, now);
  const label = labelOf(field);
  const about = `${of} ${now.about}`;
  const { when = { t: 0 }, shot: seenShot } = now.moment ?? {};
  const ask = (name: Name, more: object = {}) =>
    run({ name, args: { of, field, ...when, ...more }, seenShot } as Command);
  /** Its own time alone says which key it is when it does not move in every frame. */
  const tell = (name: Name, { own }: ValueKey, more: object = {}) =>
    run({ name, args: { of, field, own, ...more }, seenShot } as Command);
  const newIds = () => ({ take: newId("tk"), layer: newId("ly") });
  // What has none yet begins with what is usual.
  const first = value === null && field.endsWith("body.params.reach");
  const usual = first ? defaults.value.editor.lampEnds : undefined;
  const set = (v: unknown = usual) => ask("motion.setValueKey", { v, ...newIds() });
  const does: Name = keys ? "motion.deleteKeys" : "motion.setValueKey";
  const t = now.t ?? 0;
  // As far apart as two moments of the scene are in two frames, half of that is the same one.
  const keysAt = (own: number, speed: number) =>
    around(
      keys ?? [],
      own,
      Math.max((ends.step / 2) * Math.abs(speed), FLICKS_PER_SECOND / 1000 - 1),
    );
  const { here, from, next } = keysAt(own, speed);
  /** The same for a command. What is seen may not know yet where somebody went just before. */
  const keysNow = async () => {
    const when = (await timeNow(engine, now)) ?? t;
    const is = await engine?.ask("clock.of", { placement: of, t: when });
    return is && "own" in is ? keysAt(is.own, is.rate[0] / is.rate[1]) : keysAt(own, speed);
  };
  const others = (keys ?? []).filter((key) => key !== here).sort((a, b) => a.t - b.t);
  const before = others.findLast((key) => key.t <= t);
  const after = others.find((key) => key.t > t);
  const to = (key: ValueKey | undefined, name: string, sign: string) => (
    <Do
      name={now.film ? "view.frame" : "view.time"}
      aria-label={`${label}: ${name} key`}
      off={key ? ends.why(key.t) : `There is no ${name} key`}
      onClick={() => key && ends.go(key.t)}
    >
      {sign}
    </Do>
  );
  return (
    <div data-field={field}>
      <label>
        <input
          type="checkbox"
          data-do={does}
          aria-label={`${label} over time`}
          checked={keys !== null}
          onChange={() => (keys ? ask(does, { all: true }) : set())}
        />
      </label>
      {keys ? (
        <Typed
          {...{ engine, is, label, set, seenShot, about }}
          args={{ of, field, ...when }}
          ask={() => numbersNow(engine, now, of, field)}
        />
      ) : (
        `${label} ${say(is, value)}`
      )}{" "}
      {unit}{" "}
      {keys && (
        <>
          {to(before, "previous", "◀")}
          <Do
            name={here ? "motion.deleteKeys" : "motion.setValueKey"}
            aria-label={here ? `${label}: take this key away` : `${label}: key here`}
            onClick={async () => {
              const { here } = await keysNow();
              return here ? tell("motion.deleteKeys", here) : set();
            }}
          >
            {here ? "◆" : "◇"}
          </Do>
          {to(after, "next", "▶")}{" "}
          {kind !== "switch" && from && (
            <Choice
              label={`${label} goes on`}
              does="motion.setKeyShape"
              value={from.shape in SHAPES ? from.shape : "auto"}
              options={Object.entries(SHAPES)}
              choose={async (shape) => {
                const { from } = await keysNow();
                return from ? tell("motion.setKeyShape", from, { shape }) : false;
              }}
            />
          )}{" "}
          off: {say(is, off)}
        </>
      )}{" "}
      <span data-from={is.from}>● {FROM[is.from]}</span> {is.say}{" "}
      <Covered {...{ engine, is }} placement={of} t={now.t} />
      {kind !== "switch" && from?.shape === "free" && (
        <Handles
          {...{ label, from, seenShot, about }}
          to={next}
          args={({ own }) => ({ of, field, own })}
        />
      )}
    </div>
  );
});

type TypedProps = Pick<Props, "engine"> & {
  is: Row;
  label: string;
  set: (v: unknown) => Promise<boolean>;
  /** What says that it is about this value at this moment. */
  args: object;
  seenShot: string | undefined;
  about: string;
  ask: () => Promise<number[] | undefined>;
};
const AS: Record<string, As> = { "°": "angle", m: "length", mm: "lens", K: "temperature" };

/** The value at this moment, which another one replaces only here. */
function Typed({ engine, is, label, set, args, seenShot, about, ask }: TypedProps) {
  const { field, kind, value, unit } = is;
  const does = "motion.setValueKey";
  if (kind === "switch") {
    const change = () => set(typeof value === "boolean" ? !value : +!isOn(value));
    return (
      <label>
        <input type="checkbox" data-do={does} checked={isOn(value)} onChange={change} />
        {label}
      </label>
    );
  }
  const key = { does, about, ask, seen: seenShot } as const;
  if (isColor(value)) {
    const keys = (v: Color, ids: object) => ({ ...args, v, ...ids });
    return <ColorField {...{ engine, label, ...key }} color={value} surface args={keys} />;
  }
  const all = numbersIn(value);
  const one = isEven(field, all);
  const names = all.length === 1 || one ? [label] : all.map((_, at) => `${label} ${"xyz"[at]}`);
  return (
    <Numbers
      {...key}
      as={AS[unit] ?? "number"}
      labels={names}
      values={one ? all.slice(0, 1) : all}
      show={short}
      unit=""
      args={(to, { ids }) => {
        const v = withNumbers(value, one ? all.map(() => to[0] ?? 0) : to);
        return { ...args, v, ...ids };
      }}
    />
  );
}

type HandlesProps = {
  label: string;
  from: ValueKey;
  to: ValueKey | undefined;
  /** What says that it is about this key. */
  args: (key: ValueKey) => object;
  seenShot: string | undefined;
  about: string;
};

/** How far the two handles between two keys are from these: in time, and in what it is. */
function Handles({ label, from, to, args, seenShot, about }: HandlesProps) {
  const one = (side: "in" | "out", key: ValueKey | undefined) => {
    const handle = key?.[side];
    if (!key || !handle) return null;
    const all = numbersIn(handle.v);
    const names = all.map((_, at) => `${label} ${side} by${all.length > 1 ? ` ${at + 1}` : ""}`);
    return (
      <>
        <Numbers
          about={about}
          as="shift"
          labels={[`${label} ${side} after`]}
          values={[handle.t]}
          does="motion.setKeyShape"
          seen={seenShot}
          args={([t = 0]) => ({ ...args(key), [side]: { ...handle, t } })}
        />
        <Numbers
          about={about}
          as="number"
          labels={names}
          values={all}
          show={short}
          does="motion.setKeyShape"
          seen={seenShot}
          args={(to) => ({ ...args(key), [side]: { ...handle, v: withNumbers(handle.v, to) } })}
        />
      </>
    );
  };
  return (
    <div>
      {one("out", from)}
      {one("in", to)}
    </div>
  );
}

/** How to go to a moment of the scene, and why not when this shot does not show it. */
export function useEnds(engine: Engine | undefined, now: Now) {
  const { film } = now;
  const frame = (n: number) => ({ film: film?.id, n, point: [0, 0], aspect: 1 });
  const at = (said: object | undefined) => (said && "t" in said ? (said.t as number) : undefined);
  const first = at(useWatch(film && engine, "view.pick", frame(film?.first ?? 0)));
  const last = at(useWatch(film && engine, "view.pick", frame(film?.last ?? 0)));
  const known = film !== undefined && first !== undefined && last !== undefined;
  const step = known ? Math.abs(last - first) / Math.max(1, film.last - film.first) : 0;
  const why = (t: number) => {
    if (!film) return undefined;
    if (!known) return "Not known yet";
    const [from, to] = [Math.min(first, last), Math.max(first, last)];
    const isIn = t >= from - step / 2 && t <= to + step / 2;
    return isIn ? undefined : "This shot does not show that moment";
  };
  const go = async (t: number) => {
    if (!film) return now.toSeconds(t / FLICKS_PER_SECOND);
    if (!known) return;
    // Time only goes one way in a shot, so that halving finds the picture.
    const tOf = async (n: number) => at(await engine?.ask("view.pick", frame(n))) ?? t;
    let [low, high] = [film.first, film.last];
    while (low < high) {
      const middle = Math.floor((low + high) / 2);
      const is = await tOf(middle);
      if (last < first ? is <= t : is >= t) high = middle;
      else low = middle + 1;
    }
    const earlier = Math.max(film.first, low - 1);
    const [a, b] = [await tOf(earlier), await tOf(low)];
    now.toFrame(Math.abs(a - t) < Math.abs(b - t) ? earlier : low);
  };
  return { step, why, go };
}
