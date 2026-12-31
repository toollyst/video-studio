import { type RefObject, useRef, useState } from "react";
import { refused } from "../all/app.ts";
import { chooseFile, type Engine } from "../bridge/engine.ts";
import { newId } from "../bridge/id.ts";
import type { Args, Command, Eye, FilmLook, Look, Outline } from "../bridge/messages.ts";
import type { Part } from "../bridge/parts.ts";
import { FLICKS_PER_SECOND, flicks, nearestFrame, startOf } from "../bridge/time.ts";
import { defaults } from "../defaults/defaults.ts";
import type { Moment } from "../move/hand.ts";
import { meets } from "../move/plane.ts";
import { nextName, shotAt } from "../names.ts";
import { placeOf } from "../place.ts";
import type { usePlan } from "../plan/usePlan.ts";
import type { Seen } from "../seen.ts";
import { lengthOf, whatIsSeen } from "../timeline/Strip.tsx";
import type { Time } from "../timeline/Timeline.tsx";
import { beginning, eyeOf, standing } from "../view/around.ts";

type Call = Args["batch"]["commands"][number];
type Later = typeof import("../later.ts");

type Needs = {
  running: RefObject<Engine | undefined>;
  outline: Outline | undefined;
  /** The film of the timeline. */
  film: Outline["films"][number] | undefined;
  seen: Seen;
  look: Look | FilmLook;
  /** From where somebody looks who does so through no camera. */
  eye: Eye | undefined;
  /** The scene that is on screen. */
  inView: string | undefined;
  time: Time;
  plan: ReturnType<typeof usePlan>;
  moment: (n: number, plan?: Eye) => Moment | undefined;
  atOnce: () => number;
  /** The sound that is chosen. The next one goes onto the same track. */
  tracked: string;
  chosen: string;
  panels: Part<Later>;
  later: Later | undefined;
  run: (command: Command) => Promise<boolean>;
  choose: (id: string) => void;
  chooseSound: (id: string) => void;
  chooseMarker: (marker: string) => void;
  goInFilm: (n: number) => void;
  /** Whether something in the scene is chosen. */
  isOfScene: boolean;
  /** Whether a new camera sees the same moment that is on screen. */
  same: boolean;
  /** There is a new camera in this scene. */
  came: (scene: string, camera: string, isSame: boolean) => void;
};

