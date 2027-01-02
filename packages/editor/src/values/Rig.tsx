import { Choice, useSame, useSteady } from "@kopfkino/ui";
import { memo, useState } from "react";
import type { Engine } from "../bridge/engine.ts";
import { newId } from "../bridge/id.ts";
import type { Args, Command, Name, Outline, RigLevel, RigSpan } from "../bridge/messages.ts";
import { FLICKS_PER_SECOND } from "../bridge/time.ts";
import { Do } from "../Do.tsx";
import { type Chosen, into } from "../move/layer.ts";
import { useWatch } from "../use.ts";
import { IN_ITS_OWN, useClock } from "./Clock.tsx";
import { useLayerName } from "./Covered.tsx";
import { targetsOf } from "./Facing.tsx";
import { useFilmTime } from "./film.ts";
import { short as exact, type How, Numbers, useLength, useTimeText } from "./Numbers.tsx";
import type { Now } from "./OverTime.tsx";

type Props = {
  engine: Engine | undefined;
  outline: Outline;
  placement: Outline["placements"][number];
  now: Now;
  /** The one that was chosen: what is changed goes into that. */
  layer: Chosen | undefined;
  run: (command: Command) => Promise<boolean>;
};
type Level = Args["camera.setRig"]["level"];
type Options = [id: string, name: string][];
type Said = object | undefined | Promise<object | undefined>;
type Tell = (name: Name, args: Said, then?: boolean) => Promise<boolean>;
/** The arguments of a command about this camera. */
type About = (args: object, how: How) => object;

const CALLED: Record<Level, string> = {
  base: "Dolly",
  arm: "Arm",
  head: "Head",
  hand: "Hand",
  fix: "Fix",
};
const TURNS = { pan: "pan °", tilt: "tilt °", roll: "roll °" };
/** The numbers of each kind, and what they are called. */
const NUMBERS: Record<string, Record<string, string>> = {
  arm: { length: "length m", raise: "raise °", swing: "swing °" },
  look: TURNS,
  turn: TURNS,
  add: TURNS,
};
const FIRST: Record<Level, string> = {
  base: "path",
  arm: "arm",
  head: "turn",
  hand: "shake",
  fix: "add",
};
const round = (x: number) => exact(x, 6);
/** What begins at a moment of a time that runs back is there then, and ends this much later. */
const MOMENT = FLICKS_PER_SECOND / 1000;
/** When a part begins and stops on screen, in its own time. `null` is never. */
function onScreen(range: RigSpan["range"] | undefined, back: boolean) {
  const [from = null, end = null] = range ?? [];
  return back ? [end === null ? null : end - MOMENT, from] : [from, end];
}

