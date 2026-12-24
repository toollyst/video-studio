import { useCallback, useEffect, useEffectEvent, useLayoutEffect, useRef, useState } from "react";
import { All } from "./all/All.tsx";
import { type App, refused, unknownId } from "./all/app.ts";
import { type Drag, drag } from "./bridge/drag.ts";
import { Engine } from "./bridge/engine.ts";
import { readFolder } from "./bridge/folder.ts";
import { newId } from "./bridge/id.ts";
import { JobList } from "./bridge/job-list.ts";
import type {
  Answers,
  Args,
  Command,
  Done,
  FilmLook,
  InTheWay,
  Look,
  Outline,
  Path,
  Played,
  PlayState,
  Recount,
  Refused,
  Used,
  What,
} from "./bridge/messages.ts";
import type { Past } from "./bridge/past.ts";
import { Store } from "./bridge/store.ts";
import { FLICKS_PER_SECOND, flicks, nearestFrame, startOf, timecode } from "./bridge/time.ts";
import { zip } from "./bridge/zip.ts";
import { Cameras } from "./cameras/Cameras.tsx";
import { Grade } from "./color/Grade.tsx";
import { Edge } from "./Edge.tsx";
import "./editor.css";
import { AllFields, Inside, type Within } from "./inside/Inside.tsx";
import { Jobs } from "./jobs/Jobs.tsx";
import { type Pressed, shortcut } from "./keys.ts";
import { Library } from "./library/Library.tsx";
import { together } from "./move/command.ts";
import { hold, type Moment, type Moving, type Touched, type Turn, touch } from "./move/hand.ts";
import type { Spot } from "./move/plane.ts";
import {
  byId,
  camerasIn,
  chosenIn,
  nextName,
  numbered,
  placementsOf,
  quietCamera,
  shotAt,
  untitled,
} from "./names.ts";
import { Panel } from "./Panel.tsx";
import { placeOf } from "./place.ts";
import { Plan } from "./plan/Plan.tsx";
import { type Panel as Is, ROOMS, type Room } from "./rooms.ts";
import { saveAs } from "./save-as.ts";
import { History } from "./scene/History.tsx";
import { Scene } from "./scene/Scene.tsx";
import { SetPicker } from "./scene/SetPicker.tsx";
import { type Show, seen as see } from "./seen.ts";
import { remember, remembered, within } from "./sizes.ts";
import type { Joint } from "./timeline/Blocks.tsx";
import { FilmSettings } from "./timeline/FilmSettings.tsx";
import { Strip } from "./timeline/Strip.tsx";
import { type Time, Timeline } from "./timeline/Timeline.tsx";
import { Export, type Exporter } from "./top/Export.tsx";
import { STAYS } from "./top/Saved.tsx";
import { type Second, SecondButtons, SecondWindow } from "./top/SecondWindow.tsx";
import { Top, type Trouble } from "./top/Top.tsx";
import { useSteady, useWatch, useWatchEach } from "./use.ts";
import { CutTo } from "./values/CutTo.tsx";
import { Undo } from "./values/Undo.tsx";
import { Values } from "./values/Values.tsx";
import { type Around, around, eyeOf, nearer, START, turned } from "./view/around.ts";
import { Canvas } from "./view/Canvas.tsx";
import { Small, type SmallWhat } from "./view/Small.tsx";
import { type Quality, View } from "./view/View.tsx";

const NOTHING: Look = { leftOut: [], camera: null, where: {} };

const BEGINNING: Time = { moment: 0, seconds: 0 };

type Call = Args["batch"]["commands"][number];

/** A look at a scene from anywhere, and what was seen before that. It is in no project. */
type Free = {
  scene: string;
  at: Around;
  before: { show: Show; time: Time };
  /** The shot that was on screen before that. */
  shot: string | undefined;
};

/** How long the first shot is, which comes with the first camera. */
const FIRST_SHOT = 10 * FLICKS_PER_SECOND;

/** Not every browser can write to a folder. */
type Picker = (how: { mode: "readwrite" }) => Promise<FileSystemDirectoryHandle>;
const picker = () => (window as { showDirectoryPicker?: Picker }).showDirectoryPicker;

const QUESTIONS: Record<InTheWay, string> = {
  unsaved: "What you did here is not saved, and opening this project loses it. Open it?",
  stays: `This project ${STAYS} Go on?`,
};

const QUALITIES: Record<Quality, number> = { full: 1, half: 0.5, quarter: 0.25 };

/** An engine that stops again so soon is not started again by itself, in milliseconds. */
const SOON = 10_000;

/**
 * The whole editor: what is chosen, the time, the room and what is looked at. Everything else
 * that is on the page is an answer of the engine, or belongs to one panel alone.
 */
