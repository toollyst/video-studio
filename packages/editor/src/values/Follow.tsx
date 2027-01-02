import { Choice } from "@kopfkino/ui";
import { useState } from "react";
import type { Drag } from "../bridge/drag.ts";
import type { Engine } from "../bridge/engine.ts";
import { newId } from "../bridge/id.ts";
import type { Args, Command, Follow as Followed, Outline, Point } from "../bridge/messages.ts";
import { Do } from "../Do.tsx";
import { type Chosen, into } from "../move/layer.ts";
import { placementName } from "../names.ts";
import { useWatch } from "../use.ts";
import { IN_ITS_OWN, useClock } from "./Clock.tsx";
import { targetsOf } from "./Facing.tsx";
import { useFilmTime } from "./film.ts";
import { short as exact, type How, Numbers, useTimeText } from "./Numbers.tsx";
import type { Now } from "./OverTime.tsx";
import { Slider } from "./Slider.tsx";

type Asked = Args["camera.follow"];
type Props = {
  engine: Engine | undefined;
  outline: Outline;
  placement: Outline["placements"][number];
  now: Now;
  /** The one that was chosen: what is changed goes into that. */
  layer: Chosen | undefined;
  run: (command: Command) => Promise<boolean>;
  drag: (name: string, seenShot?: string) => Drag;
};

const WORLD = "world";
const SIDES: [string, string][] = [
  ["", "As it stands"],
  ["back", "Behind"],
  ["front", "In front"],
  ["left", "Left"],
  ["right", "Right"],
];
const WHENS: [string, string][] = [
  ["late", "A little late"],
  ["exact", "Exactly"],
  ["early", "Ahead"],
];
// Rounded first, so that nothing is ever shown as -0.00.
const short = (x: number) => (Math.round(x * 100) / 100 + 0).toFixed(2);
const round = (x: number) => exact(x, 6);

/** The one that counts at the moment that was asked for. */
const heard = (said: Followed) =>
  said.now === null ? null : said.now < 0 ? said.always : said.spans.find(is(said.now))?.is;
const is = (n: number) => (one: Followed["spans"][number]) => one.span === n;

