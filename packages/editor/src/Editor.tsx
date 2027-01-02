import { allSent, Unchanged, useSame, useSteady } from "@kopfkino/ui";
import { same } from "@kopfkino/ui/same";
import {
  useCallback,
  useEffect,
  useEffectEvent,
  useLayoutEffect,
  useMemo,
  useRef,
  useState,
} from "react";
import type { Tool } from "./aim/aim.ts";
import type { Mine } from "./all/All.tsx";
import { type App, about, refused, unknownId, wrong } from "./all/app.ts";
import { type Drag, drag } from "./bridge/drag.ts";
import { chooseFile } from "./bridge/engine.ts";
import { newId } from "./bridge/id.ts";
import { assetsOf, readFolder } from "./bridge/keep/folder.ts";
import type {
  Answers,
  Args,
  Baked,
  Command,
  Done,
  Eye,
  FilmFrames,
  FilmLook,
  Left,
  Less,
  Look,
  Name,
  Outline,
  Path,
  Point,
  Recount,
  Refused,
  Sight,
  Used,
  What,
} from "./bridge/messages.ts";
import { NO_PANELS, Part } from "./bridge/parts.ts";
import {
  countOf,
  FLICKS_PER_SECOND,
  flicks,
  nearestFrame,
  startOf,
  timecode,
  timeText,
} from "./bridge/time.ts";
import { Value } from "./bridge/watch.ts";
import { Do, type Doing, DoingContext } from "./Do.tsx";
import type { Mine as Settled } from "./defaults/Panel.tsx";
import {
  type Facts,
  fill,
  type Given,
  goesAlone,
  type Here,
  meant,
  WHY,
  whichOf,
  why,
} from "./does.ts";
import { Edge } from "./Edge.tsx";
import "./editor.css";
import type { Finding } from "./find/Find.tsx";
import { did } from "./find/recent.ts";
import { useSeeking } from "./find/useSeeking.ts";
import type { Within } from "./inside/Inside.tsx";
import { Getting } from "./jobs/Getting.tsx";
import { UNSENT } from "./keys.ts";
import { Library } from "./library/Library.tsx";
import type { Carried, Vary } from "./move/carry.ts";
import type { Drawer, Drawn } from "./move/draw.ts";
import { pathInWorld } from "./move/frame.ts";
import { type Moment, pathsOf, type Turn } from "./move/hand.ts";
import { type Chosen, into, goesInto as intoOf, layerNames, layersIn } from "./move/layer.ts";
import { choosing, chosenOn, type OnPath } from "./move/path.ts";
import type { Spot } from "./move/plane.ts";
import { useHands } from "./move/useHands.ts";
import {
  byId,
  camerasIn,
  chosenIn,
  insideOf,
  nextFilm,
  nextName,
  numbered,
  placementName,
  placementsOf,
  quietCamera,
  shotAt,
} from "./names.ts";
import { Panel } from "./Panel.tsx";
import { LEAST, LOWEST, MOST, moved, zoomed } from "./plan/plan.ts";
import { usePlan } from "./plan/usePlan.ts";
import { type Panel as Is, ROOMS, type Room } from "./rooms.ts";
import { Safe } from "./Safe.tsx";
import { Scene } from "./scene/Scene.tsx";
import type { SetFile } from "./scene/SetPicker.tsx";
import { useAdding } from "./scene/useAdding.ts";
import type { Waits } from "./scene/WhichShots.tsx";
import { type Show, seen as see } from "./seen.ts";
import { remember, remembered, within } from "./sizes.ts";
import { fetchPanels, RELOAD } from "./start/fetch.ts";
import { useEngine } from "./start/useEngine.ts";
import { picker, useProject } from "./start/useProject.ts";
import type { Joint } from "./timeline/Blocks.tsx";
import type { Puts, Unlike } from "./timeline/Into.tsx";
import type { Source } from "./timeline/into.ts";
import { lengthOf, Strip } from "./timeline/Strip.tsx";
import { type Time, Timeline } from "./timeline/Timeline.tsx";
import type { Trimmer } from "./timeline/Trimming.tsx";
import type { Cut, Trims } from "./timeline/trims.ts";
import { usePlaying } from "./timeline/usePlaying.ts";
import { useTwo } from "./timeline/useTwo.ts";
import type { Exporter } from "./top/Export.tsx";
import type { Photographer } from "./top/Photo.tsx";
import { type Second, SecondButtons, SecondWindow } from "./top/SecondWindow.tsx";
import { Top } from "./top/Top.tsx";
import { useDefaults, useProjectSeen, useValue, useWatch } from "./use.ts";
import { useKeys } from "./useKeys.ts";
import { type Cells, CellsContext } from "./values/cells.ts";
import type { ReadTime } from "./values/TimeField.tsx";
import { Told } from "./values/Told.tsx";
import { Undo } from "./values/Undo.tsx";
import {
  type Around,
  around,
  beginning,
  farFrom,
  fitted,
  type Looks,
  nearer,
  notBelow,
  slid,
  turned,
} from "./view/around.ts";
import { useBelow } from "./view/below.ts";
import { Canvas, shapeOf } from "./view/Canvas.tsx";
import { CardNotice } from "./view/CardNotice.tsx";
import { showFull } from "./view/full.ts";
import { drawsOf } from "./view/levels.ts";
import { Picture, type Shared } from "./view/Picture.tsx";
import { usualQuality } from "./view/quality.ts";
import { Seeing } from "./view/Seeing.tsx";
import { Small, type SmallWhat } from "./view/Small.tsx";
import { useLimits } from "./view/useLimits.ts";
import { useSettings } from "./view/useSettings.ts";
import { View } from "./view/View.tsx";

const NOTHING: Look = { leftOut: [], overlays: [], camera: null, where: {} };

const BEGINNING: Time = { moment: 0, seconds: 0 };

/** Whichever film is chosen. Only one place knows which one that is. */
const THE_FILM: Show = { show: "", camera: "" };

/** A look at a scene from anywhere, and what was seen before that. It is in no project. */
type Free = {
  scene: string;
  at: Around;
  before: { show: Show; time: Time };
  /** The shot that was on screen before that. */
  shot: string | undefined;
  /** The moment of the scene then. */
  t: number;
};

/** Something that is made of others, on the way into it, and what was on screen before that. */
type Into = {
  /** The scene in it. */
  scene: string;
  name: string;
  /** What was gone into. */
  placement: string;
  show: Show;
  free: Free | undefined;
  time: Time;
};

const NONE_SEEN: ReadonlySet<string> = new Set();
/** What says which one of a project it is for, by its id. */
const OF_ONE = /"[a-z]{2}_[0-9a-z]{26}"/;
/**
 * What makes something that gets a name or a place beside what is there, or is about the frame on
 * screen and changes which one that is. Pressed twice in a hurry the second one waits for the
 * first, so that it knows of it.
 */
const MAKES =
  /^(film\.create|marker\.add|shot\.(add|duplicate|split|trimTo|insert|overwrite)|layer\.add|entity\.groupFrom|scene\.(insert|remove)Time)$/;
/** What has nothing to do with the project that is open. */
const OF_NONE = /^(project|engine|find|help|all|defaults)\./;
/** The two shots that stand side by side there, when there are two. */
const jointOf = ({ front, back }: Cut): Joint | undefined =>
  front && back ? { front, back } : undefined;
/**
 * The whole editor: what is chosen, the time, the room and what is looked at. Everything else
 * that is on the page is an answer of the engine, or belongs to one panel alone.
 */