/** Puts something new into the scene, the film or its sound, where somebody is right now. */
export function useAdding(needs: Needs) {
  const { running, outline, film, seen, look, eye, inView, time, plan, moment, atOnce } = needs;
  const { tracked, chosen, panels, later, run, choose, chooseSound, chooseMarker } = needs;
  const { goInFilm, came } = needs;
  /** Something is on its way into a scene. Until it is there, a second press waits. */
  const [putting, setPutting] = useState(false);
  /** How long the one that was added last is silent at its beginning. */
  const [added, setAdded] = useState<{ sound: string; silence: number }>();
  /** Until the last sound that was chosen has its place. */
  const adding = useRef(Promise.resolve());

  /** A project without any scene gets its first one together with what is put into it. */
  function intoScene(name: string, scene: string, commands: Call[]): Command {
    const args = { id: scene, name: "Scene 1", newLocation: newId("lo") };
    const first: Call = { name: "scene.create", args };
    const all = outline?.scenes.length ? commands : [first, ...commands];
    return all[0] && all.length === 1 ? all[0] : { name: "batch", args: { name, commands: all } };
  }

  /** Until it is there, a second press waits. */
  async function put(command: Command, then?: () => void) {
    setPutting(true);
    const done = await run(command);
    setPutting(false);
    if (done) then?.();
    return done;
  }

  async function drop(id: string, entity?: Outline["entities"][number]) {
    if (!entity) return;
    const scene = inView ?? outline?.scenes[0]?.id ?? newId("sc");
    const args = { id, scene, entity: entity.id, ...placeOf(entity, look.camera) };
    const command: Call = { name: "placement.drop", args };
    return put(intoScene("Put in the scene", scene, [command]), () => choose(id));
  }

  /** Puts a camera to where one looks from. The first one of a project also gets a shot. */
  async function camera(
    { id, newEntity }: Pick<Args["camera.createFromView"], "id" | "newEntity">,
    from: Eye = eye ?? look.camera ?? beginning(),
  ) {
    if (!outline) return;
    const scene = inView ?? newId("sc");
    const names = outline.entities.map(({ name }) => name);
    const view = eyeOf(from);
    const length = Math.round(defaults.value.editor.shots.first * FLICKS_PER_SECOND);
    const isSame = needs.same;
    const args = { id, newEntity, scene, name: nextName("Camera", names), view };
    const commands: Call[] = [{ name: "camera.createFromView", args }];
    if (outline.shots.length === 0) {
      const its = film?.id ?? newId("fi");
      const create: Call = { name: "film.create", args: { id: its, name: "Film" } };
      if (outline.films.length === 0) commands.push(create);
      const shot = { id: newId("sh"), film: its, scene, camera: id, length };
      commands.push({ name: "shot.add", args: shot });
    }
    return put(intoScene("Place a camera", scene, commands), () => {
      came(scene, id, isSame);
    });
  }

  /** Puts a new camera where a hand lets go of it in the plan. It looks as somebody looks now. */
  const carryCamera = (from: PointerEvent) =>
    later?.intoPlan(window, from, async (point, aspect) => {
      const now = moment(atOnce(), plan.eye);
      const [engine, sight] = [running.current, plan.sight];
      if (!now || !engine || !sight) return;
      const said = await engine.ask("view.pick", { ...now.ask, point, aspect });
      const hit = "hits" in said ? said.hits.find(({ face }) => face !== null) : undefined;
      const at = hit?.at ?? meets(sight, { through: [0, 0, 0], normal: [0, 1, 0] }, point);
      if (!at) return;
      const ids = { id: newId("pl"), newEntity: newId("en") };
      camera(ids, standing(eye ?? look.camera ?? beginning(), at));
    });

  /** Lets somebody choose a sound, which begins at the frame somebody sees who does it. */
  async function sound({ track }: Args["sound.add"]) {
    const engine = running.current;
    if (!engine || !needs.film) return;
    const { id: film, fps } = needs.film;
    const at = seen.film ? atOnce() : nearestFrame(time.moment, fps);
    const file = await chooseFile("sound");
    if (!file) return refused("badValue", "no sound was chosen");
    // One that comes right after another goes onto the track that this one has to make first.
    const before = adding.current;
    const { promise, resolve: done } = Promise.withResolvers<void>();
    adding.current = promise;
    try {
      await before;
      const is = await engine.addSound(file);
      if ("refused" in is) return is;
      const { putSound } = panels.here ?? (await panels.get());
      const [all, shots] = await Promise.all([
        engine.ask("film.sounds", { film }),
        engine.ask("film.frames", { film }),
      ]);
      if ("refused" in all) return all;
      const id = newId("au");
      const its = all.sounds.find((one) => one.sound === tracked)?.track;
      const more = { tracks: all.tracks, track: track ?? its };
      const isShot = "frames" in shots && at < shots.frames;
      const isScene = !!(outline && shotAt(outline, needs.film, at)?.scene);
      const t = startOf(at, fps);
      if (!(await run(putSound({ id, film, file: is, t, isShot, isScene, ...more })))) return;
      chooseSound(id);
      setAdded({ sound: id, silence: is.silence });
    } catch (error) {
      return refused("badValue", error instanceof Error ? error.message : String(error));
    } finally {
      done();
    }
  }

  /**
   * Gives the moment somebody sees a name. It goes along with the scene when that is seen alone
   * or something in it is chosen, and otherwise it stays there in the film.
   */
  async function marker({ id, film: of, ...given }: Args["marker.add"]) {
    if (!film) return;
    const { fps } = film;
    const all = await running.current?.ask("film.markers", { film: of });
    const names = all && "markers" in all ? all.markers.map(({ name }) => name) : [];
    const t = startOf(seen.film ? atOnce() : nearestFrame(time.moment, fps), fps);
    const inScene = {
      ...{ to: "scene" as const, of: inView },
      at: startOf(nearestFrame(flicks(time.seconds), fps), fps),
    };
    const isSaid = given.t != null || given.at != null || given.to != null;
    const showsScene = seen.film && outline && shotAt(outline, seen.film, atOnce())?.scene;
    const inFilm = { t, ...(showsScene && needs.isOfScene && { to: "scene" as const }) };
    const where = isSaid ? {} : !seen.film && inView ? inScene : inFilm;
    const args = { id, name: nextName("Marker", names), ...where, ...given, film: of };
    if (await run({ name: "marker.add", args })) chooseMarker(id);
    else return false;
  }

  /** Cuts right before a frame. From there on the shot has this camera, when one is meant. */
  function cut(at: number, camera?: string, id = newId("sh")) {
    if (!film) return;
    const args = { id, film: film.id, t: startOf(at, film.fps) };
    if (camera) return run({ name: "shot.cutTo", args: { ...args, camera } });
    return run({ name: "shot.split", args });
  }

  /** Adds a shot of what is seen. The next one goes after this one, and so on. */
  async function shot({ id }: { id: string }) {
    if (!outline || !film) return;
    const seeing = { outline, film, seen, look, time, chosen };
    const args = { id, film: film.id, ...whatIsSeen(seeing) };
    if (!(await run({ name: "shot.add", args }))) return false;
    choose(id);
    const row = outline.shots.filter((one) => one.film === film.id);
    const before = args.after ? row.findIndex(({ id }) => id === args.after) + 1 : row.length;
    // The first one that is on is also the first that can be seen of the film.
    if (seen.film?.id === film.id || lengthOf(row) === 0)
      goInFilm(nearestFrame(lengthOf(row.slice(0, before)), film.fps));
  }

  return { putting, added, put, drop, camera, carryCamera, sound, marker, cut, shot };
}