/** What a camera stands on, from the ground to the hand, and what each level of that does now. */
export function Rig({ engine, outline, placement, now, layer, run }: Props) {
  // While it plays, the list stays as it was when that began. What is done is about what is seen.
  const [t, setT] = useState(now.t);
  if (now.t !== undefined && now.t !== t) setT(now.t);
  const args = { placement: placement.id, t };
  const asked = into("camera.explain", args, layer);
  const said = useWatch(t === undefined ? undefined : engine, "camera.explain", asked);
  const [last, setLast] = useState(said);
  const clock = useClock(engine, placement.id);
  if (said && said !== last) setLast(said);
  const { when = { t: 0 }, shot: seenShot } = now.moment ?? {};
  const about: About = useSteady((args, { ids }) => ({ placement: placement.id, ...args, ...ids }));
  /** `then` is whether it is about the moment on screen now, however long the arguments take. */
  const tell = useSteady(async (name: Name, says: Said, then = false) => {
    const args = await says;
    if (!args) return false;
    const ids = name === "camera.deleteSpan" ? {} : { take: newId("tk"), layer: newId("ly") };
    const stays = !then && "kind" in args && args.kind === "stay";
    const here = stays && ("T" in when ? { nowT: when.T } : { now: when.t });
    const all = { placement: placement.id, ...args, ...(then ? when : {}), ...here, ...ids };
    return run({ name, args: all, ...(then || stays ? { seenShot } : {}) } as Command);
  });
  const targets = useSame(targetsOf(outline, placement));
  // Another layer can say on what it stands. That is what is seen then.
  const is = last && "levels" in last ? last : undefined;
  const by = is && is.decides !== is.layer ? is.decides : null;
  const more = useWatch(by ? engine : undefined, "camera.explain", { ...args, into: by });
  const other = by && more && "levels" in more ? more.levels : undefined;
  const byName = useLayerName(engine, placement.id, t, by);
  if (!last || !("levels" in last)) return null;
  return (
    <fieldset aria-label="Camera levels">
      <legend>Camera levels</legend>
      {clock?.usual === false && <p>{IN_ITS_OWN}</p>}
      {last.levels.map((one) => (
        <Row
          key={one.level}
          {...{ one, targets, tell, about, engine }}
          seen={other && `${byName}: ${briefly(byLevel(other, one.level), targets)}`}
          back={(clock?.speed ?? 1) < 0}
          // What is in its own time is no moment of the scene.
          film={clock?.usual ? now.film?.id : undefined}
          scene={placement.scene}
          shot={now.moment?.shot}
        />
      ))}
    </fieldset>
  );
}

const byLevel = (all: RigLevel[], level: string) => all.find((one) => one.level === level);

const lookedAt = (targets: Options, { target }: RigSpan) =>
  targets.find(([id]) => id === target)?.[1] ?? "something that is gone";

/** What a level does now, in a few words. */
function briefly(one: RigLevel | undefined, targets: Options): string {
  const all = one?.counts ? one.spans.filter(({ weight }) => weight > 0) : [];
  const said = all.map((span) => {
    if (span.kind === "look") return `look at ${lookedAt(targets, span)}`;
    const values = span.values as Record<string, number>;
    const numbers = Object.entries(NUMBERS[span.kind] ?? {}).map(([name, label]) => {
      const [called, unit] = label.split(" ");
      return `${called} ${round(values[name] ?? 0)}${unit === "°" ? "°" : ` ${unit}`}`;
    });
    return [span.kind, ...numbers].join(", ");
  });
  return said.join(" · ") || (one?.level === "base" ? "its path" : "nothing");
}

/** `back` is whether its own time runs back. */
type RowProps = {
  one: RigLevel;
  /** What another layer says instead, when that is seen. */
  seen: string | undefined;
  targets: Options;
  tell: Tell;
  about: About;
  back: boolean;
} & Pick<Parameters<typeof useFilmTime>[0], "engine" | "film" | "scene" | "shot">;

