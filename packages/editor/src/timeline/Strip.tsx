import { Choice, type Slide, useSteady } from "@kopfkino/ui";
import { use, useState } from "react";
import type { Engine } from "../bridge/engine.ts";
import type { Command, FilmFrames, FilmLook, Look, Outline } from "../bridge/messages.ts";
import { FLICKS_PER_SECOND, flicks, lengthText, nearestFrame, startOf } from "../bridge/time.ts";
import { Do } from "../Do.tsx";
import { defaults } from "../defaults/defaults.ts";
import { byId, camerasIn, shotAt } from "../names.ts";
import type { Seen } from "../seen.ts";
import { CellsContext } from "../values/cells.ts";
import { Blocks, type Body, type Edge, type Joint } from "./Blocks.tsx";
import { useStretch, Wide } from "./Stretching.tsx";
import type { Time } from "./Timeline.tsx";
import type { useTwo } from "./useTwo.ts";

export type StripProps = {
  engine: Engine | undefined;
  outline: Outline;
  film: Outline["films"][number];
  /** The frames of this film, as soon as they are known. */
  frames: FilmFrames | undefined;
  /** What is on screen, which can be a scene. */
  seen: Seen;
  look: Look | FilmLook;
  playing: boolean;
  /** All that is chosen, which can be something else than shots. */
  chosen: string[];
  /** With `more` the others stay chosen. */
  choose: (id: string, more?: boolean) => void;
  joint: Joint | undefined;
  chooseJoint: (joint: Joint) => void;
  /** Whether somebody trims with the keys. */
  trims: boolean;
  /** Hears what a hand holds, and whenever that moves. */
  two: Pick<ReturnType<typeof useTwo>, "setHeld" | "changed">;
  /** Moments of the film that the edge of a shot can meet. */
  meets: () => number[];
  /** Whether a press on a block cuts there. */
  tool: boolean;
  /** Cuts the film right before this frame. */
  cut: (n: number) => void;
  /** Shows this frame of the film. */
  go: (n: number) => void;
  run: (command: Command) => Promise<boolean>;
  disabled: boolean;
};

/**
 * The shots of a film from the first to the last, each as wide as it is long. The big number
 * says where a shot stands, and the small one is its own and never changes. Those that are off
 * have no length, so they stand in lines of their own below, and as many lines as they need.
 */
