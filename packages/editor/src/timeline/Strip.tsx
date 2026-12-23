import type { Engine } from "../bridge/engine.ts";
import { newId } from "../bridge/id.ts";
import type { Command, FilmFrames, FilmLook, Look, Outline } from "../bridge/messages.ts";
import { FLICKS_PER_SECOND, flicks, nearestFrame, startOf } from "../bridge/time.ts";
import { Choice } from "../Choice.tsx";
import { byId, camerasIn, shotAt } from "../names.ts";
import type { Seen } from "../seen.ts";
import { useSteady } from "../use.ts";
import { Blocks, type Joint } from "./Blocks.tsx";
import type { Time } from "./Timeline.tsx";

const NEW_LENGTH = 2 * FLICKS_PER_SECOND;

export type StripProps = {
  engine: Engine | undefined;
  outline: Outline;
  film: Outline["films"][number];
  /** The frames of this film, as soon as they are known. */
  frames: FilmFrames | undefined;
  /** What is on screen, which can be a scene. */
  seen: Seen;
  look: Look | FilmLook;
  time: Time;
  playing: boolean;
  chosen: string;
  choose: (id: string) => void;
  joint: Joint | undefined;
  chooseJoint: (joint: Joint) => void;
  /** Whether a press on a block cuts there. */
  tool: boolean;
  setTool: (tool: boolean) => void;
  /** Cuts the film right before this frame. */
  cut: (n: number) => void;
  /** The frame on screen right now. */
  here: () => number;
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

  const press = useSteady((id: string) => {
    choose(id);
    const is = frames?.shots.find(({ shot }) => shot === id);
    if (is && is.frames > 0) props.go(is.first);
  });
  const pressJoint = useSteady(props.chooseJoint);
  const cut = useSteady((part: number) => {
    const n = nearestFrame(part * whole, film.fps);
    if (n > 0 && n < nearestFrame(whole, film.fps)) props.cut(n);
  });
  const reorder = useSteady((shot: string, after: string | null) => {
    run({ name: "shot.reorder", args: { shot, after } });
  });

  const add = async () => {
    const args = { id: newId("sh"), film: film.id, ...whatIsSeen(props) };
    if (!(await run({ name: "shot.add", args }))) return;
    choose(args.id);
    // The next one goes after this one, and so on.
    const before = args.after ? row.findIndex(({ id }) => id === args.after) + 1 : row.length;
    if (isSeen) props.go(nearestFrame(lengthOf(row.slice(0, before)), film.fps));
  };
  const adds = (label: string) => (
    <button type="button" data-do="shot.add" disabled={outline.scenes.length === 0} onClick={add}>
      {label}
    </button>
  );
  if (row.length === 0) {
    return (
      <fieldset disabled={props.disabled} aria-label="Shots">
        {adds("Make a shot")}
      </fieldset>
    );
  }

  const now = !playing && "shot" in look ? look.shot : undefined;
  return (
    <fieldset disabled={props.disabled} aria-label="Shots">
      <div className="strip">
        <Blocks
          engine={props.engine}
          outline={outline}
          film={film}
          now={now}
          chosen={chosen}
          joint={props.joint}
          tool={tool}
          press={press}
          pressJoint={pressJoint}
          cut={cut}
          reorder={reorder}
        />
        {isSeen && whole > 0 && (
          <i
            data-head
            style={{ transform: `translateX(${(startOf(seen.n, film.fps) / whole) * 100}%)` }}
          />
        )}
      </div>
      {adds("+ Shot")}{" "}
      <button
        type="button"
        data-do="shot.split"
        disabled={!isSeen}
        onClick={() => props.cut(props.here())}
      >
        Cut here
      </button>{" "}
      <button
        type="button"
        data-do="view.tool"
        aria-pressed={tool}
        onClick={() => props.setTool(!tool)}
      >
        Cut tool
      </button>{" "}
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
      />
    </fieldset>
  );
}

/** How long those of the shots are that are on. */
function lengthOf(shots: Outline["shots"]): number {
  return shots.reduce((all, shot) => all + (shot.off ? 0 : Math.max(shot.length, 0)), 0);
}

/** What a new shot has to show what is on screen: right after that shot, or the chosen one. */
function whatIsSeen({ outline, film, seen, look, time, chosen }: StripProps) {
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
  return { scene, camera, t, length: NEW_LENGTH, after };
}