/** One level. It is only drawn again when it does something else itself. */
const Row = memo(function Row({ one, seen, targets, tell, about, back, ...where }: RowProps) {
  const { on, spans, why } = one;
  const level = one.level as Level;
  const called = CALLED[level];
  const [chosen, choose] = useState(0);
  const [blend, setBlend] = useState("0.5s");
  const lengthOf = useLength();
  const textOf = useTimeText();
  // One that is added comes between those that begin before and after it. It is chosen then.
  const [before, setBefore] = useState<RigSpan[]>();
  if (before && spans.length > before.length) {
    setBefore(undefined);
    const begins = (span?: RigSpan) => span && onScreen(span.range, back)[0];
    choose(spans.findIndex((span, n) => begins(span) !== begins(before[n])));
  }
  // Two for each: when it begins and when it stops.
  const times = spans.flatMap(({ range }) => {
    const [begins, stops] = onScreen(range, back);
    return [begins ?? 0, stops ?? 0];
  });
  const film = useFilmTime(where, times);
  const at = Math.min(chosen, Math.max(spans.length - 1, 0));
  const span: RigSpan | undefined = spans[at];
  const kind = span?.kind ?? FIRST[level];
  const [begins = null, stops = null] = onScreen(span?.range, back);
  const lasts = begins === null || stops === null ? null : Math.abs(stops - begins);
  const ways: Options =
    level === "base"
      ? [
          ["path", "Its path"],
          ["stay", "Stays in one place"],
        ]
      : level === "head"
        ? [["turn", "Nothing, it turns"], ...targets]
        : [];
  const way = kind === "look" ? (span?.target ?? "") : kind;
  /** What says that it does this. */
  const does = (way: string) => {
    if (level === "head" && way !== "turn") return { kind: "look", target: way };
    return { kind: way };
  };
  const [next, setNext] = useState<string>();
  const its = { level, ...(span ? { span: at } : {}) };
  const set = (args: object) => tell("camera.setRig", { ...its, ...args });
  const values = (span?.values ?? {}) as Record<string, number>;
  const numbers = Object.entries(NUMBERS[kind] ?? {});
  const place = kind === "stay" || kind === "add";
  const add = async () => {
    const p = kind === "add" && span?.p ? { p: span.p } : {};
    const begun = async () => {
      const within = await lengthOf(blend);
      if (within === undefined) return undefined;
      return { level, ...does(next ?? way), ...p, values, blend: within };
    };
    setBefore(spans);
    if (!(await tell("camera.addSpan", begun(), true))) setBefore(undefined);
  };
  const named = (span: RigSpan, at: number) => {
    const what = span.kind === "look" ? `look at ${lookedAt(targets, span)}` : span.kind;
    const [begins = null, stops = null] = onScreen(span.range, back);
    const since = begins === null ? "– " : film.text(2 * at);
    const until = stops === null ? " –" : `${begins === null ? "" : "–"}${film.text(2 * at + 1)}`;
    const time = span.range ? since + until : "always";
    return `${time} · ${what} · ${textOf(span.blend)} blend`;
  };
  return (
    <div data-level={level} data-counts={one.counts}>
      <label>
        <input
          type="checkbox"
          data-do="camera.setRig"
          aria-label={`${called}: On`}
          checked={on}
          onChange={({ target }) => tell("camera.setRig", { level, on: target.checked })}
        />
        <strong>{called}</strong>
      </label>{" "}
      {why} {seen && <span data-seen-instead>{seen}</span>}
      <ol>
        {spans.map((span, at_) => (
          <li key={span.span}>
            <Do
              name="camera.explain"
              aria-pressed={span.span === at}
              onClick={() => choose(span.span)}
            >
              {named(span, at_)}
            </Do>{" "}
            {Math.round(span.weight * 100)}%
          </li>
        ))}
      </ol>
      {ways.length > 0 && (
        <Choice
          label={level === "head" ? "Look at" : "Where it goes"}
          does="camera.setRig"
          value={way}
          options={ways}
          choose={(way) => set(does(way))}
        />
      )}{" "}
      {place && (
        <Numbers
          about={String(at)}
          as="length"
          labels={["x", "y", "z"].map((axis) => `${called} ${axis} m`)}
          values={span?.p ?? [0, 0, 0]}
          show={round}
          unit=""
          does="camera.setRig"
          args={(p, how) => about({ ...its, p }, how)}
        />
      )}
      {numbers.map(([name, label]) => (
        <Numbers
          key={name}
          about={String(at)}
          as={name === "length" ? "length" : "angle"}
          labels={[`${called} ${label}`]}
          values={[values[name] ?? 0]}
          show={round}
          unit=""
          does="camera.setRig"
          args={([to], how) => about({ ...its, values: { [name]: to } }, how)}
        />
      ))}
      {kind === "shake" && <Shake {...{ span, values, about, tell }} />}
      {span && (
        <Numbers
          about={String(at)}
          as="moment"
          inFilm={film.as === "film" ? 0 : undefined}
          labels={["from", "for", "blend"].map((label) => `${called} ${label}`)}
          values={[
            begins === null ? Number.NaN : film.value(2 * at),
            lasts ?? Number.NaN,
            span.blend,
          ]}
          empty
          does="camera.setRig"
          args={async ([to = 0, long = 0, blend = 0], how) => {
            const stays = Number.isNaN(to) || to === film.value(2 * at);
            const was = Number.isNaN(to) ? to : (begins ?? to);
            const from = stays ? was : await film.ofScene(2 * at, to, how.hand);
            if (from === undefined) return undefined;
            const its = { level, span: at, blend };
            if (Number.isNaN(blend)) return undefined;
            // An empty end or beginning is none.
            if (how.at === 2) return about(its, how);
            const own = Number.isNaN(from) ? {} : { own: from };
            const ends = Number.isNaN(long) ? { always: true } : { len: long };
            return about({ ...its, ...own, ...ends }, how);
          }}
        />
      )}
      {ways.length > 0 && (
        <Choice
          label="From here on"
          does="camera.addSpan"
          value={next ?? way}
          options={ways}
          choose={setNext}
          atOnce
        />
      )}{" "}
      <label>
        coming in within{" "}
        <input
          size={4}
          data-do="camera.addSpan"
          aria-label={`${called}: how long the new one comes in`}
          value={blend}
          onChange={({ target }) => setBlend(target.value)}
        />
      </label>{" "}
      <Do name="camera.addSpan" onClick={add}>
        Add span
      </Do>{" "}
      <Do
        name="camera.deleteSpan"
        off={span ? undefined : "There is no span"}
        onClick={() => tell("camera.deleteSpan", { level, span: at })}
      >
        Delete span
      </Do>
    </div>
  );
});