export function Strip(props: StripProps) {
  const { outline, film, frames, seen, look, playing, chosen, choose, tool, run } = props;
  const row = outline.shots.filter((shot) => shot.film === film.id);
  const whole = lengthOf(row);
  const isSeen = seen.film?.id === film.id;
  const isStretched = (useStretch()?.times ?? 1) > 1;

  const press = useSteady((id: string, more: boolean) => {
    choose(id, more);
    if (more) return;
    const is = frames?.shots.find(({ shot }) => shot === id);
    if (is && is.frames > 0) props.go(is.first);
  });
  const pressJoint = useSteady(props.chooseJoint);
  const cut = useSteady((part: number) => {
    const n = nearestFrame(part * whole, film.fps);
    if (n > 0 && n < nearestFrame(whole, film.fps)) props.cut(n);
  });
  const reorder = useSteady((shot: string, after: string | null) => {
    const others = row.filter(({ id }) => id !== shot && chosen.includes(id));
    const with_ = chosen.includes(shot) ? others.map(({ id }) => id) : [];
    const args = { shot, ...(with_.length > 0 && { with: with_ }), after };
    run({ name: "shot.reorder", args });
  });
  const drag = use(CellsContext)?.drag;
  /** How far all of a shot was moved by now, as long as a hand does that. */
  const [far, setFar] = useState<string>();
  const move = (body: Body) => {
    const slips = "slip" in body;
    const shot = slips ? body.slip : body.slide;
    const on = frames?.shots.filter((is) => is.frames > 0) ?? [];
    const at = on.findIndex((is) => is.shot === shot);
    const [front, is, back] = [on[at - 1], on[at], on[at + 1]];
    const started = is && drag?.(slips ? "shot.slip" : "shot.slide");
    if (!started) return undefined;
    const before = seen.n;
    const isIn = before >= is.first && before < is.first + is.frames;
    const show = (n: number) => isSeen && !playing && props.go(n);
    const end = (how: () => Promise<void>, n: number) => () => {
      show(n);
      setFar(undefined);
      return how();
    };
    return {
      update: (part: number) => {
        const hand = nearestFrame(Math.abs(part) * whole, film.fps) * Math.sign(part);
        // Without one of them the engine says why it cannot be.
        const [least, most] = front && back ? [1 - front.frames, back.frames - 1] : [hand, hand];
        // What is pulled to the right comes from the left: that is earlier in the scene.
        const by = slips ? -hand : Math.max(Math.min(hand, most), least);
        started.update({ shot, by: Math.sign(by) * startOf(Math.abs(by), film.fps) });
        const name = byId(outline.shots, shot)?.number ?? "";
        // One that runs backwards has what is later in its scene at its beginning.
        const isBack = slips && (byId(outline.shots, shot)?.rate?.[0] ?? 1) < 0;
        const later = `${Math.abs(by)} ${Math.abs(by) === 1 ? "frame" : "frames"} ${by < 0 === isBack ? "later" : "earlier"}`;
        setFar(`${name}: ${slips ? "shows what is" : "comes"} ${later}`);
        if (slips) show(isIn ? before : is.first);
        else show(Math.max(is.first + by - 1, 0));
      },
      commit: end(started.commit, slips && !isIn ? is.first : before),
      cancel: end(started.cancel, before),
    };
  };
  const trim = useSteady((edge: Edge | Body, wide: number): Slide | undefined => {
    const is = pulled(edge, wide);
    if (!is) return undefined;
    props.two.setHeld(edge);
    const end = (how: () => void) => () => {
      props.two.setHeld(undefined);
      how();
    };
    return {
      update: (part) => {
        props.two.changed();
        is.update(part);
      },
      commit: end(is.commit),
      cancel: end(is.cancel),
    };
  });
  const pulled = (edge: Edge | Body, wide: number) => {
    if ("slip" in edge || "slide" in edge) return move(edge);
    const rolls = "back" in edge;
    const its = (id: string) => frames?.shots.find(({ shot }) => shot === id);
    const is = its(rolls ? edge.back : edge.shot);
    const started = is && drag?.(rolls ? "shot.roll" : "shot.trim");
    if (!started) return undefined;
    const before = seen.n;
    const at = is.first + ("edge" in edge && edge.edge === "end" ? is.frames : 0);
    const others = props.meets().map((t) => nearestFrame(t, film.fps) - at);
    const reach = nearestFrame((defaults.value.editor.hand.time / wide) * whole, film.fps);
    /** The frame at the edge: what is on screen says best where to cut. */
    const show = (n: number) => isSeen && !playing && props.go(n);
    const end = (how: () => Promise<void>) => () => {
      show(before);
      return how();
    };
    return {
      update: (part: number) => {
        // A hand stops where a shot has only one frame left.
        const front = rolls ? its(edge.front) : edge.edge === "end" ? is : undefined;
        const back = rolls || edge.edge === "start" ? is.frames - 1 : Number.POSITIVE_INFINITY;
        const least = front ? 1 - front.frames : Number.NEGATIVE_INFINITY;
        const hand = nearestFrame(part * whole, film.fps);
        const far = (other: number) => Math.abs(other - hand);
        const [met = hand] = others.toSorted((a, b) => far(a) - far(b));
        const more = Math.max(Math.min(far(met) <= reach ? met : hand, back), least);
        const by = Math.sign(more) * startOf(Math.abs(more), film.fps);
        started.update({ ...edge, by });
        if (rolls) show(is.first + more);
        else show(is.first + (edge.edge === "end" ? is.frames + more - 1 : 0));
      },
      commit: end(started.commit),
      cancel: end(started.cancel),
    };
  };

  if (row.length === 0) {
    return (
      <fieldset disabled={props.disabled} aria-label="Shots">
        No shots yet <Do name="shot.add">Make a shot</Do>
      </fieldset>
    );
  }

  const now = !playing && "shot" in look ? look.shot : undefined;
  const last = frames?.shots.at(-1)?.shot;
  const goesOn = frames?.goesOn ?? null;
  return (
    <fieldset disabled={props.disabled} aria-label="Shots">
      <Wide>
        <div className="strip">
          <Blocks
            engine={props.engine}
            outline={outline}
            film={film}
            frames={frames}
            now={now}
            chosen={chosen}
            joint={props.joint}
            tool={tool}
            isStretched={isStretched}
            press={press}
            pressJoint={pressJoint}
            cut={cut}
            reorder={reorder}
            trim={trim}
            slides={props.trims}
          />
          {far && (
            <div className="trims">
              <output data-trims>{far}</output>
            </div>
          )}
          {isSeen && whole > 0 && (
            <i
              data-head
              style={{ transform: `translateX(${(startOf(seen.n, film.fps) / whole) * 100}%)` }}
            />
          )}
        </div>
      </Wide>
      <Do name="shot.add">+ Shot</Do> <Do name="shot.split">Cut here</Do>{" "}
      <Do name="shot.trimTo" given={{ side: "start" }}>
        Drop before
      </Do>{" "}
      <Do name="shot.trimTo" given={{ side: "end" }}>
        Drop after
      </Do>{" "}
      <Do name="marker.add">+ Marker</Do>{" "}
      <Do name="view.tool" aria-pressed={tool}>
        Cut tool
      </Do>{" "}
      <Do name="trim.start" aria-pressed={props.trims}>
        Trim with the keys
      </Do>{" "}
      <Choice
        label="New numbers"
        does="project.setShotNumbers"
        value={outline.shotNumbers === "letters" ? "letters" : "tens"}
        options={[
          ["tens", "012-0030"],
          ["letters", "12A"],
        ]}
        choose={(to) => {
          const style = to === "letters" ? to : "tens";
          run({ name: "project.setShotNumbers", args: { style } });
        }}
      />{" "}
      <label>
        <input
          type="checkbox"
          data-do="film.setLastShotAuto"
          checked={frames?.lastShotAuto ?? false}
          onChange={({ target }) => {
            run({ name: "film.setLastShotAuto", args: { film: film.id, on: target.checked } });
          }}
        />{" "}
        The last shot gets longer by itself
      </label>
      {last && goesOn !== null && !frames?.lastShotAuto && (
        <span data-goes-on>
          {" "}
          · Its scene goes on for {lengthText(goesOn, film.fps)}{" "}
          <Do name="shot.trim" given={{ shot: last, edge: "end", by: goesOn }}>
            Show that too
          </Do>
        </span>
      )}
    </fieldset>
  );
}