export function Editor() {
  /** The ids of what is chosen. The panels are about the first one. */
  const [all, setAll] = useState<string[]>([]);
  const [chosen = ""] = all;
  /** What the next press on the picture puts there: all of the above, or nothing. */
  const [here, setHere] = useState<string[]>();
  /** Whose fields are all shown. */
  const [group, setGroup] = useState<Within>();
  const [paths, setPaths] = useState<Record<string, Path>>({});
  /** What is between two shots, when that is chosen and nothing else. */
  const [joint, setJoint] = useState<Joint>();
  /** Whether a press on the strip cuts there. */
  const [tool, setTool] = useState(false);
  const [time, setTime] = useState(BEGINNING);
  const [room, setRoom] = useState<Room>("place");
  const [show, setShow] = useState<Show>({ show: "", camera: "" });
  const [free, setFree] = useState<Free>();
  /** What the small picture shows, and whether that is in the big one instead. */
  const [small, setSmall] = useState<SmallWhat>("above");
  const [swapped, setSwapped] = useState(false);
  const [folded, setFolded] = useState(false);
  const [quality, setQuality] = useState<Quality>("full");
  const [second, setSecond] = useState<Second>();
  const [playing, setPlaying] = useState(false);
  /** How many frames were left out since it began to play. */
  const [missed, setMissed] = useState(0);
  /** How often somebody went elsewhere while it plays, and the engine does not know it yet. */
  const going = useRef(0);
  /** The frame that was on screen last while it plays. What is on the page can be older. */
  const heard = useRef(0);

  const [state, setState] = useState<"starting" | "ready" | "failed" | "reopening">("starting");
  const [turn, setTurn] = useState(0);
  const [trouble, setTrouble] = useState<Trouble>();
  const [sizes, setSizes] = useState(remembered);
  const [jobs, setJobs] = useState(false);
  const [used, setUsed] = useState<Used>();
  const exporter = useRef<Exporter>(null);
  /** How many steps of the history are shown. */
  const [steps, setSteps] = useState(200);
  const files = useRef<HTMLInputElement>(null);
  const [look, setLook] = useState<Look | FilmLook>(NOTHING);
  /** What the last command made of the numbers of frames, when it was about them. */
  const [recount, setRecount] = useState<Recount>();
  /** Something is on its way into a scene. Until it is there, a second press waits. */
  const [putting, setPutting] = useState(false);
  /** What the projects are called that were open since the page was. */
  const names = useRef<string[]>([]);
  const [engine, setEngine] = useState<Engine>();
  /** The engine that runs now. A stopped one is still shown, but has nothing to say any more. */
  const running = useRef<Engine>(undefined);
  const [store] = useState(() => new Store());
  /** What was asked of any engine and takes long. */
  const [list] = useState(() => new JobList(saveAs));
  const past = useRef<Past>(undefined);
  /** When the engine was last started again by itself. */
  const again = useRef(Number.NEGATIVE_INFINITY);
  const held = useRef<Drag>(undefined);
  /** Until everything is done that hands began. */
  const turns = useRef(Promise.resolve());

  const outline = useWatch(engine, "project.outline");
  const films = outline?.films.map(({ id }) => ({ film: id })) ?? [];
  const frames = useWatchEach(engine, "film.frames", films);
  const seen = see(outline, frames, show, time.moment);
  const ready = state === "ready";
  // Also a film without any shot has a format, and shots that are all off.
  const format = Math.max(0, outline?.films.findIndex(({ id }) => id === seen.film?.id) ?? 0);
  const [settings, settled] = [outline?.films[format], frames[format]];
  const counted = settled && "shots" in settled ? settled : undefined;

  /** The first film in which there is something to see. */
  const first = outline?.films.find((_, at) => {
    const count = frames[at];
    return count && "frames" in count && count.frames > 0;
  });

  function start() {
    let gone = false;
    const fail = (why: string, broke = false) => {
      if (gone) return;
      gone = true;
      running.current = undefined;
      held.current = undefined;
      setPlaying(false);
      const reopens = broke && performance.now() - again.current > SOON;
      setTrouble(reopens ? undefined : { why, restart: true });
      setState(reopens ? "reopening" : "failed");
      if (!reopens) return;
      again.current = performance.now();
      setTurn((turn) => turn + 1);
    };
    (async () => {
      const started = await Engine.start(store, turn > 0 ? 5000 : 0, list);
      if (gone) return started.close();
      running.current = started;
      // The graphics card comes back by itself too, for example after a computer was asleep.
      started.onlost = (why) => fail(why, true);
      const why = await started.openLast(past.current);
      past.current = started.past;
      // It counts from here, however long it took.
      if (state === "reopening") again.current = performance.now();
      setEngine(started);
      setTrouble(why ? { why, restart: false } : undefined);
      setState("ready");
    })().catch(({ message }: Error) => {
      // A browser that saw the card stop twice keeps it from a page until that is loaded again.
      fail(turn > 0 ? `${message}. Reloading the page may help` : message);
    });
    return () => {
      gone = true;
      running.current?.close();
      running.current = undefined;
    };
  }

  const begin = useEffectEvent(start);
  // biome-ignore lint/correctness/useExhaustiveDependencies: a turn is when to start again
  useEffect(() => begin(), [turn]);

  function restart() {
    setState("starting");
    setTrouble(undefined);
    setTurn((turn) => turn + 1);
  }

  // Whatever changes, the picture and the numbers follow together.
  const { film, n, scene, camera, waiting } = seen;
  const [filmId, sceneId, cameraId] = [film?.id, scene?.id, camera?.id];
  // A film that plays shows its frames by itself. Only what else is new has to be asked for.
  const still = playing ? undefined : n;
  const rate = seen.frames?.fps;
  const head = useEffectEvent(() => ({ n, t: rate ? startOf(n, rate) : 0 }));
  const isFree = free !== undefined && free.scene === sceneId;
  const shot = "shot" in look ? outline?.shots.find(({ id }) => id === look.shot) : undefined;
  const inView = sceneId ?? (shot ? (shot.scene ?? undefined) : outline?.scenes[0]?.id);
  // A scene without a camera is seen all the same.
  const eye = isFree ? free.at.eye : sceneId && !cameraId ? START : undefined;
  useEffect(() => {
    if (!ready || !engine || !outline || waiting) return;
    const placements = placementsOf(outline, all).map(({ id }) => id);
    const at = flicks(time.seconds);
    const draw = async () => {
      if (filmId) {
        const { n, t } = head();
        // When this fails, the picture does too.
        if (still !== undefined) engine.play("play.seek", { film: filmId, t }).catch(() => {});
        return engine.lookFilm({ film: filmId, n, placements });
      }
      if (sceneId) {
        return engine.look({ scene: sceneId, camera: cameraId, eye, flicks: at, placements });
      }
      await engine.showSample(at);
      return NOTHING;
    };
    const fail = (error: Error) => {
      if (running.current === engine) setTrouble({ why: error.message, restart: true });
    };
    draw().then((seen) => seen && setLook(seen), fail);
  }, [ready, engine, outline, waiting, all, filmId, still, sceneId, cameraId, eye, time.seconds]);

  useEffect(() => {
    const ids = placementsOf(outline, all).flatMap(({ id, moves }) => (moves ? [id] : []));
    if (!engine || ids.length === 0) return;
    const put = (said: Answers["motion.path"]) => {
      const paths = "paths" in said ? said.paths : [];
      const there = paths.map((path, at) => ("refused" in path ? [] : [[ids[at], path]]));
      setPaths(Object.fromEntries(there.flat()));
    };
    // When this fails the engine is gone, and says so itself.
    engine.ask("motion.path", { placements: ids }).then(put, () => {});
  }, [engine, outline, all]);

  const hear = useEffectEvent((now: PlayState & Partial<Played>) => {
    // As long as nothing plays, the time is what somebody made it.
    if ((playing || now.playing) && now.film === filmId && rate && going.current === 0) {
      heard.current = now.at;
      setTime((old) => ({ ...old, moment: startOf(now.at, rate) }));
    }
    setPlaying(now.playing);
    setMissed(now.missed);
    if (now.look) setLook(now.look);
    if (now.why) setTrouble({ why: now.why, restart: true });
  });
  useEffect(() => {
    if (engine) engine.onplay = (now) => hear(now);
  }, [engine]);

  const refuse = useCallback((error: unknown, refused = false) => {
    // When the engine stopped, the page says so already.
    if (!running.current) return;
    const why = error instanceof Error ? error.message : String(error);
    setTrouble({ why, restart: false, refused });
  }, []);

  function toggle() {
    if (!ready || !filmId) return;
    const said = running.current?.play("play.toggle", { film: filmId });
    said?.then((said) => "refused" in said && refuse(said.refused.say), refuse);
  }

  /** What is not looked at does not play. */
  function stop() {
    running.current?.play("play.stop").catch(() => {});
  }

  function go(to: Partial<Time>) {
    setTime((old) => ({ ...old, ...to }));
    const engine = running.current;
    if (!playing || !engine || !filmId || !rate || to.moment === undefined) return;
    heard.current = nearestFrame(to.moment, rate);
    going.current++;
    const there = () => {
      going.current--;
    };
    engine.play("play.seek", { film: filmId, t: to.moment }).then(there, there);
  }

  /** Opens a second window for one of these. One that is open already shows it instead. */
  function showSecond(shows: Second["shows"] | "none") {
    if (shows === "none") {
      if (!second) return refused("badValue", "there is no second window");
      second.window.close();
      return setSecond(undefined);
    }
    const opened = second?.window ?? window.open("", "", "popup,width=960,height=540");
    if (opened) return setSecond({ window: opened, shows });
    const why = "The browser did not allow a second window";
    refuse(why);
    return refused("badValue", why);
  }

  /** The small picture is in one room only. */
  const beside = (does: () => void) => () =>
    room === "shoot"
      ? does()
      : refused("badValue", "there is no small picture in this room", "room.enter shoot has one");

  /** Looks at a film, or at a scene through one of its cameras. */
  function lookAt(to: Show) {
    setFree(undefined);
    setShow(to);
  }

  /** Looks at a scene at the moment that is on screen now, also when that is one of a film. */
  function enterScene(scene: string, camera: string) {
    stop();
    setShow({ show: scene, camera });
    if ("t" in look) setTime({ ...time, seconds: look.t / FLICKS_PER_SECOND });
  }

  function lookAround(change: (from: Around) => Around) {
    if (!inView || !(isFree || look.camera)) return refused("badValue", "no scene is seen");
    if (!isFree) enterScene(inView, "");
    setFree((old) => {
      const from = old?.scene === inView ? old : undefined;
      const at = from?.at ?? around(look.camera ?? START);
      const seenShot = "shot" in look ? look.shot : undefined;
      const before = from?.before ?? { show, time };
      return { scene: inView, at: change(at), before, shot: from ? from.shot : seenShot };
    });
  }

  function lookBack({ before }: Free) {
    lookAt(before.show);
    setTime(before.time);
  }

  /** Opens another project. Nothing that was done is lost before somebody said so. */
  async function open(how: (engine: Engine, lose: boolean) => Promise<Outline | InTheWay>) {
    setTrouble(undefined);
    stop();
    try {
      if (!running.current) return;
      let opened = await how(running.current, false);
      if (typeof opened === "string") {
        if (!window.confirm(QUESTIONS[opened])) return;
        opened = await how(running.current, true);
      }
      if (typeof opened === "string") return;
      names.current.push(opened.name);
      setRecount(undefined);
      lookAt({ show: "", camera: "" });
      setTime(BEGINNING);
      return opened;
    } catch (error) {
      refuse(error);
    }
  }

  async function startNew(kind: "3d" | "flat", color?: number[]) {
    const name = untitled(names.current);
    const make = async (engine: Engine) => engine.create(kind, name, color);
    return open(async (engine, lose) => engine.open(await make(engine), lose));
  }

  async function download() {
    try {
      const files = await running.current?.files();
      if (!files) return;
      const file = new Blob(zip(files), { type: "application/zip" });
      saveAs(file, `${outline?.name || "project"}.zip`);
    } catch (error) {
      refuse(error);
    }
  }

  /**
   * From here on everything that is done is saved in the folder, and what was done so far as
   * well when it is empty.
   */
  async function openToSave() {
    // Nothing is said when nobody chose one.
    const folder = await picker()?.({ mode: "readwrite" }).catch(() => undefined);
    if (folder) return open((engine, lose) => engine.openToSave(folder, lose));
  }

  /** Everything that changes the project goes through here. */
  const tell = useCallback(
    async (command: Command): Promise<Done | Refused | undefined> => {
      try {
        // What was done by hand comes before what is pressed right after it.
        if (!command.name.startsWith("drag.")) await turns.current;
        const said = await running.current?.run(command);
        if (!said) return said;
        if ("refused" in said) {
          const { say, fix } = said.refused;
          refuse(fix ? `${say} (${fix})` : say, true);
          return said;
        }
        // This one only follows a refusal, or a key that has nothing to do with one.
        if (command.name !== "drag.cancel") setTrouble(undefined);
        setRecount(said.frames);
        return said;
      } catch (error) {
        refuse(error);
      }
    },
    [refuse],
  );
  /** Says whether it was done. */
  const run = useCallback(
    async (command: Command) => {
      const said = await tell(command);
      return said !== undefined && "changed" in said;
    },
    [tell],
  );

  /** A project without any scene gets its first one together with what is put into it. */
  function intoScene(name: string, scene: string, commands: Call[]): Command {
    const args = { id: scene, name: "Scene 1", newLocation: newId("lo") };
    const first: Call = { name: "scene.create", args };
    const all = outline?.scenes.length ? commands : [first, ...commands];
    return all[0] && all.length === 1 ? all[0] : { name: "batch", args: { name, commands: all } };
  }

  async function drop(entity: Outline["entities"][number]) {
    const [id, scene] = [newId("pl"), inView ?? outline?.scenes[0]?.id ?? newId("sc")];
    const args = { id, scene, entity: entity.id, ...placeOf(entity, look.camera) };
    const command: Call = { name: "placement.drop", args };
    setPutting(true);
    if (await run(intoScene("Put in the scene", scene, [command]))) choose(id);
    setPutting(false);
  }

  /** Puts a camera to where one looks from. The first one of a project also gets a shot. */
  async function placeCamera() {
    if (!outline) return;
    const [id, scene] = [newId("pl"), inView ?? newId("sc")];
    const names = outline.entities.map(({ name }) => name);
    const view = eyeOf(eye ?? look.camera ?? START);
    const args = { id, newEntity: newId("en"), scene, name: nextName("Camera", names), view };
    const commands: Call[] = [{ name: "camera.createFromView", args }];
    if (outline.shots.length === 0) {
      const film = outline.films[0]?.id ?? newId("fi");
      const create: Call = { name: "film.create", args: { id: film, name: "Film" } };
      if (outline.films.length === 0) commands.push(create);
      const shot = { id: newId("sh"), film, scene, camera: id, length: FIRST_SHOT };
      commands.push({ name: "shot.add", args: shot });
    }
    setPutting(true);
    const placed = await run(intoScene("Place a camera", scene, commands));
    setPutting(false);
    if (!placed) return;
    setFree(undefined);
    enterScene(scene, id);
  }

  function newTurn(): Turn {
    const before = turns.current;
    const { promise, resolve } = Promise.withResolvers<void>();
    turns.current = before.then(() => promise);
    return { before, done: resolve };
  }

  /** It is part of the turn of a hand, or has its own. */
  function startDrag(name: string, seenShot?: string, turn?: Turn): Drag {
    // A hand can take hold of the next thing before a key lets go of the last one.
    held.current?.commit();
    const { before, done } = turn ?? newTurn();
    const inTurn = async (command: Command) => {
      await before;
      return run(command);
    };
    const { update, commit, cancel } = drag(inTurn, name, seenShot);
    const end = (how: () => Promise<void>) => () => {
      if (held.current === started) held.current = undefined;
      return how().finally(done);
    };
    const started = { update, commit: end(commit), cancel: end(cancel) };
    held.current = started;
    return started;
  }

  /** What frame `n` shows, or a scene when no film is looked at. */
  function moment(n: number): Moment | undefined {
    if (outline && film && rate) {
      const [says, when] = [timecode(n, rate), { T: startOf(n, rate) }];
      return { ask: { film: film.id, n }, when, shot: shotAt(outline, film, n)?.id, says };
    }
    if (!sceneId) return undefined;
    const t = flicks(time.seconds);
    const ask = { scene: sceneId, t, ...(eye ? { view: eye } : { camera: cameraId }) };
    const shot = isFree ? free.shot : undefined;
    return { ask, when: { t }, shot, says: `${time.seconds.toFixed(2)} s` };
  }

  function touchAt(spot: Spot, aspect: number) {
    const [turn, now, engine] = [newTurn(), moment(atOnce()), running.current];
    const touched = turn.before.then(() => {
      // Neither may be what it was when the hand came: something can still have been on its way.
      const chosen = () => {
        const ids = newest.current.map(({ id }) => id);
        return placementsOf(engine?.watch("project.outline").value, ids);
      };
      return engine && now && touch(engine, now, chosen, spot, aspect, here !== undefined);
    });
    return { turn, touched };
  }

  /** Begins to move what is chosen, when that is the first thing that was touched. */
  function grab(touched: Touched, whole: boolean, turn: Turn): Moving | undefined {
    const [first] = touched.hits;
    const at = touched.placements.findIndex(({ id }) => id === first?.placement);
    const one = touched.placements[at];
    if (!first || !one) return undefined;
    const { goes, stays, by } = hold(touched, whole ? "whole" : "drag", first.at);
    const tell = () => stays[0] !== undefined && refuse(`Not everything moves: ${stays[0]}`);
    tell();
    if (goes.length === 0) {
      const nothing = async () => turn.done();
      return { says: "", to: () => {}, commit: nothing, cancel: nothing };
    }
    if (playing && "T" in touched.moment.when) {
      go({ moment: touched.moment.when.T });
      stop();
    }
    const still =
      "still" in look && look.still
        ? " · time stands still here, so it is one and the same moment"
        : "";
    const says = one.moves ? `Here at ${touched.moment.says}${still}` : "Stands here all the time";
    const started = startDrag("batch", touched.moment.shot, turn);
    let last = false;
    return {
      says: whole ? "Moves the whole path" : says,
      to: (spot) => {
        const way = by(spot);
        if (!way) return;
        last = way.some((x) => x !== 0);
        started.update(together(whole ? "Move the whole path" : "Move", goes, way));
      },
      commit: () => (last ? started.commit() : started.cancel()).then(() => void tell()),
      cancel: started.cancel,
    };
  }

  /** Something was pressed: it is chosen, or this is where what is chosen has to be now. */
  function pressAt(touched: Touched | undefined, more: boolean) {
    if (!touched) return;
    if (!here) {
      const id = touched.hits[0]?.placement;
      if (id || !more) choose(id ?? "", more);
      return;
    }
    setHere(undefined);
    const [first] = touched.where;
    if (!first || "refused" in first) return refuse(first?.refused.say ?? "it is not there");
    const { goes, by } = hold(touched, "here", touched.foot ?? first.p);
    const way = by(touched.spot);
    const name = `Be here at ${touched.moment.says}`;
    if (!way) return refuse("It is behind the camera, so nothing says how far away it has to be");
    run({ name: "batch", args: together(name, goes, way), seenShot: touched.moment.shot });
  }

  /** Takes back the last thing that was done to what is chosen or where it stands. */
  function undoThis() {
    const { entity, placements } = chosenIn(outline, chosen);
    const shot = byId(outline?.shots ?? [], chosen);
    const records = [entity ?? shot, ...placements].flatMap((one) => one?.id ?? []);
    if (records.length === 0) return;
    run({ name: "history.undoThis", args: { records } });
  }

  /** With `more` it comes to what is chosen already, or is taken away from that. */
  const choose = useCallback((id: string, more = false) => {
    setAll((all) => {
      if (!more) return id ? [id] : [];
      return all.includes(id) ? all.filter((one) => one !== id) : [...all, id];
    });
    setJoint(undefined);
  }, []);

  /** The frame somebody sees who does something right now. */
  const atOnce = () => (playing ? heard.current : n);

  /** Cuts right before a frame. From there on the shot has this camera, when one is meant. */
  function cut(at: number, camera?: string) {
    if (!settings) return;
    const args = { id: newId("sh"), film: settings.id, t: startOf(at, settings.fps) };
    if (camera) run({ name: "shot.cutTo", args: { ...args, camera } });
    else run({ name: "shot.split", args });
  }

  const cutTo = useSteady((camera: string) => cut(atOnce(), camera));

  async function takeOut() {
    const on = outline?.shots.filter((shot) => shot.film === settings?.id && !shot.off) ?? [];
    // By now one of them can be gone, or something else stands between them.
    const at = on.findIndex(({ id }) => id === joint?.front);
    const together = joint && at >= 0 && on[at + 1]?.id === joint.back;
    const two: Command | undefined = together ? { name: "shot.join", args: joint } : undefined;
    const one = byId(outline?.shots ?? [], chosen);
    const command: Command | undefined =
      two || (one && { name: "shot.delete", args: { shot: chosen } });
    if (command && (await run(command))) choose("");
  }

  /** What a key does here. A film is there whatever was clicked last, but letters stay letters. */
  function keyOf(event: KeyboardEvent) {
    const pressed = shortcut(event);
    const always = /^(undo|redo|undoThis|here)$/.test(pressed?.does ?? "");
    return always || (ready && filmId) ? pressed : undefined;
  }

  /** The next press on the picture puts there what is chosen, or that is called off. */
  function placeHere() {
    setHere(here || picked.length === 0 ? undefined : all);
  }

  /** The keys that do nothing more as long as they are held down. */
  function pressOnce({ does, camera = 0 }: Pressed) {
    if (does === "play") toggle();
    else if (does === "tool") setTool(!tool);
    else if (does === "here") placeHere();
    else if (does === "delete") takeOut();
    else if (does === "split") cut(atOnce());
    else if (outline && film) {
      const shot = shotAt(outline, film, atOnce());
      const wanted = camerasIn(outline, shot?.scene)[camera - 1]?.id;
      if (!shot || !wanted) return;
      if (does === "cutTo") cut(atOnce(), wanted);
      else run({ name: "shot.setCamera", args: { shot: shot.id, camera: wanted } });
    }
  }

  const press = useEffectEvent((event: KeyboardEvent) => {
    if (held.current) {
      if (event.key !== "Escape") return;
      held.current.cancel();
      return;
    }
    if (event.key === "Escape") {
      setTool(false);
      setHere(undefined);
    }
    const pressed = keyOf(event);
    if (!pressed) return;
    // Right now, or the browser does something else with it.
    event.preventDefault();
    const { does } = pressed;
    if (does === "undoThis") undoThis();
    else if (does === "undo" || does === "redo") run({ name: `history.${does}` });
    else if (!event.repeat) pressOnce(pressed);
  });
  const release = useEffectEvent((event: KeyboardEvent) => {
    // This is when a button would be pressed.
    if (keyOf(event)?.does === "play") event.preventDefault();
  });
  const hide = useEffectEvent(() => {
    // A hidden page gets no pictures, and all of them would count as missed.
    if (document.hidden) stop();
  });
  const leave = useEffectEvent((event: BeforeUnloadEvent) => {
    const { state: is, left } = store.saving.value ?? {};
    const saves = is === "saving" || is === "failed";
    const gone = is === "none" || left === "this";
    if (saves || (gone && engine?.history.value.undo)) event.preventDefault();
  });
  useEffect(() => {
    const leaving = (event: BeforeUnloadEvent) => leave(event);
    const down = (event: KeyboardEvent) => press(event);
    const up = (event: KeyboardEvent) => release(event);
    const hidden = () => hide();
    const windows = [window, second?.window];
    window.addEventListener("beforeunload", leaving);
    for (const one of windows) {
      one?.addEventListener("keydown", down);
      one?.addEventListener("keyup", up);
    }
    document.addEventListener("visibilitychange", hidden);
    return () => {
      window.removeEventListener("beforeunload", leaving);
      for (const one of windows) {
        one?.removeEventListener("keydown", down);
        one?.removeEventListener("keyup", up);
      }
      document.removeEventListener("visibilitychange", hidden);
    };
  }, [second?.window]);

  // Things in another scene than that of the shot are nowhere at this moment.
  const near = ([id]: [string, unknown]) =>
    !shot || (outline && byId(outline.placements, id)?.scene === shot.scene);
  const where = Object.fromEntries(Object.entries(look.where).filter(near));

  /** What a hand on the picture moves: a path in another scene has nothing to do with this one. */
  const picked = placementsOf(outline, all).filter(({ scene }) => scene === inView);
  const newest = useRef(picked);
  useLayoutEffect(() => {
    newest.current = picked;
  });
  // Once something else is chosen, or it is gone, nobody expects that a press still moves it.
  if (here && (here !== all || picked.length === 0)) setHere(undefined);
  const says = moment(n)?.says;
  const quiet = quietCamera(outline, inView)?.entity;
  const seeCamera = (camera: string) => {
    setFree(undefined);
    if (inView) enterScene(inView, camera);
  };
  const notYet = () => refused("badValue", "Not here yet");
  /** What is not seen does not play. One that is not there or has no frame the engine refuses. */
  const unseen = (id: string) =>
    id !== filmId && byId(seen.films, id)
      ? refused("badValue", "this film is not seen now", "view.scene shows it")
      : undefined;
  // When something went wrong, the top of the page says what.
  const opened = async (how: Promise<Outline | undefined>) =>
    (await how) ? undefined : refused("badValue", "no project was opened");
  /** What the page does itself. The buttons call the same functions. */
  const app = {
    "project.new": ({ kind, color }) => opened(startNew(kind, color ?? undefined)),
    "project.open": () => files.current?.click(),
    "project.openFolder": () =>
      picker()
        ? opened(openToSave())
        : refused("badValue", "this browser cannot write to a folder"),
    "project.download": download,
    "engine.restart": restart,
    "room.enter": ({ room }) => {
      setRoom(room);
      setSwapped(false);
    },
    "view.choose": ({ id }) => {
      const { entity } = chosenIn(outline, id);
      if (id && !entity && !byId(outline?.shots ?? [], id)) return unknownId(id);
      choose(id);
    },
    "view.frame": ({ n }) => {
      const all = seen.frames;
      if (!all) return refused("badValue", "no film is seen now");
      if (n < 0 || n >= all.frames) return refused("outOfRange", `there is no frame ${n}`);
      go({ moment: startOf(n, all.fps) });
    },
    "view.time": ({ seconds }) => go({ seconds }),
    "view.scene": ({ id }) => {
      const there = byId<{ id: string }>(
        [...(outline?.films ?? []), ...(outline?.scenes ?? [])],
        id,
      );
      if (id && !there) return unknownId(id);
      stop();
      lookAt({ show: id, camera: "" });
    },
    "view.camera": ({ id }) => {
      if (id && !(outline && camerasIn(outline, inView).some((one) => one.id === id))) {
        return unknownId(id);
      }
      seeCamera(id || (shot?.camera ?? ""));
    },
    "view.look": ({ x, y, nearer: by }) =>
      lookAround((from) => nearer(turned(from, x ?? 0, y ?? 0), by ?? 0)),
    "view.back": () =>
      isFree ? lookBack(free) : refused("badValue", "nobody looked around in this scene"),
    "view.small": ({ what }) => beside(() => setSmall(what))(),
    "view.swap": beside(() => setSwapped(!swapped)),
    "view.hide": beside(() => setFolded(!folded)),
    "view.quality": ({ quality }) => setQuality(quality),
    "window.second": ({ shows }) => showSecond(shows),
    "layout.resize": ({ edge, size }) => {
      const now = within({ ...sizes, [edge]: size });
      setSizes(now);
      remember(now);
    },
    "jobs.show": () => setJobs(!jobs),
    "history.more": () => setSteps(steps + 200),
    "play.toggle": (args) => unseen(args.film) ?? running.current?.play("play.toggle", args),
    "play.seek": async (args) => {
      const said = unseen(args.film) ?? (await running.current?.play("play.seek", args));
      // One that stands does not say where it is, and the page would stay where it was.
      if (said && "at" in said && rate) {
        const moment = startOf(said.at, rate);
        setTime((old) => ({ ...old, moment }));
      }
      return said;
    },
    "play.stop": () => running.current?.play("play.stop"),
    "project.saved": async () => {
      if ((store.saving.value?.state ?? "none") === "none") {
        return refused("badValue", "nothing is saved");
      }
      setUsed(used ? undefined : await store.used());
    },
    "view.tool": () => setTool(!tool),
    "export.open": (args) => exporter.current?.["export.open"](args),
    "export.size": (args) => exporter.current?.["export.size"](args),
    "export.video": (args) => exporter.current?.["export.video"](args),
    "export.pictures": (args) => exporter.current?.["export.pictures"](args),
    "export.stop": (args) => exporter.current?.["export.stop"](args),
    "job.pause": (args) => running.current?.job("job.pause", args),
    "job.resume": (args) => running.current?.job("job.resume", args),
    "job.cancel": (args) => running.current?.job("job.cancel", args),
    "job.reorder": (args) => running.current?.job("job.reorder", args),
    "job.retry": (args) => running.current?.job("job.retry", args),
    "picture.save": notYet,
    "calc.run": notYet,
  } satisfies Omit<App, `all.${string}`>;

  /** A panel that is in the second window is not here. */
  const has = (panel: Is) =>
    (ROOMS[room].panels as readonly Is[]).includes(panel) && second?.shows !== panel;
  const undo = <Undo engine={engine} run={run} disabled={!ready} />;
  const words = {
    starting: "Starting the engine…",
    ready: outline?.name,
    failed: trouble?.why,
    reopening: "Opening again…",
  };
  const [left, right] = [
    has("library") || has("scene"),
    has("values") || has("empty") || has("grade"),
  ];
  const chooses = { chosen, choose };
  const entity = chosenIn(outline, chosen).entity?.id;
  const beyond: What | undefined = small === "above" ? "above" : entity ? { entity } : undefined;
  const big = swapped ? beyond : "filmed";
  const picture = { engine, shape: (film ?? outline?.films[0])?.size, refuse };
  const library = outline && (
    <Library
      outline={outline}
      quiet={quiet}
      {...chooses}
      run={run}
      drop={drop}
      disabled={!ready || putting}
    />
  );
  const timeline = outline && (
    <Timeline
      outline={outline}
      seen={seen}
      look={look}
      seconds={time.seconds}
      go={go}
      playing={playing}
      missed={missed}
      toggle={toggle}
      disabled={!ready}
      strip={
        settings && (
          <Strip
            key={settings.id}
            engine={engine}
            outline={outline}
            film={settings}
            frames={counted}
            seen={seen}
            look={look}
            time={time}
            playing={playing}
            {...chooses}
            joint={joint}
            chooseJoint={(joint) => {
              setAll([]);
              setJoint(joint);
            }}
            tool={tool}
            setTool={setTool}
            cut={cut}
            here={atOnce}
            go={(n) => {
              lookAt({ show: settings.id, camera: "" });
              go({ moment: startOf(n, settings.fps) });
            }}
            run={run}
            disabled={!ready}
          />
        )
      }
    >
      {settings && (
        <FilmSettings
          film={settings}
          shots={outline.shots}
          frames={counted}
          recount={recount}
          run={run}
        />
      )}
    </Timeline>
  );
  return (
    <main data-state={state}>
      <Top
        title={words[state] ?? ""}
        room={room}
        enter={(room) => app["room.enter"]({ room })}
        store={store}
        used={used}
        showUsed={app["project.saved"]}
        make={(kind, color) => app["project.new"]({ kind, color })}
        files={files}
        jobs={<Jobs open={jobs} show={app["jobs.show"]} list={list} app={app} />}
        open={(files) => open(async (engine, lose) => engine.open(await readFolder(files), lose))}
        openToSave={picker() && openToSave}
        download={app["project.download"]}
        disabled={!ready}
        trouble={trouble?.refused && has("values") ? undefined : trouble}
        restart={app["engine.restart"]}
        end={
          <Export
            ref={exporter}
            engine={engine}
            film={film ?? first ?? outline?.films[0]}
            disabled={!ready}
          />
        }
      >
        <SecondButtons open={second !== undefined} show={showSecond} />
        {!has("values") && undo}
      </Top>
      <div className="middle">
        {left && (
          <aside style={{ width: `max(180px, min(${sizes.left}px, 100% - 572px))` }}>
            {has("library") && library}
            {outline && has("scene") && (
              <Scene
                engine={engine}
                outline={outline}
                scene={shot && film ? (shot.scene ?? "") : sceneId}
                quiet={quiet}
                run={run}
                all={all}
                choose={choose}
              >
                {inView && ready && (
                  <SetPicker outline={outline} scene={inView} run={run} refuse={refuse} />
                )}
                <History
                  engine={engine}
                  outline={outline}
                  run={run}
                  last={steps}
                  more={app["history.more"]}
                />
                <Inside
                  engine={engine}
                  outline={outline}
                  scene={inView}
                  within={group}
                  look={setGroup}
                />
              </Scene>
            )}
            {outline && has("cameras") && (
              <Cameras
                cameras={numbered(outline, camerasIn(outline, inView))}
                now={isFree ? undefined : (cameraId ?? shot?.camera ?? undefined)}
                look={seeCamera}
                place={placeCamera}
                disabled={!ready || putting || (!inView && outline.scenes.length > 0)}
              />
            )}
          </aside>
        )}
        {left && <Edge of="left" sizes={sizes} change={setSizes} />}
        <div className="picture">
          <View
            canvas={(over) => (
              <Canvas id="main" what={big} quality={QUALITIES[quality]} {...picture}>
                {over}
              </Canvas>
            )}
            turn={turn}
            filmed={big === "filmed"}
            quality={quality}
            setQuality={setQuality}
            outline={outline}
            seen={seen}
            look={look}
            show={(to) => {
              stop();
              lookAt(to);
            }}
            lookAround={lookAround}
            back={isFree ? () => lookBack(free) : undefined}
            touch={touchAt}
            press={pressAt}
            grab={grab}
            placing={here !== undefined}
            paths={picked.flatMap(({ id, moves }) => (moves && paths[id] ? [paths[id]] : []))}
          />
          {has("small") && (
            <Small
              canvas={<Canvas id="small" what={swapped ? "filmed" : beyond} {...picture} />}
              what={small}
              choose={setSmall}
              swap={app["view.swap"]}
              swapped={swapped}
              folded={folded}
              fold={app["view.hide"]}
            />
          )}
        </div>
        {right && <Edge of="right" sizes={sizes} change={setSizes} />}
        {right && (
          <aside
            style={{
              width: `max(320px, min(${sizes.right}px, 100% - ${left ? sizes.left : 0}px - 252px))`,
            }}
          >
            {outline && has("values") && film && shot && (
              <CutTo outline={outline} shot={shot} cutTo={cutTo} />
            )}
            {has("plan") && <Plan />}
            {outline && has("grade") && <Grade film={settings} run={run} drag={startDrag} />}
            {has("empty") && (
              <Panel is="empty" label="Empty">
                Not here yet
              </Panel>
            )}
            {outline && has("values") && (
              <Values
                engine={engine}
                outline={outline}
                {...chooses}
                where={where}
                paths={paths}
                undoThis={undoThis}
                refused={trouble?.refused ? trouble.why : undefined}
                drag={startDrag}
                run={run}
              >
                {undo}{" "}
                <button
                  type="button"
                  data-do="motion.setPointAt"
                  aria-pressed={here !== undefined}
                  disabled={!ready || picked.length === 0 || says === undefined}
                  onClick={placeHere}
                >
                  Be here at {says}
                </button>
                {group && (
                  <AllFields key={JSON.stringify(group)} engine={engine} within={group} run={run} />
                )}
              </Values>
            )}
          </aside>
        )}
      </div>
      {has("timeline") && <Edge of="bottom" sizes={sizes} change={setSizes} />}
      {has("timeline") && (
        <div className="bottom" style={{ height: `min(${sizes.bottom}px, 50vh)` }}>
          {timeline}
        </div>
      )}
      {second && (
        <SecondWindow {...second} closed={() => setSecond(undefined)}>
          {second.shows === "picture" && (
            <Canvas
              id="second"
              what="filmed"
              {...picture}
              refuse={(why) => {
                showSecond("none");
                refuse(`The second window cannot show the picture: ${why}`);
              }}
            />
          )}
          {second.shows === "timeline" && timeline}
          {second.shows === "library" && library}
        </SecondWindow>
      )}
      <All
        engine={engine}
        tell={tell}
        app={app}
        here={{
          en: chosenIn(outline, chosen).entity?.id,
          pl: chosenIn(outline, chosen).placements[0]?.id,
          sc: inView,
          fi: filmId ?? outline?.films[0]?.id,
          sh: (byId(outline?.shots ?? [], chosen) ?? shot)?.id,
        }}
        ready={ready}
      />
    </main>
  );
}