/** What it follows, and how. */
export function Follow({ engine, outline, placement, now, layer, run, drag }: Props) {
  const { id } = placement;
  // While it plays, the fields stay as they were when that began. "From here on" is what is seen.
  const [t, setT] = useState(now.t);
  if (now.t !== undefined && now.t !== t) setT(now.t);
  const args = into("motion.follow", { placement: id, t: t ?? 0 }, layer);
  const answer = useWatch(t === undefined ? undefined : engine, "motion.follow", args);
  const clock = useClock(engine, id);
  const textOf = useTimeText();
  const [last, setLast] = useState(answer);
  if (answer && answer !== last) setLast(answer);
  const targets = targetsOf(outline, placement);
  const [next, setNext] = useState(WORLD);
  // What is in its own time is no moment of the scene.
  const film = useFilmTime(
    {
      engine,
      film: clock?.usual ? now.film?.id : undefined,
      scene: placement.scene,
      shot: now.moment?.shot,
    },
    last && "spans" in last ? last.spans.map(({ is }) => is.from ?? 0) : [],
  );
  if (!last || !("spans" in last)) return null;
  const one = heard(last);
  const { when = { t: 0 }, shot: seenShot } = now.moment ?? {};
  const tell = (more: Partial<Asked>, seen = false) => {
    const ids = { take: newId("tk"), layer: newId("ly") };
    const all = { placement: id, ...(seen ? when : {}), ...more, ...ids };
    return run({ name: "camera.follow", args: all, ...(seen ? { seenShot } : {}) } as Command);
  };
  /** Which one that is by now, when something else was done meanwhile. */
  const about = async (more: Partial<Asked> | ((of: Followed) => Partial<Asked>)) => {
    const said = await engine?.ask("motion.follow", args);
    const fresh = said && "spans" in said ? said : last;
    const { now: n } = fresh;
    const which = n !== null && n >= 0 ? { span: n } : {};
    return { ...which, ...(typeof more === "function" ? more(fresh) : more) };
  };
  const set = async (more: Parameters<typeof about>[0], seen = false) =>
    tell(await about(more), seen);
  const typed = async (more: Parameters<typeof about>[0], { ids }: How) => ({
    ...{ placement: id, ...(await about(more)) },
    ...ids,
  });
  const side = async (name: string) => {
    const side = name as NonNullable<Asked["side"]>;
    if (one?.side || !side) return set({ side });
    // It comes to that side from as far away and as high as it is.
    const at = await engine?.ask("where", { placements: [id, one?.target ?? id], t: t ?? 0 });
    const [mine, its] = at && "all" in at ? at.all : [];
    const up = mine && its && "p" in mine && "p" in its ? mine.p[1] - its.p[1] : 0;
    return set((fresh) => ({
      side,
      distance: Math.sqrt(Math.max((fresh.away ?? 0) ** 2 - up ** 2, 0)),
      offset: [0, up, 0],
    }));
  };
  const others = targets.filter(([id]) => id !== one?.target);
  // What it follows by now is not in the list, so that cannot be what is meant.
  const goes = others.some(([id]) => id === next) ? next : WORLD;
  const named = (target: string | null) =>
    target === null ? "nothing" : placementName(outline, target) || "something that is gone";
  const gone: [string, string][] = one?.targetGone ? [[one.target ?? "", "something gone"]] : [];
  const stays: [string, string][] = one && one.target === null ? [[WORLD, "The world"]] : [];
  return (
    <fieldset aria-label="Follow">
      <legend>Follow</legend>
      <Choice
        label="Follows"
        does="camera.follow"
        value={one ? (one.target ?? WORLD) : ""}
        options={[["", "Nothing"], ...stays, ...gone, ...targets]}
        choose={(target) => (target ? set({ target }, true) : set({ kind: "off" }))}
      />
      {one?.target && (
        <>
          <Choice
            label="Follow side"
            does="camera.follow"
            value={one.side}
            options={SIDES}
            choose={side}
          />
          {one.side && (
            <Numbers
              about={now.about}
              as="length"
              labels={["Follow distance m"]}
              values={[one.distance]}
              show={round}
              unit=""
              min={0}
              does="camera.follow"
              args={([distance = 0], how) => typed({ distance }, how)}
            />
          )}
        </>
      )}
      {one && (
        <Numbers
          about={`${now.about} ${one.side}`}
          as="length"
          labels={
            one.target && one.side
              ? ["Follow right m", "Follow up m", "Follow back m"]
              : ["Follow x m", "Follow y m", "Follow z m"]
          }
          values={one.offset}
          show={round}
          unit=""
          does="camera.follow"
          // The answer comes later than the command, so the others are asked for again.
          args={(values, how) =>
            typed((fresh) => {
              const { offset } = heard(fresh) ?? one;
              return { offset: offset.with(how.at, values[how.at] ?? 0) as Point };
            }, how)
          }
        />
      )}
      {one?.target && (
        <>
          <Numbers
            about={now.about}
            as="duration"
            labels={["Follow softness s"]}
            values={[one.soft]}
            show={round}
            unit=""
            min={0}
            does="camera.follow"
            args={([soft = 0], how) => typed({ soft }, how)}
          />
          <Slider
            label="Follow softness"
            is={one.soft}
            min={0}
            max={3}
            step={0.05}
            does="camera.follow"
            args={(soft) => ({
              placement: id,
              ...(last.now !== null && last.now >= 0 ? { span: last.now } : {}),
              soft,
            })}
            drag={drag}
          />
          <Choice
            label="Follow when"
            does="camera.follow"
            value={one.when}
            options={WHENS}
            choose={(when) => set({ when } as Partial<Asked>)}
          />
          <Numbers
            about={now.about}
            as="length"
            labels={["Follow limit m"]}
            values={[one.limit ?? Number.NaN]}
            show={round}
            unit=""
            empty
            min={0}
            does="camera.follow"
            args={([x = 0], how) => typed({ limit: Number.isNaN(x) ? null : x }, how)}
          />
          {one.limit === null && <small>{short(one.limitIs)} m by itself</small>}
        </>
      )}
      <p>
        <Choice
          label="From here on"
          does="camera.follow"
          value={goes}
          options={[[WORLD, "the world"], ...others]}
          choose={setNext}
          atOnce
        />{" "}
        <Do
          name="camera.follow"
          onClick={() =>
            tell({ fromHere: true, ...(goes === WORLD ? { kind: WORLD } : { target: goes }) }, true)
          }
        >
          Change
        </Do>
      </p>
      {clock?.usual === false && (
        <p>While its own time holds still, that begins as soon as it goes on</p>
      )}
      {clock?.usual === false && last.spans.length > 0 && <p>{IN_ITS_OWN}</p>}
      <ol>
        {last.spans.map(({ span, is }, at) => (
          <li key={span}>
            {film.text(at)} · follows {named(is.target)} · {textOf(is.blend)} blend{" "}
            <Do name="camera.follow" onClick={() => tell({ kind: "off", span })}>
              Delete
            </Do>
          </li>
        ))}
      </ol>
      {one?.target && last.away !== null && (
        <p data-follow>
          {short(last.away)} m away,{" "}
          {last.late < 0 ? `${short(-last.late)} m ahead` : `${short(last.late)} m late`}
        </p>
      )}
      {last.why}
    </fieldset>
  );
}