/** How long those of the shots are that are on. */
export function lengthOf(shots: Outline["shots"]): number {
  return shots.reduce((all, shot) => all + (shot.off ? 0 : Math.max(shot.length, 0)), 0);
}

type Seeing = Pick<StripProps, "outline" | "film" | "seen" | "look"> & {
  chosen: string;
  time: Time;
};

/** What a new shot has to show what is on screen: right after that shot, or the chosen one. */
export function whatIsSeen({ outline, film, seen, look, time, chosen }: Seeing) {
  const shot = seen.film
    ? shotAt(outline, seen.film, nearestFrame(time.moment, seen.film.fps))
    : undefined;
  const scene = (shot ? shot.scene : seen.scene?.id) ?? outline.scenes[0]?.id ?? "";
  const wanted = shot ? shot.camera : seen.camera?.id;
  const cameras = camerasIn(outline, scene);
  const camera = (cameras.find(({ id }) => id === wanted) ?? cameras[0])?.id;
  const t = shot ? (shot.scene && "t" in look ? look.t : 0) : flicks(time.seconds);
  const beside = shot ?? byId(outline.shots, chosen);
  const after = beside?.film === film.id ? beside.id : undefined;
  const length = Math.round(defaults.value.editor.shots.next * FLICKS_PER_SECOND);
  return { scene, camera, t, length, after };
}