export function Editor() {
  /** The ids of what is chosen. The panels are about the first one. */
  const [all, setAll] = useState<string[]>([]);
  const [chosen = ""] = all;
  /** What was gone into, from the outermost on. It counts while the last one is on screen. */
  const [trip, setTrip] = useState<Into[]>([]);
  /** Those in a scene that hide what goes along with them. */
  const [closed, setClosed] = useState<ReadonlySet<string>>(new Set());
  /** What the next press on the picture puts there: all of the above, or nothing. */
  const [here, setHere] = useState<string[]>();
  /** Whose fields are all shown. */
  const [group, setGroup] = useState<Within>();
  /** Which problem is open. Not its number, which is another one's once that is corrected. */
  const [problem, setProblem] = useState<string>();
  const [paths, setPaths] = useState<Record<string, Path>>({});
  /** The points that were chosen of one of them. */
  const [points, setPoints] = useState<OnPath>();
  /** The layer that was chosen, also when it is gone for now. */
  const [wanted, setWanted] = useState<Chosen>();
  /** What is between two shots, when that is chosen and nothing else. */
  const [between, setJoint] = useState<Joint>();
  /** The sound of the film that is chosen when nothing else is. */
  const [sound, setSound] = useState("");
  /** The same for a marker. */
  const [marker, setMarker] = useState("");
  /** Whether a press on the strip cuts there. */
  const [tool, setTool] = useState(false);
  /** The part of a scene that was chosen to be put into the film. */
  const [picks, setPicks] = useState<Source>();
  /** That part and the one of the film are not as long, and somebody is asked what counts. */
  const [unlike, setUnlike] = useState<Unlike>();
  const [time, setTime] = useState(BEGINNING);
  const [room, setRoom] = useState<Room>("place");
  const [show, setShow] = useState(THE_FILM);
  /**
   * The film of the timeline. It is another one only when somebody chooses or makes one, when it
   * is gone, and when another project is opened. Everything else asks here which one it is.
   */
  const [filmChosen, setFilmChosen] = useState("");
  /** The one it was when the page was drawn last. */
  const [filmBefore, setFilmBefore] = useState("");
  const [free, setFree] = useState<Free>();
  /** What the small picture shows, and whether that is in the big one instead. */
  const [small, setSmall] = useState<SmallWhat>("above");
  /** In which rooms the other picture is the big one. */
  const [swaps, setSwaps] = useState<Partial<Record<Room, boolean>>>({});
  const [folded, setFolded] = useState(false);
  /** What was turned by hand and looks somewhere instead, and why that did not show. */
  const [byHand, setByHand] = useState<{
    why: string;
    args: Args["placement.turnBy"];
    shot: string | undefined;
  }>();
  /** What was found that a shot shows. */
  const [found, setFound] = useState<{ shot: string; seen: ReadonlySet<string> }>();
  const [second, setSecond] = useState<Second>();
  /** Whether the film that was just opened has to play as soon as it is on screen, or is told to. */
  const [begins, setBegins] = useState<false | "soon" | "told">(false);
  /** The same at once, because somebody can take over before the page has drawn that. */
  const toBegin = useRef<typeof begins>(false);
  const begin = useCallback((to: typeof begins) => {
    toBegin.current = to;
    setBegins(to);
  }, []);
  /** The lens that was asked for last, for which camera, and until when the screen may not know. */
  const lensAsked = useRef({ lens: 0, camera: "", until: 0 });
  /** The camera through which somebody only looks at the film, which is taken with another one. */
  const [preview, setPreview] = useState("");
  /** What a hand does with the camera that is on screen, when that is what it moves. */
  const [aims, setAims] = useState<Tool>();
  /** Where the keys trim, and what, as long as they do. */
  const [trims, setTrims] = useState<Trims>();
  const trimmer = useRef<Trimmer>(null);
  const two = useTwo();
  const joint = trims ? jointOf(trims.cut) : between;
  /** What waits until somebody says which shots change with their camera. */
  const [waits, setWaits] = useState<Waits>();
  /** The cameras that change for all of their shots, until another one is on screen. */
  const forAll = useRef<string[]>([]);
  /** The command that a hand is about, as it would be when the hand lets go. */
  const inHand = useRef<Command>(undefined);
  const [sizes, setSizes] = useState(remembered);
  const [jobs, setJobs] = useState(false);
  const [used, setUsed] = useState<Used>();
  const exporter = useRef<Exporter>(null);
  const photographer = useRef<Photographer>(null);
  const panelOfDefaults = useRef<Pick<App, Settled>>(null);
  /** How many steps of the history are shown. */
  const [steps, setSteps] = useState(200);
  const files = useRef<HTMLInputElement>(null);
  const [look, setLook] = useState<Look | FilmLook>(NOTHING);
  /** What the last command made of the numbers of frames, when it was about them. */
  const [recount, setRecount] = useState<Recount>();
  /** What it made slower than somebody said. */
  const [less, setLess] = useState<Less[]>();
  const [baked, setBaked] = useState<Baked[]>();
  /** How many things looked at what it took away. */
  const [gone, setGone] = useState(0);
  /** What it could not do, and why. */
  const [leftOut, setLeftOut] = useState<Left[]>();
  /** What is looked for, since when, and in which window. */
  const [finding, setFinding] = useState<{ first: Finding; turn: number; page: Document }>();
  const [explained, setExplained] = useState<Name>();
  /** Whether the list of all commands is open, and what it does. */
  const [listed, setListed] = useState(false);
  const commands = useRef<Pick<App, Mine>>(null);
  const [dragging, setDragging] = useState(false);
  const ended = () => {
    held.current = undefined;
    drawer.current = undefined;
    setDrawing(undefined);
    plays.ended();
    begin(false);
  };
  const {
    engine,
    running,
    store,
    list,
    parts,
    state,
    turn,
    restart,
    trouble,
    setTrouble,
    refuse,
    understood,
  } = useEngine(ended, () => begin("soon"));
  /** Whether a sound device counts the time of a film that plays. */
  const counts = useValue(engine?.device.counts);
  const [panels] = useState(() => new Part(fetchPanels, NO_PANELS, RELOAD));
  const coming = useValue(panels)?.state;
  const later = panels.here;
  /** Whether there was a picture yet, or none could be drawn. */
  const [drawn, setDrawn] = useState(false);
  /** Which frame of which film `look` is of. */
  const [lookOf, setLookOf] = useState("");
  /** What was pressed before its panel was here, once each. */
  const [early, setEarly] = useState<{ name: Name; given: Given }[]>([]);
  const held = useRef<Drag>(undefined);
  /** Whether something of the library is carried over the pictures, and how to put it down. */
  const [carrying, setCarrying] = useState(false);
  const setDown = useRef<() => void>(undefined);
  /** The way that is being drawn, and what does that. */
  const [drawing, setDrawing] = useState<Drawn>();
  const drawer = useRef<Drawer>(undefined);
  /** What was pinned at once, and all but what. */
  const [setOf, setSetOf] = useState<{ free: string; ids: string[] }>();
  /** When everything is done that hands did, and nobody draws any more. */
  const idle = useSteady((): Promise<void> => {
    const drawn = drawer.current?.finish();
    // What a hand does from now on is not waited for.
    return drawn ? drawn.then(() => turns.current) : turns.current;
  });
  /** Until everything is done that hands began. */
  const turns = useRef(Promise.resolve());
  const [[outline, settledFrames], isComing] = useProjectSeen(engine);
  /** How long everything would be with what the keys only try. */
  const [tried, setTried] = useState<{ film: string; frames: FilmFrames }>();
  // Without a real card only little of it still moves.
  const isSlow = useWatch(engine, "engine.card")?.software;
  useDefaults();
  const looks = useSettings(isSlow, later);
  const { allPaths, onion, guides, precise, stretch, stripes, asOne, snapping, onlyInShot, vary } =
    looks;
  const { quality, unfolded, rooms } = looks;
  const draws = useSame(drawsOf(quality.level));
  useEffect(() => {
    // When this fails the engine is gone, and others say so.
    engine?.drawSmall(draws).catch(() => {});
  }, [engine, draws]);
  const theirs = chosenIn(outline, chosen).placements.map(({ id }) => id);
  const layered = theirs.find((id) => id === wanted?.placement) ?? theirs[0];
  const its = { placement: layered, t: 0 };
  const layers = layersIn(useWatch(layered ? engine : undefined, "motion.layers", its));
  const layer = layers.some(({ id }) => id === wanted?.id) ? wanted : undefined;
  const layerId = layer?.id;
  const goesInto = intoOf(layers, layer)?.id;
  const isTried = (at: number) => tried && outline?.films[at]?.id === tried.film;
  const frames = tried
    ? settledFrames.map((is, at) => (isTried(at) ? tried.frames : is))
    : settledFrames;
  const hasFrames = (at: number) => {
    const count = frames[at];
    return count !== undefined && "frames" in count && count.frames > 0;
  };
  const filmAt = (id: string) => outline?.films.findIndex((one) => one.id === id) ?? -1;
  // Also a film without any shot has a format, and shots that are all off.
  const format = Math.max(0, filmAt(filmChosen));
  const [settings, settled] = [outline?.films[format], frames[format]];
  const counted = settled && "shots" in settled ? settled : undefined;
  const settledNow = settledFrames[format];
  const settledOne = settledNow && "shots" in settledNow ? settledNow : undefined;
  const filmNow = settings?.id ?? "";
  if (outline && filmNow !== filmChosen) {
    setFilmChosen(filmNow);
    // It was only seen because that film had nothing yet, and that is gone.
    if (show.instead !== undefined && show.instead === filmChosen) setShow(THE_FILM);
  }
  // Nobody sees what is chosen in another film, so nothing must happen to it.
  const elsewhere = (id = "") => (byId(outline?.shots ?? [], id)?.film ?? filmNow) !== filmNow;
  if (all.some(elsewhere)) setAll(all.filter((id) => !elsewhere(id)));
  if (outline && filmNow !== filmBefore) {
    setFilmBefore(filmNow);
    setJoint(undefined);
    setSound("");
    if (elsewhere(group?.of)) setGroup(undefined);
  }
  // As long as there is nothing to see in the film it is a scene, and never another film.
  const instead = settled && !hasFrames(format) ? outline?.scenes[0] : settings;
  const isScene = byId(outline?.scenes ?? [], show.show) !== undefined;
  const shown = isScene ? show : { show: instead?.id ?? "", camera: "" };
  const seen = see(outline, frames, shown, time.moment);
  const ready = state === "ready";

  // Whatever changes, the picture and the numbers follow together.
  const { film, n, scene, camera } = seen;
  // What is still on the page may be gone already.
  const waiting = seen.waiting || isComing;
  const [filmId, sceneId, cameraId] = [film?.id, scene?.id, camera?.id];
  /** Everything that can be done, also for what is made before that is known here. */
  const acts: Doing["act"] = (...how) => act(...how);
  const plays = usePlaying({
    ...{ engine, running, film: filmId, films: seen.films, frames: seen.frames, n },
    ...{ setTime, setLook, setTrouble },
    chosen: () => picked.map(({ id }) => id),
    act: acts,
    leads: (n) => trimmer.current?.goes(n) ?? n,
  });
  const { playing, stop, go, standStill, atOnce } = plays;
  // A film that plays shows its frames by itself. Only what else is new has to be asked for.
  const still = playing ? undefined : n;
  const rate = seen.frames?.fps;
  const head = useEffectEvent(() => ({ n, t: rate ? startOf(n, rate) : 0 }));
  const isFree = free !== undefined && free.scene === sceneId;
  const way = trip.at(-1)?.scene === sceneId ? trip : [];
  const shot = "shot" in look ? outline?.shots.find(({ id }) => id === look.shot) : undefined;
  /** What plays is always the film, and only a camera of the same scene can see the same. */
  const previewed =
    film &&
    !playing &&
    shot &&
    preview !== shot.camera &&
    byId(outline?.placements ?? [], preview)?.scene === shot.scene
      ? preview
      : undefined;
  useEffect(() => {
    if (preview && !previewed && !playing && (!filmId || shot)) setPreview("");
  }, [preview, previewed, playing, filmId, shot]);
  // Whoever chooses one while it plays wants to see it as soon as that has stopped.
  useEffect(() => {
    if (playing) setPreview("");
  }, [playing]);
  // Whoever goes to another shot is asked again there.
  const place = `${shot?.id} ${sceneId}`;
  // biome-ignore lint/correctness/useExhaustiveDependencies: only when another one is on screen
  useEffect(() => {
    forAll.current = [];
    setWaits(undefined);
  }, [place]);
  const listedOnly = useMemo(() => {
    if (!onlyInShot || !shot) return undefined;
    const seen = found?.shot === shot.id ? found.seen : NONE_SEEN;
    return { seen, camera: shot.camera };
  }, [onlyInShot, found, shot]);
  /** The camera that the picture is seen by. */
  const through = isFree ? undefined : film ? (previewed ?? shot?.camera ?? undefined) : cameraId;
  // Whoever looks from anywhere else is done with it.
  if (trims && !(film && (ROOMS[room].panels as readonly Is[]).includes("timeline")))
    setTrims(undefined);
  if (aims && (isFree || !(through || look === NOTHING))) setAims(undefined);
  const ends = useWatch(sceneId ? engine : undefined, "scene.end", { scene: sceneId });
  const until = ends && "t" in ends ? ends.t : 0;
  const inView = sceneId ?? (shot ? (shot.scene ?? undefined) : outline?.scenes[0]?.id);
  // As long as the picture is still one of before, the shot there says which scene it is.
  const isOld = !("shot" in look && byId(outline?.shots ?? [], look.shot));
  const listedShot = isOld && outline && film ? shotAt(outline, film, n) : shot;
  const listedScene = film && listedShot ? (listedShot.scene ?? "") : sceneId;
  // A scene without a camera is seen all the same.
  const eye = isFree ? free.at.eye : sceneId && !cameraId ? beginning() : undefined;
  /** One room has a small picture, and two others have the plan, which can both be the big one. */
  const hasPlan = (ROOMS[room].panels as readonly Is[]).includes("plan");
  const hasTwo = room === "shoot" || hasPlan;
  const swapped = hasTwo && swaps[room] === true;
  const planScene = hasPlan || (room === "shoot" && small === "above") ? inView : undefined;
  const plan = usePlan(engine, planScene, shapeOf(settings?.size));
  const at = flicks(time.seconds);
  useEffect(() => {
    if (!ready || !engine || !outline || waiting) return;
    const placements = placementsOf(outline, all).map(({ id }) => id);
    const before = onion.on ? onion : undefined;
    const marked = { placements, layer: layerId, paths: allPaths, onion: before };
    const { n, t } = head();
    const draw = async () => {
      if (filmId) {
        // When this fails, the picture does too.
        if (still !== undefined) engine.play("play.seek", { film: filmId, t }).catch(() => {});
        return engine.lookFilm({ film: filmId, n, camera: previewed, ...marked });
      }
      if (sceneId) {
        const view = { scene: sceneId, camera: cameraId, eye, flicks: at, ...marked };
        return engine.look({ ...view, film: filmNow || undefined });
      }
      await engine.showSample(at);
      return NOTHING;
    };
    const key = `${filmId} ${n}`;
    const fail = (error: Error) => {
      if (running.current === engine) setTrouble({ why: error.message, restart: true });
      setLookOf(key);
    };
    draw()
      .then((seen) => {
        // Nobody sees this one any more, and the next is on its way.
        if (!seen) return;
        setLook((old) => same(old, seen));
        setLookOf(key);
      }, fail)
      .finally(() => setDrawn(true));
  }, [
    ready,
    engine,
    outline,
    waiting,
    all,
    layerId,
    allPaths,
    onion,
    filmId,
    still,
    previewed,
    sceneId,
    cameraId,
    filmNow,
    eye,
    at,
  ]);
  // Once, when nobody waits for a picture any more.
  const isBusy = !drawn;
  useEffect(() => {
    if (isBusy && state !== "failed") return;
    if (panels.value.state === "none") panels.get().catch(() => {});
  }, [isBusy, state, panels]);

  useEffect(() => {
    const ids = placementsOf(outline, all).flatMap(({ id, moves }) => (moves ? [id] : []));
    if (!engine) return;
    if (ids.length === 0) return setPoints(undefined);
    const put = (said: Answers["motion.path"]) => {
      const paths = pathsOf(ids, said);
      setPaths((old) => same(old, paths));
      // One that is gone is not chosen any more, also when it comes back.
      setPoints((on) => chosenOn(on, paths));
    };
    // When this fails the engine is gone, and says so itself.
    const its = layerId ? { into: layerId } : {};
    engine.ask("motion.path", { placements: ids, ...its }).then(put, () => {});
  }, [engine, outline, all, layerId]);

  // After the two above: the picture has to be at the beginning, and somebody has to hear it play.
  useEffect(() => {
    if (begins !== "soon" || !ready || !engine || !filmId || !rate || waiting || playing) return;
    // First the page is whole. What comes onto it would hold up the film on a slow computer.
    if (!later && coming !== "failed") return;
    const play = () => {
      if (document.hidden || toBegin.current !== "soon") return;
      begin("told");
      const end = () => toBegin.current === "told" && begin(false);
      // When this fails the engine is gone, and says so itself.
      // Another one can come right after this, and that has to play as well and not to stop.
      engine.play("play.shuttle", { film: filmId, rate: 1 }).then(end, end);
    };
    play();
    document.addEventListener("visibilitychange", play);
    return () => document.removeEventListener("visibilitychange", play);
  }, [begins, begin, ready, engine, filmId, rate, waiting, playing, later, coming]);

  const read: ReadTime = useCallback(
    async (args) => understood(await running.current?.ask("time.read", args)),
    [understood],
  );

  const isTyping = () =>
    [document, second?.window.document].some((page) => page?.querySelector(UNSENT));
  /** What was typed right before is on its way, and the engine answers in order. */
  const typedFirst = async (does: () => unknown) => {
    if (isTyping()) {
      // A number is read before it is sent.
      await idle();
      // And one of a row waits for the others of it before that.
      await allSent();
      await running.current?.ask("engine.card");
    }
    return does();
  };
  /**
   * Another project on its way. Until it is here nothing is done to the one before it. In the
   * end it says whether that is still the same one, which only went to another place.
   */
  const opening = useRef<Promise<boolean>>(undefined);
  const isSame = useRef(false);
  const [isOpening, setOpening] = useState(false);
  /** What was pressed since. It is meant for the new one. */
  const [pressed, setPressed] = useState<{ name: Name; given: Given }[]>([]);
  const project = useProject({
    ...{ running, store, name: outline?.name, refuse, typedFirst },
    opens: (it) => {
      const films = outline?.films.map(({ id }) => id) ?? [];
      const over = (now?: Outline) => {
        const same = !now || now.films.some(({ id }) => films.includes(id));
        if (opening.current === mine) {
          opening.current = undefined;
          isSame.current = same;
          setOpening(false);
        }
        return same;
      };
      const mine = it.then(over, () => over());
      // What was pressed before this belongs to one that nobody will see.
      setPressed([]);
      opening.current = mine;
      setOpening(true);
    },
    stop,
    leaves: () => setTrouble(undefined),
    came: () => {
      setRecount(undefined);
      setProblem(undefined);
      // The first one, also when this is the same project once more.
      setFilmChosen("");
      // What was chosen of a scene is of the one before, also when both are called the same.
      setPicks(undefined);
      setUnlike(undefined);
      lookAt(THE_FILM);
      setTime(BEGINNING);
      begin(false);
    },
    shows: () => begin("soon"),
  });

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

  const planned =
    <A,>(does: (args: A) => unknown) =>
    (args: A) =>
      planScene ? does(args) : refused("badValue", "there is no plan on screen");

  /** All of the scene in the plan, or all of what is chosen as it is now. */
  function fitPlan({ what }: Args["plan.fit"]) {
    if (what === "all") return plan.all();
    const placements = picked.map(({ id }) => id);
    if (placements.length === 0) return refused("badValue", "nothing in this scene is chosen");
    const t = "t" in look ? look.t : at;
    return plan.fit({ placements, t, shot: "shot" in look ? look.shot : undefined });
  }

  /** Looks at the film that is chosen, or at a scene through one of its cameras. */
  function lookAt(to: Show) {
    unseen.current = [];
    setFree(undefined);
    setShow(to);
  }

  /** As long as there is nothing to see in the film, the scene that is on screen stays. */
  function chooseFilm(id: string) {
    const has = hasFrames(filmAt(id));
    if (!has && !isSeen()) return onceSeen({ film: id });
    stop();
    setFilmChosen(id);
    if (has) lookAt(THE_FILM);
    else if (filmId && inView) enterScene(inView, shot?.camera ?? "", id);
  }

  /** What waits for the picture of the moment that somebody went to right before it. */
  const unseen = useRef<(Looks | { film: string })[]>([]);
  const [, setUnseen] = useState(0);
  /** What was typed before the first of them is still on its way. */
  const typing = useRef(false);

  /** Whether `look` is of the moment on the page, and nobody is on the way to another one. */
  function isSeen() {
    if (unseen.current.length > 0 || waiting || isTyping()) return false;
    if (!film) return true;
    return playing ? !plays.isGoing() : atOnce() === n && lookOf === `${film.id} ${n}`;
  }

  /** Does it as soon as that is so. What comes after it waits for it. */
  function onceSeen(what: Looks | { film: string }) {
    unseen.current.push(what);
    if (unseen.current.length > 1) return;
    if (playing) stop();
    typing.current = true;
    const sent = () => {
      typing.current = false;
      setUnseen((times) => times + 1);
    };
    typedFirst(() => {}).then(sent, sent);
  }

  const doUnseen = useEffectEvent(() => {
    const [all, first] = [unseen.current, unseen.current[0]];
    if (!first || typing.current || waiting) return;
    if (film && (playing || atOnce() !== n || lookOf !== `${film.id} ${n}`)) return;
    if ("film" in first) {
      unseen.current = [];
      chooseFilm(first.film);
      unseen.current = all.slice(1);
    } else {
      const end = all.findIndex((one) => "film" in one);
      const some = end < 0 ? all : all.slice(0, end);
      for (const one of some) "change" in one && lookNow(one, look.camera);
      unseen.current = all.slice(some.length);
    }
    if (unseen.current.length > 0) setUnseen((times) => times + 1);
  });
  useEffect(() => doUnseen());

  /** Shows what somebody chose: a film, or a scene through one of its cameras. */
  function chooseShow(to: Show) {
    if (filmAt(to.show) >= 0) return chooseFilm(to.show);
    stop();
    lookAt(to);
  }

  /** It is in a scene what the time on screen is there, also when that is one of a film. */
  const inScene = (time: Time): Time =>
    "t" in look ? { ...time, seconds: look.t / FLICKS_PER_SECOND } : time;

  function enterScene(scene: string, camera: string, instead?: string) {
    stop();
    setShow({ show: scene, camera, ...(instead && { instead }) });
    setTime(inScene);
  }

  /** From where all of it is seen, or what is chosen, as one looks now. */
  async function fitView({ what }: Args["view.fit"]) {
    const { camera: sight } = look;
    const engine = running.current;
    if (!engine || !inView || !sight) return refused("badValue", "no scene is seen");
    const placements = picked.map(({ id }) => id);
    const isAll = what === "all";
    if (!isAll && placements.length === 0)
      return refused("badValue", "nothing in this scene is chosen");
    const [width, height] = shapeOf(settings?.size);
    const t = "t" in look ? look.t : at;
    const shot = "shot" in look ? look.shot : undefined;
    const some = isAll ? { seen: true } : { t, shot, placements };
    const ask = { scene: inView, ...some, aspect: width / height };
    const from = (q: Eye["q"]) => engine.ask("view.plan", { ...ask, q });
    let { q } = sight;
    let said = await from(q);
    if ("refused" in said) return said;
    const above = said.across && notBelow(q, said.p, farFrom(said.across, sight), limits.current);
    if (above && above !== q) {
      // From there it is as wide as it is from there.
      q = above;
      said = await from(q);
      if ("refused" in said) return said;
    }
    const { p, across } = said;
    if (across !== null) lookAround((is) => fitted(is, p, farFrom(across, sight), q));
  }

  /**
   * With `through` it can go through the ground. What is done to a picture that was seen like
   * `by` can come here when another one is there already.
   */
  const lookAround = useSteady(
    (change: Looks["change"], through?: boolean, by?: Look["camera"]) => {
      if (!isFree && !isSeen()) return onceSeen({ change, through: through === true });
      if (!inView || !(isFree || look.camera)) return refused("badValue", "no scene is seen");
      const isOther = !isFree && by && by !== look.camera;
      lookNow({ change, through: through === true }, isOther ? look.camera : undefined);
    },
  );

  function lookNow({ change, through }: Looks, late?: Look["camera"]) {
    if (!inView || !(isFree || look.camera)) return;
    if (!isFree) enterScene(inView, "");
    setFree((old) => {
      const from = old?.scene === inView ? old : undefined;
      const at = from?.at ?? around(look.camera ?? beginning());
      const seenShot = "shot" in look ? look.shot : undefined;
      const before = from?.before ?? { show, time: inScene(time) };
      const t = from ? from.t : flicks(inScene(time).seconds);
      const until = through ? { all: limits.current.all } : limits.current;
      const now = change(at, until, late ?? undefined);
      return { scene: inView, at: now, before, shot: from ? from.shot : seenShot, t };
    });
  }

  /** This never chooses a film. As long as there is nothing to see in it, the scene stays. */
  function lookBack({ scene, before, shot }: Free) {
    const camera = byId(outline?.shots ?? [], shot)?.camera ?? "";
    setFree(undefined);
    setShow(shot && !hasFrames(format) ? { show: scene, camera } : before.show);
    setTime(before.time);
  }

  /** With the layer that is chosen now. */
  const inLayer = (command: Command): Command => {
    const { name, args } = command;
    return args ? ({ ...command, args: into(name, args, layer) } as Command) : command;
  };
  /** What stays where it is does so at the moment on screen, when nobody says another one. */
  const atThisMoment = useSteady((command: Command): Command => {
    const { name, args } = command;
    const isTurn = name === "placement.turnBy" || name === "placement.growBy";
    const isOne =
      isTurn ||
      name === "placement.setParent" ||
      name === "placement.delete" ||
      name === "placement.ungroup";
    const isSome =
      name === "entity.groupFrom" ||
      name === "placement.toGround" ||
      name === "placement.align" ||
      name === "placement.distribute" ||
      name === "placement.duplicate";
    const isFocus = name === "camera.setFocus" && args.span === undefined;
    const isAim = name === "camera.aim" || name === "camera.setExposure" || isFocus;
    if (!isOne && !isSome && !isAim && name !== "entity.delete") return inLayer(command);
    const now = moment(atOnce());
    const one = isOne ? args.placement : isAim ? args.camera : undefined;
    const id = isSome ? args.placements[0] : (one ?? (args as { entity?: string }).entity);
    const isSeen = chosenIn(outline, id ?? "").placements.some(({ scene }) => scene === inView);
    const its = isTurn || isAim ? inLayer(command) : command;
    if (!now || !isSeen || "t" in args || "T" in args) return its;
    return { ...its, args: { ...its.args, ...now.when }, seenShot: now.shot } as Command;
  });

  const onScreen = useSteady(() => moment(atOnce())?.shot);

  /** So many commands were sent and not answered, and so many turns of a hand go on. Nobody can
   * save what they do yet. */
  const onWay = useRef(0);
  /** What the last command changed that made something once more. */
  const changed = useRef<Done["changed"]>([]);
  /** Everything that changes the project goes through here. */
  const tell = useCallback(
    async (command: Command, inTurn = false): Promise<Done | Refused | undefined> => {
      onWay.current++;
      try {
        // What was typed or done by hand comes before what is pressed right after it.
        if (!inTurn && !command.name.startsWith("drag.")) await idle();
        while (opening.current) {
          // A turn of a hand ends with the project that it was done to.
          if (command.name.startsWith("drag.") || !(await opening.current)) return;
        }
        const sent = inTurn ? command : atThisMoment(command);
        if (sent.name === "drag.begin") {
          inHand.current = { name: sent.args.name, seenShot: sent.seenShot } as Command;
        } else if (sent.name === "drag.update" && inHand.current) {
          inHand.current = { ...inHand.current, args: sent.args.args } as Command;
        }
        const said = await running.current?.run(sent);
        if (!said) return said;
        if ("refused" in said) {
          const { say, fix, at, shared } = said.refused;
          // It is over, whether that was done or not.
          if (sent.name === "drag.commit") setDragging(false);
          const whole = sent.name === "drag.commit" ? inHand.current : sent;
          if (shared && whole) {
            const isSaid = shared.cameras.every((id) => forAll.current.includes(id));
            if (isSaid) return tell({ ...whole, scope: "all" }, true);
            setTrouble(undefined);
            // What said nothing about the shot on screen can be meant for that one all the same.
            const seenShot = whole.seenShot ?? onScreen();
            const isOwn = shared.cameras.length === 1 && shared.shots.includes(seenShot ?? "");
            const command = isOwn ? { ...whole, seenShot } : whole;
            setWaits({ ...shared, own: shared.own || isOwn, command });
            return said;
          }
          refuse(say, true, fix, at);
          return said;
        }
        // These only follow a refusal, or a key or a hand that has nothing to do with one.
        const { name } = command;
        const isNothing = name === "drag.commit" && !said.changed.length;
        if (name !== "drag.cancel" && !isNothing) {
          setTrouble(undefined);
          setWaits(undefined);
        }
        if (command.name.startsWith("drag.")) setDragging(!/commit|cancel/.test(command.name));
        setRecount(said.frames);
        setLess(said.less);
        setBaked(said.baked);
        setGone(said.targetGone?.length ?? 0);
        setLeftOut(said.left);
        // Then it can look as if the button did nothing at all.
        const [kept] = said.left ?? [];
        if (kept && !said.changed.length && !name.startsWith("drag.")) {
          refuse(`Nothing changed: ${kept.why}`, true);
        }
        if (/^(placement\.(duplicate|ungroup)|drag\.commit)$/.test(name))
          changed.current = said.changed;
        return said;
      } catch (error) {
        refuse(error);
      } finally {
        onWay.current--;
      }
    },
    [refuse, atThisMoment, onScreen, idle],
  );
  /** Says whether it was done. */
  const run = useCallback(
    async (command: Command, inTurn = false) => {
      const said = await tell(command, inTurn);
      return said !== undefined && "changed" in said;
    },
    [tell],
  );

  /** Does what waited, for the shot on screen or for all that are taken with the same camera. */
  async function decide({ shots }: Args["camera.decide"]) {
    if (!waits) return;
    const { command, cameras } = waits;
    setWaits(undefined);
    if (shots === "none") return;
    if (shots === "all") forAll.current = [...forAll.current, ...cameras];
    await idle();
    const isOne = shots === "thisShot";
    const its = { scope: shots, ...(isOne && { seed: newId("sd") }) } as const;
    const old = cameras.map((id) => byId(outline?.placements ?? [], id)?.entity);
    if (!(await run({ ...command, ...its }, true)) || !isOne) return;
    // The new one is the one that somebody has in hand.
    const { shots: all = [] } = running.current?.watch("project.outline").value ?? {};
    const own = byId(all, command.seenShot)?.camera;
    const isOld = (id: string) => cameras.includes(id) || old.includes(id);
    setAll((all) => all.map((id) => (own && isOld(id) ? own : id)));
  }

  /** Turns a camera with a hand that holds what it sees in the plan. */
  const turnSight = (camera: string, at: Point, from: PointerEvent) => {
    const now = moment(atOnce(), plan.eye);
    const over = (from.target as Element).closest(".canvas")?.querySelector("canvas");
    const picture = over?.getBoundingClientRect();
    if (!later || !now || !plan.sight || !picture) return;
    choose(camera);
    if (placementsOf(outline, [camera])[0]?.pinned) return refuse("It is pinned");
    standStill(now);
    later.turnCamera(window, from, { camera, at, sight: plan.sight, picture, when: now.when }, () =>
      startDrag("placement.turnBy", now.shot),
    );
  };

  const readAmount: Cells["read"] = useSteady(async (args) => {
    const film = settings?.id;
    return understood(await running.current?.ask("amount.read", { film, ...args }))?.value;
  });
  const readLength: ReadTime = useSteady((args) => read({ film: settings?.id, ...args }));
  const ways = {
    read: readAmount,
    time: readLength,
    drag: useSteady(startDrag),
    turn: useSteady(newTurn),
  };
  const count = countOf(settings);
  const numberOf = useSteady((id: string) => {
    const film = byId(outline?.shots ?? [], id)?.film;
    const its = outline?.shots.filter((shot) => shot.film === film) ?? [];
    return its.findIndex((shot) => shot.id === id) + 1;
  });
  const cells: Cells = useSame({ run, understood, ...ways, count, numberOf });
  const rightAgain = useCallback(() => void understood({}), [understood]);

  /** What is seen and chosen now counts until its end, whatever is pressed meanwhile. */
  function newTurn(): ReturnType<Cells["turn"]> {
    // Whoever does something else has drawn enough.
    drawer.current?.finish();
    const before = turns.current;
    const { promise, resolve } = Promise.withResolvers<void>();
    turns.current = before.then(() => promise);
    const film = settings?.id;
    // What was typed is read first, and the field can be gone by then.
    onWay.current++;
    promise.then(() => onWay.current--);
    return {
      before,
      done: resolve,
      run: (command) => run(inLayer(command), true),
      read: (args) => readAmount({ film, ...args }),
      time: (args) => read({ film, ...args }),
    };
  }

  /** It is part of the turn of a hand, or has its own. */
  function startDrag(name: string, seenShot?: string, turn?: Turn): Drag {
    trimmer.current?.finish();
    // A hand can take hold of the next thing before a key lets go of the last one.
    held.current?.commit();
    const { before, done } = turn ?? newTurn();
    const inTurn = async (command: Command) => {
      await before;
      if (command.name !== "drag.update") return run(command);
      return run({ ...command, args: { args: into(name, command.args.args as object, layer) } });
    };
    const {
      update,
      commit,
      done: until,
      cancel,
    } = drag(inTurn, name, seenShot ?? moment(atOnce())?.shot);
    const end = (how: () => Promise<void>) => () => {
      if (held.current === started) held.current = undefined;
      return how().finally(done);
    };
    const started = { update, commit: end(commit), done: until, cancel: end(cancel) };
    held.current = started;
    return started;
  }

  /** What frame `n` shows, or a scene when no film is looked at. */
  function moment(n: number, plan?: Eye): Moment | undefined {
    const view = plan ?? eye;
    if (outline && film && rate) {
      const says = timecode(n, rate, film.startTimecode);
      const when = { T: startOf(n, rate) };
      return {
        ask: { film: film.id, n, ...(plan ? { view: plan } : { camera: previewed }) },
        when,
        shot: shotAt(outline, film, n)?.id,
        says,
      };
    }
    if (!sceneId) return undefined;
    const t = flicks(time.seconds);
    const ask = { scene: sceneId, t, ...(view ? { view } : { camera: cameraId }) };
    const shot = isFree ? free.shot : undefined;
    return { ask, when: { t }, shot, says: timeText(t, countOf(settings)) };
  }

  /** Carries something from the library, until the button that is down is let go of. */
  const carry = useSteady((entity: string, from?: PointerEvent) => {
    setDown.current?.();
    if (!later) return;
    setDown.current = later.carry(window, { ...carrier, entity }, from);
    if (!from) setCarrying(true);
  });
  const carrier: Omit<Carried, "entity"> = {
    engine: () => running.current,
    scene: useSteady(() => inView),
    moment: useSteady((isPlan) => moment(atOnce(), isPlan ? plan.eye : undefined)),
    vary: useSteady(() => vary),
    start: useSteady((now) => {
      setCarrying(true);
      standStill(now);
      return startDrag("placement.drop", now.shot);
    }),
    put: useSteady((id) => choose(id)),
    over: () => setCarrying(false),
  };

  /** Pins all but what is chosen. Once more lets go of those that this has pinned. */
  async function pinOthers({ keep }: { keep?: string[] }) {
    const free = keep ?? picked.map(({ id }) => id);
    if (setOf && setOf.free === String(free) && stillSet.length > 0) {
      setSetOf(undefined);
      return command("placement.unpin", { placements: stillSet });
    }
    const said = await tell({ name: "placement.pinOthers", args: { keep: free } });
    if (!said || "refused" in said) return false;
    const ids = said.changed.flatMap(({ list, id }) => (list === "placements" ? [id] : []));
    if (ids.length === 0) return refused("badValue", "all others are pinned already");
    setSetOf({ free: String(free), ids });
  }

  /** Lets somebody press where what is chosen goes, or that is over. */
  function drawPath() {
    if (drawer.current) return drawer.current.finish();
    const [now, one] = [moment(atOnce()), picked[0]];
    if (!later || !now || !one) return;
    standStill(now);
    const grows = other === "above" && !swapped;
    if (grows) setSwaps({ ...swaps, [room]: true });
    drawer.current = later.draw(window, {
      placement: one.id,
      now,
      into: layerId ? { into: layerId } : {},
      engine: () => running.current,
      moment: (isPlan) => seenIn.current(isPlan).now,
      sight: (isPlan) => seenIn.current(isPlan).sight,
      start: () => {
        const it = drawer.current;
        drawer.current = undefined;
        const started = startDrag("motion.drawPath", now.shot);
        // It has its own keys.
        held.current = undefined;
        drawer.current = it;
        return started;
      },
      shows: (is) => {
        setDrawing(is);
        if (is) return;
        drawer.current = undefined;
        if (grows) setSwaps((all) => ({ ...all, [room]: false }));
      },
      refuse,
    });
  }
  /** What is on screen now, also for what began when it was something else. */
  const seenIn = useRef((_isPlan: boolean): { now?: Moment; sight?: Sight } => ({}));
  seenIn.current = (isPlan) => {
    const now = moment(atOnce(), isPlan ? plan.eye : undefined);
    const sight = isPlan ? plan.sight : look.camera;
    return { ...(now && { now }), ...(sight && { sight }) };
  };
  /** Chooses all that is in a part of the picture and not pinned. */
  async function chooseIn(
    { box, more = false, covered = false }: Args["view.chooseIn"],
    eye?: Eye,
  ) {
    const [now, engine] = [moment(atOnce(), eye), running.current];
    if (!now || !engine) return refused("badValue", "no scene is seen");
    const shape = shapeOf(settings?.size);
    const size = shape.map((side) => Math.max(1, Math.round((side * 1920) / Math.max(...shape))));
    const ask = { ...now.ask, box, size, covered, pinned: false };
    const said = await engine.ask("view.inBox", ask);
    if ("refused" in said) return said;
    const ids = said.placements;
    setAll((all) => {
      if (!more) return ids;
      const others = all.filter((id) => !ids.includes(id));
      return ids.every((id) => all.includes(id)) ? others : [...others, ...ids];
    });
    setJoint(undefined);
    setSound("");
    return undefined;
  }

  async function chooseAt({ point, more, pinned = false }: Args["view.chooseAt"]) {
    if (!point.every((is) => is >= 0 && is <= 1)) {
      return refused("outOfRange", "a point of the picture goes from (0, 0) to (1, 1)");
    }
    const [now, engine] = [moment(atOnce()), running.current];
    if (!now || !engine) return refused("badValue", "no scene is seen");
    const [width, height] = shapeOf(settings?.size);
    const ask = { ...now.ask, point, aspect: width / height, pinned };
    const said = await engine.ask("view.pick", ask);
    if ("refused" in said) return said;
    const id = said.hits[0]?.placement;
    if (id || !more) choose(id ?? "", more ?? false);
    return undefined;
  }

  /** Takes back the last thing that was done to what is chosen or where it stands. */
  function undoThis() {
    const { entity, placements } = chosenIn(outline, chosen);
    const shot = byId(outline?.shots ?? [], chosen);
    const records = [entity ?? shot, ...placements].flatMap((one) => one?.id ?? []);
    if (records.length === 0) return;
    return run({ name: "history.undoThis", args: { records } });
  }

  /** With `more` it comes to what is chosen already, or is taken away from that. */
  const choose = useCallback((id: string, more = false) => {
    setAll((all) => {
      if (!more) return id ? [id] : [];
      return all.includes(id) ? all.filter((one) => one !== id) : [...all, id];
    });
    setJoint(undefined);
    setSound("");
    setMarker("");
  }, []);
  /** Chooses these and nothing else. All is about the first one. */
  const chooseAll = useCallback((ids: string[]) => {
    setAll(ids);
    setJoint(undefined);
    setSound("");
    setMarker("");
  }, []);
  const chooseSound = useCallback(
    (id: string) => {
      chooseAll([]);
      setSound(id);
    },
    [chooseAll],
  );
  const chooseMarker = useCallback(
    (id: string) => {
      chooseAll([]);
      setMarker(id);
    },
    [chooseAll],
  );

  /** Goes to the record in which something is wrong. */
  async function showProblem(at: number) {
    const is = (await running.current?.ask("project.problems", {}))?.problems[at];
    if (!is) return refused("outOfRange", `there is no problem ${at}`);
    const which = whichOf(is);
    if (which === problem) return setProblem(undefined);
    setProblem(which);
    const id = is.of?.split("/")[0];
    const shot = byId(outline?.shots ?? [], id);
    const placement = byId(outline?.placements ?? [], id);
    if (shot) chooseFilm(shot.film);
    if (placement) enterScene(placement.scene, "");
    choose(chosenIn(outline, id ?? "").entity || shot || placement ? (id ?? "") : "");
    setGroup(is.of && is.of !== "project" ? { of: is.of, path: [] } : undefined);
  }

  /** Whether the two shots of the joint still stand side by side. */
  function isJoined() {
    const on = outline?.shots.filter((shot) => shot.film === settings?.id && !shot.off) ?? [];
    // By now one of them can be gone, or something else stands between them.
    const at = on.findIndex(({ id }) => id === joint?.front);
    return at >= 0 && on[at + 1]?.id === joint?.back;
  }

  /** The next press on the picture puts there what is chosen, or that is called off. */
  function placeHere() {
    setHere(here || picked.length === 0 ? undefined : all);
  }

  const hide = useEffectEvent(() => {
    // A hidden page gets no pictures, and all of them would count as missed.
    if (document.hidden) stop();
  });
  const leave = useEffectEvent((event: BeforeUnloadEvent) => {
    const is = store.saving.value?.state;
    const saves = is === "saving" || is === "failed" || onWay.current > 0;
    const gone = is === "none";
    // What is made for somebody, or brought in, is nowhere else yet. The rest comes by itself.
    const makes = list.value.some(
      ({ kind, state }) =>
        (kind === "export" || kind === "import") && state !== "done" && state !== "failed",
    );
    const loses = saves || makes || isTyping() || (gone && engine?.history.value.undo);
    if (loses) event.preventDefault();
  });
  useEffect(() => {
    const leaving = (event: BeforeUnloadEvent) => leave(event);
    const hidden = () => hide();
    window.addEventListener("beforeunload", leaving);
    document.addEventListener("visibilitychange", hidden);
    return () => {
      window.removeEventListener("beforeunload", leaving);
      document.removeEventListener("visibilitychange", hidden);
    };
  }, []);

  // Things in another scene than that of the shot are nowhere at this moment.
  const near = ([id]: [string, unknown]) =>
    !shot || (outline && byId(outline.placements, id)?.scene === shot.scene);
  const where = Object.fromEntries(Object.entries(look.where).filter(near));

  const every = placementsOf(outline, all);
  /** What a hand on the picture moves: a path in another scene has nothing to do with this one. */
  // Whoever sees all fields sees those of what is chosen, wherever that was done.
  useEffect(() => {
    if (!chosen) return;
    const isIt = (is: { of: string }) => is.of.split("/")[0] === chosen;
    setGroup((was) => (was && !isIt(was) ? { of: chosen, path: [] } : was));
  }, [chosen]);
  const picked = every.filter(({ scene }) => scene === inView);
  // biome-ignore lint/correctness/useExhaustiveDependencies: another one whenever these are
  const tries = useMemo(() => ({}), [outline, all, group]);
  /** Those that are still pinned of the ones that were pinned at once, around what is chosen now. */
  const isSet = setOf?.free === String(picked.map(({ id }) => id));
  const stillSet = (isSet ? (setOf?.ids ?? []) : []).filter(
    (id) => outline && byId(outline.placements, id)?.pinned,
  );
  const isOther = drawing !== undefined && picked[0]?.id !== drawing.placement;
  useEffect(() => {
    // Somebody chose something else, or went elsewhere.
    if (isOther) drawer.current?.finish();
  }, [isOther]);
  const seenPaths = picked.flatMap(({ id, moves }): [string, Path][] => {
    const path = moves && paths[id];
    const is = look.where[id];
    return path ? [[id, pathInWorld(is && "in" in is ? is.in : null, path)]] : [];
  });
  /** What is chosen of a path in any scene, and of one that is seen the point with handles. */
  const on = every.some(({ id }) => id === points?.placement) ? chosenOn(points, paths) : undefined;
  const seenOn = seenPaths.some(([id]) => id === on?.placement) ? on : undefined;
  const bent = seenOn?.one?.shape === "free" ? seenOn.one.id : undefined;
  // Once something else is chosen, or it is gone, nobody expects that a press still moves it.
  if (here && (here !== all || picked.length === 0)) setHere(undefined);
  const seenNow = moment(n);
  const [wide, high] = shapeOf(settings?.size);
  const below = useBelow(({ spot: point, aspect, isPlan }) => {
    const now = playing ? undefined : moment(n, isPlan ? plan.eye : undefined);
    return now && engine?.ask("view.pick", { ...now.ask, point, aspect });
  });
  const isNear = useValue(below.near) && !playing;
  const seenFrom = useMemo(() => look.camera && around(look.camera).eye, [look.camera]);
  const limits = useLimits(
    engine,
    inView,
    isFree ? free.at.eye : ((isNear || (aims && !playing)) && seenFrom) || undefined,
    (from) => moment(n, from),
    { sight: look.camera, aspect: wide / high },
  );
  // Then something else is there.
  // biome-ignore lint/correctness/useExhaustiveDependencies: these say so
  useEffect(() => void below.again(), [look, plan.eye, swapped]);
  const says = seenNow?.says;
  const inShot = seen.frames?.shots.find((one) => "shot" in look && one.shot === look.shot);
  const overTime = {
    scene: inView,
    t: playing ? undefined : "t" in look ? look.t : at,
    moment: seenNow,
    about: JSON.stringify([seenNow?.when, seenNow?.shot, layerId]),
    layer,
    film: film &&
      inShot && { id: film.id, first: inShot.first, last: inShot.first + inShot.frames - 1 },
    timeline: settings?.id,
    toFrame: goInFilm,
    toSeconds: (seconds: number) => go({ seconds }),
  };
  const skyOf = byId(outline?.scenes ?? [], shot && film ? (shot.scene ?? "") : sceneId);
  const asked = byHand && picked[0]?.id === byHand.args.placement ? byHand : undefined;
  const single = every.length === 1 && overTime.t !== undefined ? every[0] : undefined;
  const itsTime = { placement: single?.id, t: overTime.t, ...(shot && { shot: shot.id }) };
  const itsAngles = useWatch(
    single ? engine : undefined,
    "placement.turning",
    into("placement.turning", itsTime, layer),
  );
  // It is not asked any more when it can be turned by now.
  if (asked && itsAngles && "why" in itsAngles && itsAngles.why === null) setByHand(undefined);
  const hands = useHands({
    ...{ running, outline, look, size: settings?.size, playing, drawing, later, through, layer },
    ...{ looks, every, picked, paths, on, seenOn, bent, here, setHere, setPoints, itsAngles },
    ...{ changed, t: overTime.t, moment, atOnce, standStill, newTurn, startDrag },
    ...{ run, command, idle, refuse, choose, chooseAll, setByHand },
    enter: (placement) => acts("view.inside", { placement }),
  });
  const adds = useAdding({
    ...{ running, outline, film: settings, seen, look, eye, inView, time, plan, moment, atOnce },
    ...{ tracked: sound, chosen, panels, later, run, choose, chooseSound, chooseMarker, goInFilm },
    isOfScene: every.length > 0,
    // Who looked around in the film sees the same moment of it by the new camera.
    same: isFree && free.shot !== undefined && flicks(time.seconds) === free.t,
    came: (scene, camera, isSame) => {
      if (isSame && isFree) lookBack(free);
      if (isSame || filmId) return setPreview(camera);
      setFree(undefined);
      enterScene(scene, camera);
    },
  });
  /** The two pictures that say whether a cut is right, as long as somebody trims there. */
  const pair = (() => {
    if (!(later && two.on && counted && outline) || playing || !film) return undefined;
    if (two.held) return later.twoOf(two.held, counted, outline);
    return trims && later.twoAt(trims.cut, n, counted, outline);
  })();
  const seeks = useSeeking({
    ...{ running, outline, film: settings?.id, scene: inView, picked, act: acts },
    ...{ choose, chooseSound, chooseMarker },
    fits: planScene ? () => fitPlan({ what: "chosen" }) : undefined,
    goes: (film, moment) => {
      if (film === settings?.id) lookAt(THE_FILM);
      else chooseFilm(film);
      stop();
      if (moment !== undefined) setTime((old) => ({ ...old, moment }));
    },
  });
  const isPoint = on !== undefined;
  /** The moment of a scene that is seen alone, where a frame of the film could begin. */
  const rateNow = settings?.fps ?? [24, 1];
  const sceneNow = filmId
    ? undefined
    : startOf(nearestFrame(flicks(time.seconds), rateNow), rateNow);
  if (sceneId && picks?.scene === sceneId && picks.camera !== cameraId)
    setPicks({ ...picks, camera: cameraId });
  /** What is put into the film: what was chosen, or what is seen of a scene alone. */
  const source: Source | undefined =
    sceneId && picks?.scene !== sceneId
      ? { scene: sceneId, camera: cameraId }
      : picks && byId(outline?.scenes ?? [], picks.scene) && picks;
  const front = useKeys(second?.window, {
    ...{
      held,
      outline,
      film,
      plays,
      joint,
      sound,
      marker,
      isPoint,
      act: acts,
      trimmer,
      over: two.over,
    },
    frames: seen.frames,
    whole: ready && filmId !== undefined,
    callOff: () => {
      setTool(false);
      setHere(undefined);
      return tool || here !== undefined;
    },
    setPart:
      source && sceneNow !== undefined
        ? (end) => {
            const { scene, from, to } = end
              ? (later?.sourceWith(source, end, sceneNow) ?? source)
              : source;
            act("view.setPart", { scene, ...(end && { from, to }) });
          }
        : undefined,
    hasPart: picks !== undefined,
    putAtEnd: () => {
      const { scene, camera, from, to } = source ?? {};
      if (from === undefined || to === undefined)
        return refuse(later?.MORE ?? "Not here yet", true);
      act("shot.insert", { scene, camera, from, to });
    },
    chooseLess: () =>
      explained ? setExplained(undefined) : isPoint ? setPoints(undefined) : choose(""),
  });
  const silent = quietCamera(outline, inView);
  const quiet = silent?.entity;
  const seeCamera = (camera: string) => {
    // The film stays where it is, seen by another camera.
    if (filmId) {
      if (camera !== shot?.camera) stop();
      return setPreview(camera);
    }
    setFree(undefined);
    if (inView) enterScene(inView, camera);
  };
  const notYet = () => refused("badValue", "Not here yet");
  /** What the page does itself. The buttons call the same functions. */
  const app = {
    ...project.does,
    ...looks.does,
    ...plays.does,
    "project.open": () => files.current?.click(),
    "picture.add": async () => {
      const file = await chooseFile("picture");
      if (!file) return refused("badValue", "no picture was chosen");
      try {
        return await engine?.addPicture(file);
      } catch (error) {
        return refused("badValue", error instanceof Error ? error.message : String(error));
      }
    },
    "engine.restart": restart,
    "room.enter": ({ room }) => setRoom(room),
    "sound.add": adds.sound,
    "sound.listen": () =>
      typedFirst(() => settings && engine?.export({ film: settings.id, as: "listen" })),
    "view.choose": ({ id, more }) => {
      if (id.startsWith("au_")) return chooseSound(id);
      if (id.startsWith("mk_")) return chooseMarker(id);
      const { entity } = chosenIn(outline, id);
      if (id && !entity && !byId(outline?.shots ?? [], id)) return unknownId(id);
      if (elsewhere(id)) return refused("badValue", "it is in another film", "film.choose first");
      choose(id, more ?? false);
    },
    "view.chooseAt": chooseAt,
    "view.chooseIn": chooseIn,
    "point.choose": ({ point, more }) => {
      if (!point) return setPoints(undefined);
      const its = Object.entries(paths).find(([, { points }]) =>
        points.some((is) => is.id === point),
      );
      if (!its) return unknownId(point);
      setPoints((on) => choosing(on, { placement: its[0], points: [point] }, more ?? false));
    },
    "view.frame": ({ n }) => {
      const all = seen.frames;
      if (!all) return refused("badValue", "no film is seen now");
      if (n < 0 || n >= all.frames) return refused("outOfRange", `there is no frame ${n}`);
      go({ moment: startOf(n, all.fps) });
    },
    "view.time": ({ seconds }) =>
      filmId
        ? refused("badValue", "a film is seen now, and no scene", "view.frame goes to its frames")
        : go({ seconds }),
    "view.setPart": ({ scene, from, to }) => {
      const ends = { ...(from != null && { from }), ...(to != null && { to }) };
      setUnlike(undefined);
      setPicks({ scene, camera: cameraId, ...ends });
    },
    "view.scene": ({ id }) => {
      const there = byId<{ id: string }>(
        [...(outline?.films ?? []), ...(outline?.scenes ?? [])],
        id,
      );
      if (id && !there) return unknownId(id);
      chooseShow({ show: id, camera: "" });
    },
    "camera.decide": decide,
    "view.aim": ({ with: tool }) => setAims(tool ?? (aims ? undefined : "turn")),
    "film.choose": ({ id }) => (filmAt(id) < 0 ? unknownId(id) : chooseFilm(id)),
    "view.camera": ({ id }) => {
      if (id && !(outline && camerasIn(outline, inView).some((one) => one.id === id))) {
        return unknownId(id);
      }
      seeCamera(id || (shot?.camera ?? ""));
    },
    "view.look": ({ x, y, nearer: by, along, through }) =>
      lookAround((from, limits) => {
        const now = turned(from, x ?? 0, y ?? 0, undefined, limits);
        const near = nearer(now, by ?? 0, undefined, limits);
        const [right, down] = along ?? [0, 0];
        const to: Spot = [right / 100, down / 100];
        return along && look.camera
          ? slid(near, look.camera, [[0, 0], to], undefined, limits)
          : near;
      }, through ?? false),
    "view.fit": fitView,
    "view.inside": ({ placement: one, entity: of }) => {
      const placement = of ? undefined : byId(outline?.placements ?? [], one ?? picked[0]?.id);
      const entity = byId(outline?.entities ?? [], of ?? placement?.entity ?? rows.entity?.id);
      const scene = insideOf(entity);
      if (!entity || !scene) return refused("badValue", WHY.group);
      const from = { scene, name: entity.name, placement: placement?.id ?? entity.id };
      setTrip([...way, { ...from, show, free, time: inScene(time) }]);
      stop();
      lookAt({ show: scene, camera: "" });
      setTime(inScene);
      choose("");
    },
    "view.outside": ({ steps }) => {
      const to = way.at(-Math.max(1, steps ?? 1)) ?? way[0];
      if (!to) return refused("badValue", WHY.inside);
      stop();
      lookAt(to.show);
      setFree(to.free);
      setTime(to.time);
      setTrip(way.slice(0, way.indexOf(to)));
      choose(to.placement);
    },
    "view.back": () =>
      isFree ? lookBack(free) : refused("badValue", "nobody looked around in this scene"),
    "placement.hold": ({ entity }) =>
      byId(outline?.entities ?? [], entity) ? carry(entity) : unknownId(entity),
    "view.small": ({ what }) => beside(() => setSmall(what))(),
    "view.swap": () =>
      hasTwo
        ? setSwaps({ ...swaps, [room]: !swapped })
        : refused("badValue", "there is only one picture in this room"),
    "view.hide": beside(() => setFolded(!folded)),
    "plan.pan": planned(({ x, y }) => plan.change((is) => moved(is, x ?? 0, y ?? 0))),
    "plan.zoom": planned(({ across }) =>
      across >= LEAST && across <= MOST
        ? plan.change((is) => zoomed(is, shapeOf(settings?.size), across))
        : refused("outOfRange", `a plan is from ${LEAST} to ${MOST} meters wide`),
    ),
    "plan.fit": planned(fitPlan),
    "plan.turn": planned(({ tilt, turn }) =>
      (tilt ?? 0) < 0 || (tilt ?? 0) > LOWEST
        ? refused("outOfRange", `it can be seen from 0 to ${LOWEST} degrees beside straight down`)
        : plan.tilt(tilt ?? undefined, turn ?? undefined),
    ),
    "plan.cut": planned(({ height }) => plan.setCut(height ?? undefined)),
    "view.nextLens": ({ back }) => {
      const now = moment(atOnce());
      if (!now || !through) return refused("badValue", "nobody looks through a camera now");
      // Whoever presses it twice means the one after that, whatever is on the screen by then.
      const { lens: before, camera, until } = lensAsked.current;
      const isAsked = camera === through && performance.now() < until;
      const is = isAsked ? before : look.camera?.lens;
      const lens = is && later?.nextLens(is, back ? -1 : 1);
      if (!lens) return;
      const asked = { lens, camera: through, until: Number.POSITIVE_INFINITY };
      lensAsked.current = asked;
      standStill(now);
      const ids = { take: newId("tk"), layer: newId("ly") };
      const args = { camera: through, ...now.when, lens, ...ids };
      const said = run({ name: "camera.aim", args, seenShot: now.shot } as Command);
      // The picture that shows it comes a moment after the answer.
      said.then((is) => {
        asked.until = is ? performance.now() + 300 : 0;
      });
      return said;
    },
    "path.to": ({ point, nth, higher, aside }) => {
      if (point.some((x) => x < 0 || x > 1)) {
        return refused("outOfRange", '"point" goes from (0, 0) to (1, 1)');
      }
      if (nth && nth < 0) return refused("outOfRange", '"nth" is not below 0');
      const [width, height] = shapeOf(settings?.size);
      const at = { spot: point, aspect: width / height, isPlan: false };
      const how = { nth: nth ?? 0, higher: higher ?? 0, aside: aside ?? 0 };
      return drawer.current?.to(at, how);
    },
    "path.back": () => drawer.current?.back(),
    "path.finish": () => drawer.current?.finish(),
    "path.cancel": () => drawer.current?.cancel(),
    "window.second": ({ shows }) => showSecond(shows),
    "layout.resize": ({ edge, size }) => {
      const now = within({ ...sizes, [edge]: size });
      setSizes(now);
      remember(now);
    },
    "jobs.show": () => setJobs(!jobs),
    "part.fetch": async () => {
      const failed = [parts, panels].filter(({ value }) => value.state === "failed");
      try {
        await Promise.all((failed.length ? failed : [parts]).map((one) => one.get()));
      } catch (error) {
        return refused("badValue", error instanceof Error ? error.message : String(error));
      }
    },
    "problems.show": async ({ problem: at }) => showProblem(at ?? 0),
    ...seeks.does,
    ...two.does,
    "find.open": ({ text }) => {
      if (held.current) return;
      if (finding?.page === front.current && text == null) return setFinding(undefined);
      ask({ text: text ?? "" });
    },
    "help.show": ({ name }) => {
      const is = name == null ? undefined : about(name);
      if (name != null && !is) return refused("badValue", `there is no "${name}"`);
      setExplained(is?.name);
    },
    "history.more": () => setSteps(steps + 200),
    "view.full": async ({ on }) =>
      (await showFull(front.current, on ?? undefined))
        ? undefined
        : refused("badValue", "nothing that is filmed is on screen"),
    "project.saved": async () => {
      if ((store.saving.value?.state ?? "none") === "none") {
        return refused("badValue", "nothing is saved");
      }
      setUsed(used ? undefined : await store.used());
    },
    "view.tool": () => setTool(!tool),
    "trim.start": async ({ on = !trims }) => {
      trimmer.current?.finish();
      if (!on) return setTrims(undefined);
      if (!(ROOMS[room].panels as readonly Is[]).includes("timeline"))
        return refused("badValue", "There is no timeline in this room");
      // When it does not come, the line with "Try again" says why.
      const its = await panels.get().catch(() => undefined);
      if (!its) return false;
      const near = isJoined() ? joint : undefined;
      const at = seen.frames && its.beginAt(seen.frames, near, atOnce());
      if (!at) return refused("badValue", "This film has no shots yet");
      stop();
      setTool(false);
      setTrims(at.trims);
      goInFilm(at.shows);
    },
    "trim.go": (args) => trimmer.current?.["trim.go"](args),
    "trim.side": (args) => trimmer.current?.["trim.side"](args),
    "trim.by": (args) => trimmer.current?.["trim.by"](args),
    "trim.around": (args) => trimmer.current?.["trim.around"](args),
    "export.open": (args) => exporter.current?.["export.open"](args),
    "export.size": (args) => exporter.current?.["export.size"](args),
    "export.part": (args) => exporter.current?.["export.part"](args),
    "export.how": (args) => exporter.current?.["export.how"](args),
    "export.video": (args) => typedFirst(() => exporter.current?.["export.video"](args)),
    "export.pictures": (args) => typedFirst(() => exporter.current?.["export.pictures"](args)),
    "export.sound": (args) => typedFirst(() => exporter.current?.["export.sound"](args)),
    "export.look": (args) => typedFirst(() => exporter.current?.["export.look"](args)),
    "export.measure": (args) => typedFirst(() => exporter.current?.["export.measure"](args)),
    "export.stop": (args) => exporter.current?.["export.stop"](args),
    "defaults.show": (args) => panelOfDefaults.current?.["defaults.show"](args),
    "defaults.list": (args) => panelOfDefaults.current?.["defaults.list"](args),
    "defaults.set": (args) => panelOfDefaults.current?.["defaults.set"](args),
    "defaults.delete": (args) => panelOfDefaults.current?.["defaults.delete"](args),
    "defaults.reset": (args) => panelOfDefaults.current?.["defaults.reset"](args),
    "defaults.download": (args) => panelOfDefaults.current?.["defaults.download"](args),
    "defaults.open": (args) => panelOfDefaults.current?.["defaults.open"](args),
    "job.pause": (args) => running.current?.job("job.pause", args),
    "job.resume": (args) => running.current?.job("job.resume", args),
    "job.cancel": (args) => running.current?.job("job.cancel", args),
    "job.reorder": (args) => running.current?.job("job.reorder", args),
    "job.retry": (args) => running.current?.job("job.retry", args),
    "picture.open": (args) => photographer.current?.["picture.open"](args),
    "picture.save": (args) => typedFirst(() => photographer.current?.["picture.save"](args)),
    "calc.run": notYet,
  } satisfies Omit<App, `all.${string}`>;

  const rows = meant({ outline, chosen, scene: inView, film: settings });
  const scenes = outline?.scenes.length ?? 0;
  const isSo: Omit<Facts, "undo" | "redo" | "saved" | "again" | "exporting" | "job"> = {
    engine: ready,
    entity: rows.entity !== undefined,
    placement: rows.placement !== undefined,
    shot: rows.shot !== undefined,
    scene: inView !== undefined,
    film: settings !== undefined,
    chosen: rows.entity !== undefined || rows.shot !== undefined,
    joint: joint !== undefined && isJoined(),
    shape: rows.entity?.parts.some(({ kind }) => kind === "shape") === true,
    moves: rows.placement?.moves === true,
    group: insideOf(rows.entity) !== undefined,
    inside: way.length > 0,
    here: picked.length > 0 && says !== undefined,
    anyScene: scenes > 0,
    stage: inView !== undefined || (outline !== undefined && scenes === 0),
    sceneSeen: !filmId,
    filmSeen: filmId !== undefined,
    camera: outline !== undefined && camerasIn(outline, inView).length > 0,
    around: isFree,
    beside: hasTwo,
    small: room === "shoot",
    plan: planScene !== undefined,
    folder: picker() !== undefined,
    dragging,
    drawing: drawing !== undefined,
    asked: waits !== undefined,
    aimed: through !== undefined && look.camera !== null,
    trimming: trims !== undefined,
    list: listed,
    later: false,
  };
  /** What is so now. The last six change by themselves, and then nothing else is drawn again. */
  const allSo = (): Facts => {
    const { undo, redo } = engine?.history.value ?? { undo: false, redo: false };
    return {
      ...isSo,
      undo,
      redo,
      saved: (store.saving.value?.state ?? "none") !== "none",
      again: store.saving.value?.again?.folder !== undefined,
      exporting: list.value.some(({ kind, canCancel }) => kind === "export" && canCancel),
      job: list.value.some(({ state }) => state !== "done"),
    };
  };
  const [facts] = useState(() => new Value(allSo()));
  const follow = useSteady(() => {
    const [before, after] = [facts.value, allSo()];
    const words = Object.keys(after) as (keyof Facts)[];
    if (words.some((word) => after[word] !== before[word])) facts.value = after;
  });
  useLayoutEffect(follow);
  useEffect(() => {
    const stops = [engine?.history, store.saving, list].map((one) => one?.subscribe(follow));
    // Something can have changed since the page was drawn.
    follow();
    return () => {
      for (const stop of stops) stop?.();
    };
  }, [engine, store, list, follow]);
  const now: Here = {
    ...{ outline, chosen, scene: inView, shot, film: settings, paths, on },
    layers: layerNames(layers),
    layer: goesInto,
    // The page is not drawn again for these, so whoever asks gets the ones there are by then.
    get jobs() {
      return list.value;
    },
    get projects() {
      return store.projects.value ?? [];
    },
    sound,
    get sounds() {
      // Nobody asks for them where they are not seen.
      if (room !== "sound" || !settings) return undefined;
      const said = engine?.watch("film.sounds", { film: settings.id }).value;
      return said && "tracks" in said ? said : undefined;
    },
    marker,
    get markers() {
      if (!has("timeline") || !settings) return undefined;
      const said = engine?.watch("film.markers", { film: settings.id }).value;
      return said && "markers" in said ? said.markers : undefined;
    },
    now: {
      "film.choose": filmNow,
      "view.scene": filmId ?? sceneId ?? "",
      "view.camera": cameraId ?? previewed ?? shot?.camera ?? "",
      "view.quality": quality.name,
      "view.small": small,
      "room.enter": room,
    },
  };
  /** When this frame of the film on screen begins. */
  const inFilm = (n: number) => (film ? startOf(n, film.fps) : 0);
  /** The commands that need more than their name and what is given. */
  const own: { [N in Name]?: (args: Args[N]) => unknown } = {
    "camera.createFromView": adds.camera,
    "entity.groupFrom": async ({ placements = picked.map(({ id }) => id), name, ...more }) => {
      const names = outline?.entities.map(({ name }) => name) ?? [];
      const args = { placements, name: name ?? nextName("Group", names), ...more };
      const done = await command("entity.groupFrom", args);
      if (done) choose(more.placement);
      return done;
    },
    "film.create": ({ name, ...more }) => {
      const names = outline?.films.map(({ name }) => name) ?? [];
      return command("film.create", { name: name ?? nextFilm(names), ...more });
    },
    "history.undoThis": undoThis,
    "marker.add": adds.marker,
    "scene.insertTime": ({ scene, ...more }) => {
      const now = moment(atOnce());
      if (!now || more.t != null || more.T != null)
        return command("scene.insertTime", { scene, ...more });
      // It is the scene that is on screen by now.
      const shown = (now.shot && byId(outline?.shots ?? [], now.shot)?.scene) || scene;
      const args = { ...more, ...now.when, scene: shown };
      return run({ name: "scene.insertTime", args, seenShot: now.shot } as Command);
    },
    "scene.removeTime": async (args) => {
      const done = await command("scene.removeTime", args);
      // What is there now is something else.
      if (done && args.part) plays.does["play.setRange"]({ film: args.film ?? filmId ?? "" });
      return done;
    },
    "motion.drawPath": drawPath,
    "motion.setPointAt": placeHere,
    "placement.pin": async ({ placements = every.map(({ id }) => id) }) => {
      const done = await command("placement.pin", { placements });
      // Nothing can be done with it any more, so the hand is free for something else.
      const goes = (id: string) => placementsOf(outline, [id]).some((one) => is.has(one.id));
      const is = new Set(placements);
      if (done) chooseAll(all.filter((id) => !goes(id)));
      return done;
    },
    "placement.ungroup": async (args) => {
      const done = await command("placement.ungroup", args);
      if (done) hands.chooseNew(undefined);
      return done;
    },
    "placement.unpin": ({ placements }) => {
      const pinned = every.flatMap(({ id, pinned }) => (pinned ? [id] : []));
      return command("placement.unpin", { placements: placements ?? pinned });
    },
    "placement.pinOthers": pinOthers,
    "placement.align": ({ placements = picked.map(({ id }) => id), ...more }) =>
      command("placement.align", { placements, ...more }),
    "placement.distribute": ({ placements = picked.map(({ id }) => id), ...more }) =>
      command("placement.distribute", { placements, ...more }),
    "placement.duplicate": hands.duplicate,
    "placement.drop": ({ id, entity }) => adds.drop(id, byId(outline?.entities ?? [], entity)),
    "placement.setShow": ({ placements = every.map(({ id }) => id), picture, shadow }) =>
      command("placement.setShow", {
        placements,
        picture: picture ?? (shadow === undefined ? !every[0]?.shown : undefined),
        shadow,
      }),
    "placement.toGround": ({ placements = picked.map(({ id }) => id), ...more }) =>
      command("placement.toGround", { placements, ...more }),
    "scene.applySet": ({ scene, set, seed }) =>
      outline && later && adds.put(later.putIn(outline, scene, set as SetFile, seed)),
    "shot.add": adds.shot,
    "shot.insert": (args) => putIn("shot.insert", args),
    "shot.overwrite": (args) => putIn("shot.overwrite", args),
    "shot.replace": (args) => putIn("shot.replace", args),
    "shot.cutTo": ({ id, camera }) => adds.cut(atOnce(), camera, id),
    "shot.join": () => joint && command("shot.join", joint),
    "shot.roll": ({ by }) => joint && command("shot.roll", { ...joint, by }),
    "shot.rollTo": () => joint && command("shot.rollTo", { ...joint, t: inFilm(atOnce()) }),
    "shot.trimTo": async ({ side }) => {
      const n = atOnce();
      const is = seen.frames?.shots.find(({ first, frames }) => n >= first && n < first + frames);
      if (!is) return refused("badValue", "No film is seen now");
      const before = n - is.first;
      const starts = side === "start" || (side === "near" && before <= is.frames - before);
      const args = { film: filmId ?? "", t: inFilm(n), side: starts ? "start" : "end" } as const;
      const done = await command("shot.trimTo", args);
      // The same picture stays on screen, and what plays goes on from there.
      if (done && starts) go({ moment: inFilm(Math.max(atOnce() - before, 0)) });
      return done;
    },
    "shot.split": ({ id }) => adds.cut(atOnce(), undefined, id),
  };

  /**
   * Puts the part of a scene that is meant into the film, where the film is seen or where a part of
   * it was chosen. When both parts are chosen and are not as long, somebody is asked first.
   */
  async function putIn(name: Puts, given: Given) {
    setUnlike(undefined);
    const isSaid = ["from", "to", "t", "until"].some((end) => given[end] != null);
    if (isSaid || !settings || !later) return command(name, given);
    if (!source) return refused("badValue", "Look at a scene alone and choose a part of it first");
    const { fps, id: film } = settings;
    const range = plays.wants.current.part;
    const its = byId(outline?.shots ?? [], String(given.shot));
    const head = playing ? inFilm(atOnce()) : Math.min(time.moment, whole);
    const four = later.fourOf(source, sceneNow, {
      fps,
      head: startOf(nearestFrame(head, fps), fps),
      part: its ? { from: 0, to: startOf(nearestFrame(its.length, fps) - 1, fps) } : range,
    });
    if (!four) return refused("badValue", later.MORE);
    const both = later.unlike(four, fps);
    if (both && !given.fit) {
      setUnlike({ name, scene: both[0], film: both[1] });
      return false;
    }
    const { from = 0, to = 0, t = 0, until } = four;
    const { scene, camera } = source;
    const ends = its ? { from: four.from, to: four.to } : four;
    if (!(await command(name, { ...given, scene, camera, ...ends }))) return false;
    if (its) return;
    // The next one comes right behind it, and no more into the same part.
    const isLong = until === undefined || (both && given.fit === "scene");
    const frames = nearestFrame(t, fps) + Math.max(nearestFrame(Math.abs(to - from), fps), 1);
    go({ moment: isLong ? startOf(frames, fps) : until });
    if (range.from !== null || range.to !== null) running.current?.play("play.setRange", { film });
  }

  /** Shows the field in which one finds things, or in which one is asked. */
  function ask(first: Finding) {
    // When it cannot be read, there is nothing to choose from.
    store.list().catch(() => {});
    setFinding({ first, turn: performance.now(), page: front.current });
  }

  /** Runs a command. What is new is chosen from then on, and what is gone no more. */
  async function command(name: Name, args: Given) {
    const done = await run({ name, args } as Command);
    if (done && /^(shot\.(delete|join)|(audio|marker)\.delete.*)$/.test(name)) choose("");
    if (done && /^(entity\.create|shot\.(duplicate|insert|overwrite))$/.test(name))
      choose(String(args.id));
    if (done && name === "film.create") chooseFilm(String(args.id));
    return done;
  }

  /**
   * Everything that can be done is done here, whoever wants it: a button, a key or the finder.
   * Returns why nothing was done, when that is clear at once.
   */
  /** What was refused last, to take that back when it is done right. */
  const lastNo = useRef<{ name: Name; say: string }>(undefined);
  /** Something is made, and these wait for it. */
  const making = useRef<Parameters<Doing["act"]>[]>(undefined);
  const [made, setMade] = useState(0);
  const act: Doing["act"] = useSteady((name, given = {}, line) => {
    // As long as a way is drawn, this takes back its last place.
    if (name === "history.undo" && drawer.current) return void drawer.current.back();
    // It is open a moment before the page shows it.
    if ((opening.current || isOpening || isComing) && !OF_NONE.test(name)) {
      setPressed((all) => [...all, { name, given }]);
      return;
    }
    if (MAKES.test(name) && making.current) {
      // What was chosen is gone by then. And the name was the next one only for the first.
      if (name === "scene.removeTime") return;
      const then = name === "film.create" ? { ...given, name: undefined } : given;
      return void making.current.push([name, then, line]);
    }
    const trim = trimmer.current;
    if (/^play\./.test(name)) trim?.settle();
    else if (!/^(trim|view|find|help)\./.test(name)) trim?.finish();
    // Then another film is on screen, or none.
    if (/^(film|project|room|view\.scene)\b/.test(name)) trim?.leave();
    if (begins) {
      // It is about to play by itself, and the button still says "Play".
      if (name === "play.toggle") return;
      if (/^(trim\.start|play\.(stop|shuttle|seek|step|to))/.test(name)) {
        begin(false);
        // It can have been told to just now.
        plays.stopBefore();
      }
    }
    const no = why(name, facts.value, given);
    // What is on its way can be taken back too, and only the engine knows about that.
    if (no && !/^history\.(un|re)do$/.test(name)) return refused("badValue", no);
    // Until something is there, a second press waits.
    if (adds.putting && /^(placement\.drop|camera\.create|scene\.applySet)/.test(name)) return;
    const here = { ...now, shot: outline && film && shotAt(outline, film, atOnce()) };
    const its = panels.here;
    if (!its && !goesAlone(name, given, here)) {
      const one = JSON.stringify({ name, given });
      setEarly((all) =>
        all.some((is) => JSON.stringify(is) === one) ? all : [...all, { name, given }],
      );
      // When it does not come, the line with "Try again" says why.
      return void panels.get().catch(() => {});
    }
    const way = line ?? its?.wayOf(name, given) ?? { name };
    const steps = its ? its.stepsOf(way, here, given) : [];
    if (!steps) return void commands.current?.["all.choose"]({ name });
    if (steps.length > 0) return void ask({ text: "", way, given, step: steps[0] });
    const args = fill(name, { ...way.given, ...given }, here);
    const all = picked.map(({ id }) => id);
    if (name === "placement.delete" && !("placement" in given) && all.length > 1) {
      const { when } = moment(atOnce()) ?? {};
      const one = (placement: string) => ({ name, args: { placement, ...when } });
      const commands = all.map(one);
      return void run({ name: "batch", args: { name: "Take out of the scene", commands } });
    }
    const is = about(name);
    // A field can be empty. The engine looks at its commands, but nobody else looks at these.
    const bad = is?.kind === "app" && wrong(is, args);
    if (bad) return bad;
    const does = { ...app, ...commands.current, ...own }[name as keyof App];
    const end = (said: unknown) => {
      if (typeof said === "object" && said && "refused" in said) {
        // Whoever opens a project hears of it already.
        if (name.startsWith("project.")) return;
        const { say } = (said as Refused).refused;
        lastNo.current = { name, say };
        refuse(say, true);
        return;
      }
      // What was wrong before is right now, and nobody has to read of it any more.
      if (said !== false && lastNo.current?.name === name && trouble?.why === lastNo.current.say)
        rightAgain();
      if (said !== false && !/^(find|help)/.test(name)) {
        panels.whenHere(({ idOf, wayOf }) => did(idOf(line ?? wayOf(name, given))));
      }
    };
    const go = () => (does ? does(args as never) : command(name, args));
    // These would reach the engine before what the same press sends of a field.
    const waits =
      /^(history\.(undo|redo|goTo|undoThis)|project\.(download|new|openEarlier|openExample))$/.test(
        name,
      );
    const done = Promise.resolve(waits ? typedFirst(go) : go()).then(end, refuse);
    if (!MAKES.test(name)) return;
    making.current = [];
    // By the time of the next picture of the page all of it knows what is new.
    done.finally(() => setMade((n) => n + 1));
  });
  const makeNext = useEffectEvent(() => {
    const waiting = making.current ?? [];
    making.current = undefined;
    for (const one of waiting) act(...one);
  });
  useEffect(() => {
    if (made > 0) makeNext();
  }, [made]);
  const [doing] = useState<Doing>(() => ({ act, facts, panels }));
  const doEarly = useEffectEvent(() => {
    if (coming === "here") for (const { name, given } of early) act(name, given);
    if (early.length > 0) setEarly([]);
  });
  const doPressed = useEffectEvent(() => {
    for (const { name, given } of pressed) {
      const id = name === "view.choose" && "id" in given ? String(given.id) : "";
      const isThere = !id || chosenIn(outline, id).entity || byId(outline?.shots ?? [], id);
      // What belongs to the one before is gone, unless it is the same one in another place.
      const isOfOne = name !== "view.choose" && OF_ONE.test(JSON.stringify(given));
      if (isThere && (isSame.current || !isOfOne)) act(name, given);
    }
    if (pressed.length > 0) setPressed([]);
  });
  useEffect(() => {
    if (!isOpening && !isComing) doPressed();
  }, [isOpening, isComing]);
  // By now the panels are on the page.
  useEffect(() => {
    if (coming === "here" || coming === "failed") doEarly();
  }, [coming]);

  function goInFilm(n: number) {
    if (!settings) return;
    lookAt(THE_FILM);
    go({ moment: startOf(n, settings.fps) });
  }

  /** A panel that is in the second window is not here. */
  const has = (panel: Is) =>
    (ROOMS[room].panels as readonly Is[]).includes(panel) && second?.shows !== panel;
  const words = {
    starting: "Starting the engine…",
    ready: isOpening ? "Opening…" : outline?.name,
    failed: trouble?.why,
    reopening: "Opening again…",
  };
  const [left, right] = [
    has("library") || has("scene") || seeks.seeking !== undefined,
    has("values") || has("sounds") || has("markers") || has("grade"),
  ];
  const entity = chosenIn(outline, chosen).entity?.id;
  const beyond: What | undefined = small === "above" ? "above" : entity ? { entity } : undefined;
  /** What is beside what is filmed, unless that is the big one. */
  const other = hasPlan ? (inView ? "above" : undefined) : beyond;
  const [big, little] = swapped ? [other, "filmed" as const] : ["filmed" as const, other];
  /** A picture is nothing that somebody did, so nobody misses it when the engine has stopped. */
  const refuseToShow = (why: unknown) => running.current && refuse(why);
  const picture = { engine, shape: settings?.size, refuse: refuseToShow };
  // Only the big one has to be more than sharp.
  const simple = { ...quality.level, points: 1, pictures: 1 };
  const shared: Shared = {
    engine,
    refuse: refuseToShow,
    turn,
    outline,
    look,
    plan,
    below,
    lookAround,
    touch: hands.touch,
    press: hands.press,
    grab: hands.grab,
    box: (box, more, covered, eye) => {
      chooseIn({ box, more, covered }, eye).then((why) => why && refuse(why.refused.say));
    },
    size: settings?.size,
    handles: hands.arrows,
    spins: hands.spins,
    rings: later,
    met: hands.met,
    placing: here !== undefined,
    all: every.map(({ id }) => id),
    paths: seenPaths,
    points: seenOn?.points ?? [],
    open: bent,
    filming: shot?.camera ?? cameraId,
    quiet: silent?.id,
    turnSight,
    stripes,
    guides: guides.on && later && <later.Guides guides={guides} size={shapeOf(settings?.size)} />,
    aiming: aims && through && look.camera && later && !(here || drawing || carrying) && (
      <later.Aiming
        engine={engine}
        camera={through}
        sight={look.camera}
        tool={aims}
        hands={hands.aim}
        ground={() => limits.current.ground}
        run={run}
        end={() => setAims(undefined)}
      />
    ),
    Marks: later?.Marks,
  };
  const varies = (what: Partial<Vary>) => {
    const no = app["placement.vary"](what);
    understood(no);
    return !no;
  };
  const library = outline && (
    <Library {...{ engine, outline, quiet, chosen, carry }} disabled={adds.putting}>
      {later && <later.Vary vary={vary} change={varies} read={readAmount} />}
    </Library>
  );
  const whole = lengthOf(outline?.shots.filter(({ film }) => film === settings?.id) ?? []);
  /** What is put into the film begins there, unless a part of it was chosen. */
  const filmHead = ({ fps, startTimecode }: NonNullable<typeof settings>) => {
    const { from, to } = plays.part;
    if (from === null && to !== null) return undefined;
    const n = nearestFrame(from ?? Math.min(time.moment, whole), fps);
    return timecode(n, fps, startTimecode);
  };
  /** When its shots begin, and when the last one ends. */
  const cutsOf = (is: typeof seen.frames) =>
    is ? [...is.shots.map(({ first }) => first), is.frames].map((n) => startOf(n, is.fps)) : [];
  const flagsOf = (film: NonNullable<typeof settings>) => ({
    ...{ engine, film, chosen: marker, choose: chooseMarker },
    at: startOf(n, film.fps),
    cuts: cutsOf(seen.frames),
    snaps: snapping.moments,
    go: (t: number) => goInFilm(nearestFrame(t, film.fps)),
  });
  /** Stands where a panel comes. */
  const soon = coming !== "failed" && <p>Getting this part…</p>;
  const timeline = outline && (
    <Timeline
      outline={outline}
      film={settings?.id}
      chooseFilm={chooseFilm}
      seen={seen}
      look={look}
      seconds={time.seconds}
      until={until}
      whole={whole}
      shown={stretch}
      go={go}
      read={read}
      playing={playing}
      missed={plays.missed}
      silent={playing && counts === false}
      rate={plays.rate}
      part={plays.part}
      again={plays.loops}
      atOnce={() => ({ ...plays.wants.current, n: atOnce() })}
      disabled={!ready}
      gap={
        later && (
          <Safe part="More or less time" again={tries}>
            <later.Gap
              {...{ engine, outline, look, playing }}
              scene={sceneId}
              film={seen.film}
              frames={seen.frames}
              seconds={time.seconds}
              part={plays.part}
            >
              {!has("values") && outline && <Told outline={outline} left={leftOut} />}
            </later.Gap>
          </Safe>
        )
      }
      into={
        later &&
        outline &&
        settings &&
        source &&
        (filmId === undefined || picks) && (
          <Safe part="A part of a scene" again={tries}>
            <later.Into
              {...{ outline, source, unlike }}
              fps={settings.fps}
              now={sceneNow}
              at={sceneNow === undefined ? undefined : filmHead(settings)}
            />
          </Safe>
        )
      }
      strip={
        settings && (
          <Safe part="The shots" again={tries}>
            {later && seen.film?.id === settings.id && (
              <later.Flags {...flagsOf(settings)} whole={whole} />
            )}
            <Strip
              key={settings.id}
              engine={engine}
              outline={outline}
              film={settings}
              frames={counted}
              seen={seen}
              look={look}
              playing={playing}
              chosen={all}
              choose={choose}
              joint={joint}
              trims={trims !== undefined}
              two={two}
              chooseJoint={(joint) => {
                trimmer.current?.finish();
                chooseAll([]);
                setJoint(joint);
                if (!trims) return;
                setTrims({ cut: joint, side: "both" });
                // Who takes another cut wants to see it, as with the keys.
                const at = counted && later?.beginAt(counted, joint, n);
                if (at) goInFilm(at.shows);
              }}
              meets={() => (snapping.moments ? (now.markers ?? []).flatMap(({ at }) => at) : [])}
              tool={tool}
              cut={adds.cut}
              go={goInFilm}
              run={run}
              disabled={!ready}
            />
            {later && trims && seen.film?.id === settings.id && settledOne && (
              <later.Trimming
                key={`trims ${settings.id}`}
                ref={trimmer}
                {...{ engine, outline, n, trims, setTrims, read }}
                film={settings}
                frames={settledOne}
                setTried={(frames) => {
                  if (frames) two.changed();
                  setTried(frames && { film: settings.id, frames });
                }}
                plays={plays}
                go={goInFilm}
                drag={startDrag}
              />
            )}
          </Safe>
        )
      }
    >
      {settings && later && room === "sound" && (
        <Safe part="The sounds" again={tries}>
          <later.Lanes
            engine={engine}
            film={settings.id}
            whole={whole}
            chosen={sound}
            choose={chooseSound}
            run={run}
            at={
              seen.film?.id === settings.id && whole ? startOf(n, settings.fps) / whole : undefined
            }
          />
        </Safe>
      )}
      {settings && later && (seen.film?.id === settings.id || seen.scene) && (
        <Safe part="The rows" again={tries}>
          <later.Rows
            key={`${settings.id} ${seen.scene?.id ?? ""}`}
            engine={engine}
            outline={outline}
            film={settings}
            scene={seen.scene?.id}
            whole={whole}
            chosen={every}
            on={on}
            at={seen.film ? startOf(n, settings.fps) : flicks(time.seconds)}
            shown={stretch}
            run={run}
            cuts={cutsOf(seen.frames)}
            snaps={snapping.moments}
            marker={marker}
            chooseMarker={chooseMarker}
            {...{ unfolded, rooms }}
            choose={(placement, point, more) => {
              choose(placement, more);
              setPoints(point ? { placement, points: [point] } : undefined);
            }}
            chooseAll={(ids, more) =>
              chooseAll(more ? [...all, ...ids.filter((id) => !all.includes(id))] : ids)
            }
            go={(t) => {
              if (seen.film) goInFilm(nearestFrame(t, settings.fps));
              else go({ seconds: t / FLICKS_PER_SECOND });
            }}
          />
        </Safe>
      )}
      {settings && later ? (
        <Safe part="The film" again={tries}>
          <later.FilmSettings
            film={settings}
            shots={outline.shots}
            frames={counted}
            recount={recount}
            run={run}
            read={read}
          />
        </Safe>
      ) : (
        settings && soon
      )}
    </Timeline>
  );
  const finder = finding && later && (
    <Safe part="The search" again={tries}>
      <later.Find
        key={finding.turn}
        first={finding.first}
        close={() => setFinding(undefined)}
        here={now}
        {...{ engine, ...doing }}
      />
    </Safe>
  );
  const page = (
    <main data-state={state}>
      <Top
        title={words[state] ?? ""}
        outline={outline}
        room={room}
        store={store}
        used={used}
        files={files}
        projects={
          later ? (
            <Safe part="The list of projects" again={tries}>
              <later.Projects
                store={store}
                title={outline?.name}
                open={project.kept}
                close={project.close}
              />
            </Safe>
          ) : (
            <Do name="project.list">Projects</Do>
          )
        }
        jobs={
          <>
            {later ? (
              <Safe part="The jobs" again={tries}>
                <later.Jobs open={jobs} list={list} app={app} />
              </Safe>
            ) : (
              <Do name="jobs.show">Jobs</Do>
            )}
            <Getting part={parts}>Getting the part that reads pictures and writes videos…</Getting>
            <Getting part={panels}>{early.length > 0 && "Getting this part…"}</Getting>
          </>
        }
        open={(files) =>
          project.open(async (engine, lose) =>
            engine.open(await readFolder(files), lose, assetsOf(files)),
          )
        }
        can={isSo.folder}
        disabled={!ready}
        trouble={trouble?.refused ? undefined : trouble}
        end={
          later ? (
            <Safe part="The export" again={tries}>
              <later.Export
                ref={exporter}
                engine={engine}
                film={settings}
                shots={outline?.shots}
                chosen={all}
                frames={counted?.frames ?? 0}
                now={seen.film && seen.film.id === settings?.id ? seen.n : undefined}
                read={read}
                understood={understood}
                disabled={!ready}
              />{" "}
              <later.Photo
                ref={photographer}
                engine={engine}
                film={settings}
                frames={counted?.frames ?? 0}
                now={seen.film && seen.film.id === settings?.id ? seen.n : undefined}
                disabled={!ready}
              />
            </Safe>
          ) : (
            <>
              <Do name="export.open">Export</Do> <Do name="picture.open">Photo</Do>
            </>
          )
        }
      >
        <SecondButtons open={second !== undefined} />
        {!(later && has("values")) && <Undo />}
      </Top>
      <div className="middle">
        {left && (
          <aside style={{ width: `max(180px, min(${sizes.left}px, 100% - 572px))` }}>
            {outline && seeks.seeking && later && (
              <Safe part="What is looked for" again={tries}>
                <later.Things
                  {...{ engine, outline, act: acts }}
                  seeking={seeks.seeking}
                  type={seeks.type}
                  scene={inView}
                />
              </Safe>
            )}
            {has("library") && library}
            {outline && has("scene") && (
              <Safe part="The scene" again={tries}>
                <Scene
                  outline={outline}
                  scene={listedScene}
                  way={way}
                  quiet={quiet}
                  run={run}
                  all={all}
                  choose={chooseAll}
                  folded={closed}
                  fold={setClosed}
                  inShot={listedOnly}
                  looking={
                    listedOnly &&
                    shot &&
                    later && (
                      <Safe part="What is in the shot" again={tries}>
                        <later.InShot
                          engine={engine}
                          shot={shot}
                          busy={playing || dragging}
                          found={(seen) => setFound({ shot: shot.id, seen })}
                        />
                      </Safe>
                    )
                  }
                  sky={
                    later &&
                    skyOf && (
                      <Safe part="The sky" again={tries}>
                        <later.Sky {...{ engine, outline }} scene={skyOf} now={overTime} />
                      </Safe>
                    )
                  }
                  problems={
                    later && (
                      <Safe part="The list of problems" again={tries}>
                        <later.Problems
                          engine={engine}
                          open={problem}
                          close={() => setProblem(undefined)}
                        />
                      </Safe>
                    )
                  }
                >
                  {later ? (
                    <>
                      {inView && ready && (
                        <Safe part="The sets" again={tries}>
                          <later.SetPicker
                            outline={outline}
                            scene={inView}
                            refuse={refuse}
                            disabled={adds.putting}
                          />
                        </Safe>
                      )}
                      <Safe part="The history" again={tries}>
                        <later.History engine={engine} outline={outline} last={steps} />
                      </Safe>
                      <Safe part="What is in the scene" again={tries}>
                        <later.Inside
                          engine={engine}
                          outline={outline}
                          scene={inView}
                          within={group}
                          look={setGroup}
                        />
                      </Safe>
                    </>
                  ) : (
                    soon
                  )}
                </Scene>
              </Safe>
            )}
            {outline && has("cameras") && later && (
              <later.Cameras
                engine={engine}
                cameras={numbered(outline, camerasIn(outline, inView))}
                now={isFree ? undefined : (cameraId ?? previewed ?? shot?.camera ?? undefined)}
                filming={shot?.camera ?? undefined}
                when={
                  playing || dragging ? undefined : { t: "t" in look ? look.t : at, shot: shot?.id }
                }
                disabled={adds.putting}
                carry={adds.carryCamera}
              />
            )}
            {/* At the top they would take a second line now and then, and the picture gets smaller. */}
            <p>
              <a href="updates.html" target="_blank" rel="noreferrer">
                What is new
              </a>{" "}
              <a href="speed.html" target="_blank" rel="noreferrer">
                Measure the speed
              </a>
            </p>
          </aside>
        )}
        {left && <Edge of="left" sizes={sizes} change={setSizes} />}
        <div className="picture">
          <View
            seeing={
              outline && (
                <Seeing
                  {...{ outline, seen, shot, preview: previewed, free: isFree }}
                  number={shot ? numberOf(shot.id) : 0}
                />
              )
            }
            aims={aims !== undefined}
            isLess={!looks.hasOwn && isSlow === true}
            {...{
              quality,
              setQuality: looks.setQuality,
              allPaths,
              onion,
              engine,
              outline,
              seen,
              look,
            }}
            setOnion={(to) => looks.setOnion((is) => ({ ...is, ...to }))}
            guides={guides}
            guideChoices={
              later && (
                <Safe part="The guides" again={tries}>
                  <later.GuideChoices
                    {...guides}
                    change={(to) => looks.setGuides((is) => ({ ...is, ...to }))}
                  />
                </Safe>
              )
            }
            {...{ precise, snapping }}
            together={every.length > 1 ? asOne : undefined}
            asks={
              asked &&
              outline && (
                <p>
                  {placementName(outline, asked.args.placement)}: {asked.why}, so turning it does
                  not show.{" "}
                  <Do
                    name="placement.turnBy"
                    onClick={() => {
                      setByHand(undefined);
                      const { args, shot: seenShot } = asked;
                      run({ name: "placement.turnBy", args, seenShot });
                    }}
                  >
                    Turn it by hand from now on
                  </Do>{" "}
                  <Do name="placement.turnBy" onClick={() => setByHand(undefined)}>
                    Leave it
                  </Do>
                </p>
              )
            }
            setSnapping={(to) => looks.setSnapping((is) => ({ ...is, ...to }))}
            show={chooseShow}
            free={isFree}
            carrying={carrying}
            drawing={drawing && later && <later.Drawing beside={drawing.beside} />}
            hit={below.hit}
          >
            <Picture
              id="main"
              what={big}
              quality={quality.level}
              over={
                pair &&
                later && (
                  <later.TwoUp
                    {...{ ...picture, two: pair, over: two.over, most: two.most }}
                    quality={quality.level}
                  />
                )
              }
              {...shared}
            />
          </View>
          {has("small") && (
            <Small
              canvas={<Picture id="small" what={little} quality={simple} {...shared} />}
              what={small}
              choose={setSmall}
              swapped={swapped}
              folded={folded}
            >
              {small === "above" && later && <later.Tools plan={plan} read={readAmount} />}
            </Small>
          )}
        </div>
        {right && <Edge of="right" sizes={sizes} change={setSizes} />}
        {right && (
          <aside
            style={{
              width: `max(320px, min(${sizes.right}px, 100% - ${left ? sizes.left : 0}px - 252px))`,
            }}
          >
            {!later && soon}
            {outline && has("values") && film && shot && later && (
              <Safe part="The cut" again={tries}>
                <later.CutTo outline={outline} shot={shot} />
              </Safe>
            )}
            {has("plan") && later && (
              <Safe part="The plan" again={tries}>
                <later.Plan plan={plan} read={readAmount} swapped={swapped}>
                  <Picture id="plan" what={little} quality={simple} {...shared} />
                </later.Plan>
              </Safe>
            )}
            {outline && has("grade") && later && (
              <Safe part="The color" again={tries}>
                <later.Grade film={settings} run={run} drag={startDrag} />
              </Safe>
            )}
            {has("sounds") && later && (
              <Safe part="The sounds" again={tries}>
                <later.Sounds
                  {...{ engine, run, playing, stop }}
                  film={settings}
                  chosen={sound}
                  at={seen.film && startOf(n, seen.film.fps)}
                  added={adds.added}
                  jobs={list}
                />
              </Safe>
            )}
            {/* It has its own rooms, and where values are it is there as long as one is chosen. */}
            {(has("markers") || (has("values") && marker)) && later && (
              <Safe part="The markers" again={tries}>
                <later.Markers
                  {...{ engine, run }}
                  film={settings}
                  chosen={marker}
                  at={seen.film && startOf(n, seen.film.fps)}
                />
              </Safe>
            )}
            {outline && has("values") && later && (
              <Safe part="The values" again={tries} rest={<Undo />}>
                <later.Values
                  engine={engine}
                  outline={outline}
                  chosen={chosen}
                  where={where}
                  paths={paths}
                  on={on}
                  stripes={stripes}
                  layer={layer}
                  chooseLayer={setWanted}
                  less={less}
                  baked={baked}
                  gone={gone}
                  left={leftOut}
                  many={picked.length}
                  now={overTime}
                  drag={startDrag}
                  run={run}
                >
                  <Undo />{" "}
                  <Do name="view.choose" given={{ id: "" }} off={chosen ? undefined : "Nothing is"}>
                    Choose nothing (Esc)
                  </Do>{" "}
                  <Do name="motion.setPointAt" aria-pressed={here !== undefined}>
                    Be here at {says}
                  </Do>{" "}
                  <Do name="motion.drawPath" aria-pressed={drawing !== undefined}>
                    Go there
                  </Do>{" "}
                  {every.some(({ pinned }) => pinned) ? (
                    <Do name="placement.unpin">Pinned: let go</Do>
                  ) : (
                    <Do name="placement.pin">Pin this</Do>
                  )}{" "}
                  <Do name="placement.pinOthers" aria-pressed={stillSet.length > 0}>
                    Pin all others
                  </Do>{" "}
                  <later.Grouped outline={outline} chosen={rows} />
                  {drawing && (
                    <later.Places count={drawing.count} path={paths[drawing.placement]} />
                  )}
                  {group && (
                    <Safe part="The list of all fields" again={tries}>
                      <later.AllFields
                        key={JSON.stringify(group)}
                        engine={engine}
                        outline={outline}
                        within={group}
                        run={run}
                      />
                    </Safe>
                  )}
                </later.Values>
              </Safe>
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
              quality={quality.level}
              {...picture}
              refuse={(why) => {
                showSecond("none");
                refuse(`The second window cannot show the picture: ${why}`);
              }}
            />
          )}
          {second.shows === "timeline" && timeline}
          {second.shows === "library" && library}
          {finding?.page === second.window.document && finder}
        </SecondWindow>
      )}
      {waits && later && outline && <later.WhichShots {...{ outline, numberOf }} {...waits} />}
      <CardNotice engine={engine} quality={quality.name} least={usualQuality(false).name} />
      {trouble?.refused && (
        <p role="alert" key={trouble.why}>
          {trouble.why}{" "}
          {trouble.at && (
            <Do name="placement.unpin" given={{ placements: [trouble.at] }}>
              Let go
            </Do>
          )}
          {trouble.fix && (
            <details>
              <summary data-do="view.hide">How to fix</summary>
              {trouble.fix}
            </details>
          )}
        </p>
      )}
      <div className="last">
        {later ? (
          <Safe part="The defaults" again={tries}>
            <later.Defaults ref={panelOfDefaults} engine={engine} />
          </Safe>
        ) : (
          <Panel is="defaults" label="Defaults">
            <Do name="defaults.show">Defaults</Do>
          </Panel>
        )}
        {later ? (
          <Safe part="The list of all commands" again={tries}>
            <later.All
              ref={commands}
              open={listed}
              setOpen={setListed}
              engine={engine}
              tell={async (command) => {
                await opening.current;
                return tell(command);
              }}
              onScreen={onScreen}
              settled={async () => {
                await idle();
                await opening.current;
              }}
              off={(name, given) => why(name, facts.value, given)}
              app={app}
              here={{
                en: chosenIn(outline, chosen).entity?.id,
                pl: on?.placement ?? chosenIn(outline, chosen).placements[0]?.id,
                pt: on?.points[0],
                ly: goesInto,
                sc: inView,
                fi: settings?.id,
                sh: (byId(outline?.shots ?? [], chosen) ?? shot)?.id,
              }}
              ready={ready}
            />
          </Safe>
        ) : (
          <Panel is="all" label="All commands">
            <Do name="all.show">All commands</Do>
          </Panel>
        )}
      </div>
      {explained && later && (
        <Safe part="The help" again={tries}>
          <later.Help name={explained} facts={facts} close={() => setExplained(undefined)} />
        </Safe>
      )}
      {finding?.page === document && finder}
    </main>
  );
  return (
    <DoingContext value={doing}>
      <Unchanged value={rightAgain}>
        <CellsContext value={cells}>{page}</CellsContext>
      </Unchanged>
    </DoingContext>
  );
}
