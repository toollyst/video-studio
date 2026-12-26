import { memo, useState } from "react";
import type { Engine } from "../bridge/engine.ts";
import { newId } from "../bridge/id.ts";
import type { Args, Command, Name, Outline, RigLevel, RigSpan } from "../bridge/messages.ts";
import { FLICKS_PER_SECOND, flicks } from "../bridge/time.ts";
import { Choice } from "../Choice.tsx";
import { Do } from "../Do.tsx";
import type { Chosen } from "../move/layer.ts";
import { useSame, useSteady, useWatch } from "../use.ts";
import { IN_ITS_OWN, useClock } from "./Clock.tsx";
import { targetsOf } from "./Facing.tsx";
import { Fields, numberIn } from "./Fields.tsx";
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
type Tell = (name: Name, args: object, then?: boolean) => Promise<boolean>;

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
const seconds = (time: number) => String(Math.round((time / FLICKS_PER_SECOND) * 1000) / 1000);
const short = (time: number) => (time / FLICKS_PER_SECOND).toFixed(1);
const round = (x: number) => String(Math.round(x * 1e6) / 1e6);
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
  const said = useWatch(t === undefined ? undefined : engine, "camera.explain", args);
  const [last, setLast] = useState(said);
  const clock = useClock(engine, placement.id);
  if (said && said !== last) setLast(said);
  const { when = { t: 0 }, shot: seenShot } = now.moment ?? {};
  /** `then` is whether it is about the moment on screen. */
  const tell = useSteady((name: Name, args: object, then = false) => {
    const ids = name === "camera.deleteSpan" ? {} : { take: newId("tk"), layer: newId("ly") };
    const stays = !then && "kind" in args && args.kind === "stay";
    const here = stays && ("T" in when ? { nowT: when.T } : { now: when.t });
    const all = { placement: placement.id, ...args, ...(then ? when : {}), ...here, ...ids };
    return run({ name, args: all, ...(then || stays ? { seenShot } : {}) } as Command);
  });
  const targets = useSame(targetsOf(outline, placement));
  if (!last || !("levels" in last)) return null;
  return (
    <fieldset aria-label="Camera levels">
      <legend>Camera levels</legend>
      {clock?.usual === false && <p>{IN_ITS_OWN}</p>}
      {layer?.placement === placement.id && last.layer && last.layer !== layer.id && (
        <p>These are of another layer than the one that changes go into</p>
      )}
      {last.levels.map((one) => (
        <Row key={one.level} {...{ one, targets, tell }} back={(clock?.speed ?? 1) < 0} />
      ))}
    </fieldset>
  );
}

/** `back` is whether its own time runs back. */
type RowProps = { one: RigLevel; targets: Options; tell: Tell; back: boolean };

/** One level. It is only drawn again when it does something else itself. */
const Row = memo(function Row({ one, targets, tell, back }: RowProps) {
  const { on, spans, why } = one;
  const level = one.level as Level;
  const called = CALLED[level];
  const [chosen, choose] = useState(0);
  const [blend, setBlend] = useState("0.5");
  // One that is added comes between those that begin before and after it. It is chosen then.
  const [before, setBefore] = useState<RigSpan[]>();
  if (before && spans.length > before.length) {
    setBefore(undefined);
    const begins = (span?: RigSpan) => span && onScreen(span.range, back)[0];
    choose(spans.findIndex((span, n) => begins(span) !== begins(before[n])));
  }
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
  const set = (args: object) =>
    tell("camera.setRig", { level, ...(span ? { span: at } : {}), ...args });
  const values = (span?.values ?? {}) as Record<string, number>;
  const numbers = Object.entries(NUMBERS[kind] ?? {});
  const place = kind === "stay" || kind === "add";
  const add = async () => {
    const p = kind === "add" && span?.p ? { p: span.p } : {};
    const begun = { ...does(next ?? way), ...p, values, blend: flicks(numberIn(blend)) };
    setBefore(spans);
    if (!(await tell("camera.addSpan", { level, ...begun }, true))) setBefore(undefined);
  };
  const named = (span: RigSpan) => {
    const name = targets.find(([id]) => id === span.target)?.[1] ?? "something that is gone";
    const what = span.kind === "look" ? `look at ${name}` : span.kind;
    const [begins = null, stops = null] = onScreen(span.range, back);
    const since = begins === null ? "– " : short(begins);
    const until = stops === null ? " s –" : `${begins === null ? "" : "–"}${short(stops)} s`;
    const time = span.range ? since + until : "always";
    return `${time} · ${what} · ${short(span.blend)} s blend`;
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
      {why}
      <ol>
        {spans.map((span) => (
          <li key={span.span}>
            <Do
              name="camera.explain"
              aria-pressed={span.span === at}
              onClick={() => choose(span.span)}
            >
              {named(span)}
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
        <Fields
          labels={["x", "y", "z"].map((axis) => `${called} ${axis} m`)}
          values={(span?.p ?? [0, 0, 0]).map(round)}
          does="camera.setRig"
          enter={(texts) => set({ p: texts.map(numberIn) })}
        />
      )}
      {numbers.map(([name, label]) => (
        <Fields
          key={name}
          labels={[`${called} ${label}`]}
          values={[round(values[name] ?? 0)]}
          does="camera.setRig"
          enter={([text = ""]) => set({ values: { [name]: numberIn(text) } })}
        />
      ))}
      {kind === "shake" && <Shake {...{ span, values, tell }} />}
      {span && (
        <Fields
          labels={["from s", "for s", "blend s"].map((label) => `${called} ${label}`)}
          values={[
            ...[begins, lasts].map((time) => (time === null ? "" : seconds(time))),
            seconds(span.blend),
          ]}
          does="camera.setRig"
          enter={async ([from = "", long = "", blend = ""]) => {
            const time = (text: string) => flicks(numberIn(text));
            // An end or a beginning would go away with what is not a number.
            const isWrong = (text: string) => text.trim() !== "" && !Number.isFinite(time(text));
            if (isWrong(from) || isWrong(long)) return false;
            // What is shown is rounded. What nobody changed stays what it is.
            const is = (text: string, was: number | null) =>
              text === (was === null ? "" : seconds(was));
            if (is(from, begins) && is(long, lasts)) return set({ blend: time(blend) });
            const own = is(from, begins) ? begins : time(from);
            const ends = long.trim() ? { len: time(long) } : { always: true };
            return set({ ...(from.trim() ? { own } : {}), ...ends, blend: time(blend) });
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
        />{" "}
        s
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

type ShakeProps = { span: RigSpan | undefined; values: Record<string, number>; tell: Tell };

/** How a hand holds it. */
function Shake({ span, values, tell }: ShakeProps) {
  const fields = [
    ["size", "Hand size % of the picture", (values.size ?? 0) * 100, 100],
    ["roll", "Hand roll °", values.roll ?? 0, 1],
    ["speed", "Hand speed", values.speed ?? 1, 1],
    ["seed", "Hand seed", span?.seed ?? 0, 1],
  ] as const;
  return fields.map(([name, label, is, by]) => (
    <Fields
      key={name}
      labels={[label]}
      values={[span ? round(is) : ""]}
      does="camera.setShake"
      enter={([text = ""]) => {
        const which = span ? { span: span.span } : {};
        return tell("camera.setShake", { ...which, [name]: numberIn(text) / by });
      }}
    />
  ));
}