type ShakeProps = {
  span: RigSpan | undefined;
  values: Record<string, number>;
  about: About;
  tell: Tell;
};

/** How a hand holds it. */
function Shake({ span, values, about, tell }: ShakeProps) {
  const fields = [
    ["size", "Hand size % of the picture", (values.size ?? 0) * 100, 100],
    ["roll", "Hand roll °", values.roll ?? 0, 1],
    ["speed", "Hand speed", values.speed ?? 1, 1],
    ["seed", "Hand seed", span?.seed ?? 0, 1],
  ] as const;
  const waves = span?.waves ?? [];
  const goes = (all: [number, number][]) => ({ ...(span && { span: span.span }), waves: all });
  const does = "camera.setShake";
  const change = (all: [number, number][]) => () => tell(does, goes(all));
  return (
    <>
      {fields.map(([name, label, is, by]) => (
        <Numbers
          key={name}
          about={String(span?.span ?? 0)}
          as={name === "roll" ? "angle" : name === "size" ? "percent" : "number"}
          labels={[label]}
          values={[span ? is : Number.NaN]}
          show={round}
          unit=""
          {...(name === "seed" && { step: 1 })}
          does="camera.setShake"
          args={([to = 0], how) =>
            about({ ...(span && { span: span.span }), [name]: to / by }, how)
          }
        />
      ))}
      {waves.map((wave, at) => (
        // biome-ignore lint/suspicious/noArrayIndexKey: they have nothing but their place
        <div key={at}>
          <Numbers
            about={`${span?.span ?? 0} ${at}`}
            as="number"
            labels={[`Hand wave ${at + 1}, how fast`, `Hand wave ${at + 1}, how much`]}
            values={[...wave]}
            show={round}
            unit=""
            min={0.001}
            does={does}
            args={([fast = 1, much = 1], how) => about(goes(waves.with(at, [fast, much])), how)}
          />{" "}
          {waves.length > 1 && (
            <Do
              name={does}
              onClick={change(waves.toSpliced(at, 1))}
              aria-label={`No hand wave ${at + 1}`}
            >
              ×
            </Do>
          )}
        </div>
      ))}
      {span && (
        <Do name={does} onClick={change([...waves, [2 * (waves.at(-1)?.[0] ?? 1), 0.1]])}>
          + Hand wave
        </Do>
      )}
    </>
  );
}
