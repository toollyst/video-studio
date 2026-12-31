import { allSent, useSame, useSteady } from "@kopfkino/ui";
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
import type { Hands } from "./aim/gesture.ts";
import type { Mine } from "./all/All.tsx";
import { type App, about, refused, unknownId, wrong } from "./all/app.ts";
import { BACK, WAITS } from "./bridge/card.ts";
import { type Drag, drag } from "./bridge/drag.ts";
import { chooseFile, Engine, NoCard } from "./bridge/engine.ts";
import { assetsOf, readFolder } from "./bridge/folder.ts";
import { newId } from "./bridge/id.ts";
import { JobList } from "./bridge/job-list.ts";
import type {
  Answers,
  Args,
  Baked,
  Command,
  Done,
  Eye,
  FilmLook,
  Held,
  InTheWay,
  Left,
  Less,
  Projects as Listed,
  Look,
  Name,
  Outline,
  Path,
  Played,
  PlayState,
  Point,
  Recount,
  Refused,
  Sight,
  Used,
  What,
} from "./bridge/messages.ts";
import { isReplaced, wasReloaded } from "./bridge/page.ts";
import { NO_PANELS, Part, Parts, UNFETCHED } from "./bridge/parts.ts";
import type { Past } from "./bridge/past.ts";
import { Store } from "./bridge/store.ts";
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
import { pack, zip } from "./bridge/zip.ts";
import { Do, type Doing, DoingContext } from "./Do.tsx";
import { defaults } from "./defaults/defaults.ts";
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
import { setShown, wasShown } from "./example/shown.ts";
import type { Finding } from "./find/Find.tsx";
import { did } from "./find/recent.ts";
import type { Within } from "./inside/Inside.tsx";
import { Getting } from "./jobs/Getting.tsx";
import { shortcut, takesText, UNSENT } from "./keys.ts";
import { Library } from "./library/Library.tsx";
import type { Carried, Vary } from "./move/carry.ts";
import { leading, together } from "./move/command.ts";
import type { Drawer, Drawn } from "./move/draw.ts";
import { pathInWorld, wayInside } from "./move/frame.ts";
import {
  hold,
  type Moment,
  type Moving,
  pathsOf,
  pull,
  type Touched,
  type Turn,
  touch,
} from "./move/hand.ts";
import { type Chosen, into, goesInto as intoOf, layerNames, layersIn } from "./move/layer.ts";
import { bending, choosing, chosenOn, heldOf, type OnPath } from "./move/path.ts";
import { meets, type Spot } from "./move/plane.ts";
import type { Spins } from "./move/rings.ts";
import type { Going, Met } from "./move/snap.ts";
import {
  byId,
  camerasIn,
  chosenIn,
  hasSize,
  nextName,
  numbered,
  placementName,
  placementsOf,
  quietCamera,
  shotAt,
  untitled,
} from "./names.ts";
import { Panel } from "./Panel.tsx";
import { placeOf } from "./place.ts";
import { LEAST, LOWEST, MOST, moved, zoomed } from "./plan/plan.ts";
import { usePlan } from "./plan/usePlan.ts";
import { type Panel as Is, ROOMS, type Room } from "./rooms.ts";
import { Safe } from "./Safe.tsx";
import { saveAs } from "./save-as.ts";
import { Scene } from "./scene/Scene.tsx";
import type { SetFile } from "./scene/SetPicker.tsx";
import type { Waits } from "./scene/WhichShots.tsx";
import { type Show, seen as see } from "./seen.ts";
import { remember, remembered, within } from "./sizes.ts";
import type { Joint } from "./timeline/Blocks.tsx";
import { ALL, faster, nextOf, partWith, shotStart } from "./timeline/play.ts";
import { lengthOf, Strip, whatIsSeen } from "./timeline/Strip.tsx";
import { type Time, Timeline } from "./timeline/Timeline.tsx";
import type { Exporter } from "./top/Export.tsx";
import { type Second, SecondButtons, SecondWindow } from "./top/SecondWindow.tsx";
import { Top, type Trouble } from "./top/Top.tsx";
import { useDefaults, useValue, useWatch, useWatchEach } from "./use.ts";
import { type Cells, CellsContext } from "./values/cells.ts";
import type { ReadTime } from "./values/TimeField.tsx";
import { Undo } from "./values/Undo.tsx";
import { type Around, around, beginning, eyeOf, nearer, standing, turned } from "./view/around.ts";
import { useBelow } from "./view/below.ts";
import { Canvas, shapeOf } from "./view/Canvas.tsx";
import { CardNotice } from "./view/CardNotice.tsx";
import { isFull, showFull } from "./view/full.ts";
import { GUIDES } from "./view/guiding.ts";
import { drawsOf } from "./view/levels.ts";
import { type Keys, Picture, type Pressed, type Presses, type Shared } from "./view/Picture.tsx";
import {
  asNow,
  changedQuality,
  chooseQuality,
  chosenQuality,
  usualQuality,
} from "./view/quality.ts";
import { Seeing } from "./view/Seeing.tsx";
import { Small, type SmallWhat } from "./view/Small.tsx";
import { View } from "./view/View.tsx";

const NOTHING: Look = { leftOut: [], overlays: [], camera: null, where: {} };

const BEGINNING: Time = { moment: 0, seconds: 0 };

/** Whichever film is chosen. Only one place knows which one that is. */
const THE_FILM: Show = { show: "", camera: "" };

type Call = Args["batch"]["commands"][number];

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

/** Not every browser can write to a folder. */
type Picker = (how: { mode: "readwrite" }) => Promise<FileSystemDirectoryHandle>;
const picker = () => (window as { showDirectoryPicker?: Picker }).showDirectoryPicker;

type Asked = (how: { mode: "readwrite" }) => Promise<PermissionState>;
/** Whether the page may write there. The browser asks the visitor, when it has to. */
async function mayWrite(folder: FileSystemDirectoryHandle): Promise<boolean> {
  const asks = folder as { queryPermission?: Asked; requestPermission?: Asked };
  const how = { mode: "readwrite" } as const;
  if (((await asks.queryPermission?.(how)) ?? "granted") === "granted") return true;
  return (await asks.requestPermission?.(how).catch(() => "denied")) === "granted";
}

const QUESTIONS: Record<InTheWay, string> = {
  unsaved: "What you did here is not saved, and opening this project loses it. Open it?",
};

/**
 * Why the panels did not come, whatever the browser says about it. A new version of the page has
 * other files, and some browsers do not ask for a file again that did not come once.
 */
const RELOAD = "; if it still does not come, save and reload the page";

/** The panels that come after the first picture. */
async function fetchPanels() {
  try {
    return await import("./later.ts");
  } catch (error) {
    if (!(await isReplaced())) throw error;
    throw new Error("There is a newer version of this page");
  }
}

/** The film that comes with the program. It is only loaded when somebody is to see it. */
async function example() {
  try {
    return await (await import("./example/example.ts")).example();
  } catch (error) {
    const why = error instanceof Error ? error.message : String(error);
    throw new Error(`The example could not be loaded: ${why}`);
  }
}

/** An engine that stops again so soon is not started again by itself, in milliseconds. */
const SOON = 10_000;
/** Nothing meets anything. Always the same, so that nothing is drawn anew for it. */
const NO_MET: Met = [];
const NONE_SEEN: ReadonlySet<string> = new Set();
/** What was on its way when the engine stopped can be in the project or not. */
const MISSING = "The picture stopped for a moment. The last thing you did may be missing";

/**
 * The whole editor: what is chosen, the time, the room and what is looked at. Everything else
 * that is on the page is an answer of the engine, or belongs to one panel alone.
 */
export function Editor() {
  /** The ids of what is chosen. The panels are about the first one. */
  const [all, setAll] = useState<string[]>([]);
  const [chosen = ""] = all;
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
  const [joint, setJoint] = useState<Joint>();
  /** The sound of the film that is chosen when nothing else is. */
  const [sound, setSound] = useState("");
  /** How long the one that was added last is silent at its beginning. */
  const [added, setAdded] = useState<{ sound: string; silence: number }>();
  /** Whether a press on the strip cuts there. */
  const [tool, setTool] = useState(false);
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
  const [ownQuality, setOwnQuality] = useState(chosenQuality);
  const [allPaths, setAllPaths] = useState(false);
  const [onion, setOnion] = useState(() => ({ on: false, ...defaults.value.editor.ghosts }));
  const [guides, setGuides] = useState(GUIDES);
  /** Whether there are arrows for all three axes at what is chosen. */
  const [precise, setPrecise] = useState(false);
  /** Which part of the timeline was asked for last. */
  const [stretch, setStretch] = useState<Args["view.setTimeline"]>();
  /** Whether there are stripes in the picture where all is white. */
  const [stripes, setStripes] = useState(false);
  /** What was made once more last, and of what. */
  const copied = useRef<{ from: string[]; made: string[] } | undefined>(undefined);
  /** What is being made once more right now. */
  const copying = useRef(Promise.resolve<string[] | undefined>(undefined));
  /** Whether several are turned and sized around their middle. */
  const [asOne, setAsOne] = useState(true);
  /** What was turned by hand and looks somewhere instead, and why that did not show. */
  const [byHand, setByHand] = useState<{
    why: string;
    args: Args["placement.turnBy"];
    shot: string | undefined;
  }>();
  const [snapping, setSnapping] = useState(() => ({ on: false, ...defaults.value.editor.snap }));
  /** Whether only what the shot shows is listed, and what was found of that. */
  const [onlyInShot, setOnlyInShot] = useState(false);
  const [found, setFound] = useState<{ shot: string; seen: ReadonlySet<string> }>();
  /** What meets what while a hand moves something. */
  const [met, setMet] = useState(NO_MET);
  const [second, setSecond] = useState<Second>();
  const [playing, setPlaying] = useState(false);
  /** Whether the film that was just opened has to play as soon as it is on screen, or is told to. */
  const [begins, setBegins] = useState<false | "soon" | "told">(false);
  /** How many frames were left out since it began to play. */
  const [missed, setMissed] = useState(0);
  /** How many times as fast it plays, and what comes again and again. */
  const [rates, setRates] = useState(0);
  const [part, setPart] = useState(ALL);
  const [loops, setLoops] = useState(false);
  /** The same as somebody wants it, before the engine has said so. */
  const wants = useRef({ rate: 0, part: ALL, asks: 0 });
  /** Where somebody went who goes on from there before that is drawn. */
  const went = useRef<number>(undefined);
  /** Whether K is held down, and whether J or L goes slowly meanwhile. */
  const slowly = useRef({ k: false, goes: false });
  /** The lens that was asked for last, for which camera, and until when the screen may not know. */
  const lensAsked = useRef({ lens: 0, camera: "", until: 0 });
  /** How often somebody went elsewhere while it plays, and the engine does not know it yet. */
  const going = useRef(0);
  /** Whether the engine stopped before it said what became of the last thing that was done. */
  const dropped = useRef(false);
  /** The frame that was on screen last while it plays. What is on the page can be older. */
  const heard = useRef(0);

  const [state, setState] = useState<"starting" | "ready" | "failed" | "reopening">("starting");
  const [turn, setTurn] = useState(0);
  const [trouble, setTrouble] = useState<Trouble>();
  /** The camera through which somebody only looks at the film, which is taken with another one. */
  const [preview, setPreview] = useState("");
  /** What a hand does with the camera that is on screen, when that is what it moves. */
  const [aims, setAims] = useState<Tool>();
  /** What waits until somebody says which shots change with their camera. */
  const [waits, setWaits] = useState<Waits>();
  /** The cameras that change for all of their shots, until another one is on screen. */
  const forAll = useRef<string[]>([]);
  /** The command that a hand is about, as it would be when the hand lets go. */
  const inHand = useRef<Command>(undefined);
  const [sizes, setSizes] = useState(remembered);
  const [jobs, setJobs] = useState(false);
  /** Whether the projects of this browser are shown. */
  const [kept, setKept] = useState(false);
  const [used, setUsed] = useState<Used>();
  const exporter = useRef<Exporter>(null);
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
  /** Something is on its way into a scene. Until it is there, a second press waits. */
  const [putting, setPutting] = useState(false);
  /** What is looked for, since when, and in which window. */
  const [finding, setFinding] = useState<{ first: Finding; turn: number; page: Document }>();
  /** The window in which something was pressed last. What is typed next goes there. */
  const front = useRef(document);
  const [explained, setExplained] = useState<Name>();
  /** Whether the list of all commands is open, and what it does. */
  const [listed, setListed] = useState(false);
  const commands = useRef<Pick<App, Mine>>(null);
  const [dragging, setDragging] = useState(false);
  /** What the projects are called that were open since the page was. */
  const names = useRef<string[]>([]);
  const [engine, setEngine] = useState<Engine>();
  /** Whether a sound device counts the time of a film that plays. */
  const counts = useValue(engine?.device.counts);
  /** The engine that runs now. A stopped one is still shown, but has nothing to say any more. */
  const running = useRef<Engine>(undefined);
  const [store] = useState(() => new Store());
  /** What was asked of any engine and takes long. */
  const [list] = useState(() => new JobList(saveAs));
  /** What every engine only gets when it needs it. */
  const [parts] = useState(() => new Parts());
  const [panels] = useState(() => new Part(fetchPanels, NO_PANELS, RELOAD));
  const coming = useValue(panels)?.state;
  const later = panels.here;
  /** Whether there was a picture yet, or none could be drawn. */
  const [drawn, setDrawn] = useState(false);
  /** What was pressed before its panel was here, once each. */
  const [early, setEarly] = useState<{ name: Name; given: Given }[]>([]);
  const past = useRef<Past>(undefined);
  /** When the engine was last started again by itself. */
  const again = useRef(Number.NEGATIVE_INFINITY);
  /** How often in a row the graphics card was gone, and since when it is there. */
  const card = useRef({ gone: 0, since: Number.POSITIVE_INFINITY });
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
  const [vary, setVary] = useState<Vary>({ turn: 0, size: 0 });
  /** What is typed in one field right after the other one must not bring back what was there. */
  const differs = (what: Partial<Vary>) => setVary((old) => ({ ...old, ...what }));
  /** Until everything is done that hands began. */
  const turns = useRef(Promise.resolve());
  /** Until the last sound that was chosen has its place. */
  const adding = useRef(Promise.resolve());

  const outline = useWatch(engine, "project.outline");
  // Without a real card only little of it still moves.
  const isSlow = useWatch(engine, "engine.card")?.software;
  useDefaults();
  const hasOwn = asNow(ownQuality);
  const quality = hasOwn ?? usualQuality(!isSlow);
  const setQuality = (to: Args["view.quality"]) => {
    const is = changedQuality(quality, to);
    if (typeof is === "string") return refused("outOfRange", is);
    chooseQuality(is);
    setOwnQuality(is);
  };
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
  const films = outline?.films.map(({ id }) => ({ film: id })) ?? [];
  const frames = useWatchEach(engine, "film.frames", films);
  const hasFrames = (at: number) => {
    const count = frames[at];
    return count !== undefined && "frames" in count && count.frames > 0;
  };
  const filmAt = (id: string) => outline?.films.findIndex((one) => one.id === id) ?? -1;
  // Also a film without any shot has a format, and shots that are all off.
  const format = Math.max(0, filmAt(filmChosen));
  const [settings, settled] = [outline?.films[format], frames[format]];
  const counted = settled && "shots" in settled ? settled : undefined;
  const filmNow = settings?.id ?? "";
  if (outline && filmNow !== filmChosen) setFilmChosen(filmNow);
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

  function start() {
    let gone = false;
    let later: ReturnType<typeof setTimeout> | undefined;
    const next = () => setTurn((turn) => turn + 1);
    /** Asks for the card again. Gives what to say meanwhile, when that takes a while. */
    const reopen = (why: string): string => {
      if (performance.now() - card.current.since > BACK) card.current.gone = 0;
      card.current.since = Number.POSITIVE_INFINITY;
      const wait = WAITS[Math.min(card.current.gone++, WAITS.length - 1)] ?? 0;
      later = setTimeout(next, wait);
      if (wait === 0) return "";
      const help = "Reloading the page with the browser's button may help";
      return `${why}. Trying again in ${wait / 1000} s. ${help}`;
    };
    const fail = (why: string, broke = false, isCard = false) => {
      if (gone) return;
      gone = true;
      running.current = undefined;
      held.current = undefined;
      drawer.current = undefined;
      setDrawing(undefined);
      setPlaying(false);
      setBegins(false);
      const reopens = isCard || (broke && performance.now() - again.current > SOON);
      setState(reopens ? "reopening" : "failed");
      if (!reopens) return setTrouble({ why, restart: true });
      again.current = performance.now();
      const waits = isCard ? reopen(why) : "";
      setTrouble(waits ? { why: waits, restart: true } : undefined);
      if (!isCard) next();
    };
    /** Gets the newer version of this page when there is one, as long as nothing was done here. */
    const renews = async () => {
      if (gone || turn > 0 || wasReloaded() || !(await isReplaced())) return false;
      location.reload();
      return true;
    };
    (async () => {
      const started = await Engine.start(store, defaults.value, list, parts);
      if (store.isGone && (await renews())) return;
      if (gone) return started.close();
      running.current = started;
      started.onlost = (why) => fail(why, true);
      let why = await started.openLast(past.current);
      past.current = started.past;
      if (turn === 0 && started.fresh && !wasShown()) {
        why = await showExample(started).catch(({ message }: Error) => message);
        if (gone) return;
      }
      // It counts from here, however long it took.
      if (state === "reopening") again.current = performance.now();
      card.current.since = performance.now();
      setEngine(started);
      if (dropped.current) why ||= MISSING;
      dropped.current = false;
      setTrouble(why ? { why, restart: false } : undefined);
      setState("ready");
    })().catch(async (error: Error) => {
      // Whoever has no card at all hears it at once.
      const isCard = error instanceof NoCard && past.current !== undefined;
      if (!isCard && (await renews())) return;
      const newer = !isCard && (await isReplaced());
      const help = newer ? ". There is a newer version of this page, reload it" : "";
      fail(error.message + help, false, isCard);
    });
    return () => {
      gone = true;
      clearTimeout(later);
      running.current?.close();
      running.current = undefined;
    };
  }

  /** Whoever is here for the first time sees a film at once. Gives why not. */
  async function showExample(started: Engine): Promise<string> {
    const { files, assets } = await example();
    // Nothing was done to the empty project yet, so nothing is in the way.
    if (typeof (await started.open(files, false, assets, true)) === "string") return "";
    if (started.keeps) setShown();
    setBegins("soon");
    return "";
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
    if (preview && !previewed && (playing || !filmId || shot)) setPreview("");
  }, [preview, previewed, playing, filmId, shot]);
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
  if (aims && (isFree || !(through || look === NOTHING))) setAims(undefined);
  const ends = useWatch(sceneId ? engine : undefined, "scene.end", { scene: sceneId });
  const until = ends && "t" in ends ? ends.t : 0;
  const inView = sceneId ?? (shot ? (shot.scene ?? undefined) : outline?.scenes[0]?.id);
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
    const draw = async () => {
      if (filmId) {
        const { n, t } = head();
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
    const fail = (error: Error) => {
      if (running.current === engine) setTrouble({ why: error.message, restart: true });
    };
    draw()
      .then((seen) => seen && setLook((old) => same(old, seen)), fail)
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
  // Once, when nobody waits for a picture any more, nor for a film that begins to play by itself.
  const isBusy = !drawn || begins || (playing && n === 0);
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

  const hear = useEffectEvent((now: PlayState & Partial<Played>) => {
    // As long as nothing plays, the time is what somebody made it.
    if ((playing || now.playing) && now.film === filmId && rate && going.current === 0) {
      heard.current = now.at;
      setTime((old) => ({ ...old, moment: startOf(now.at, rate) }));
    }
    setPlaying(now.playing);
    setMissed(now.missed);
    const { rate: rates, from, to } = now;
    setRates(rates);
    setLoops(now.again);
    setPart((old) => (old.from === from && old.to === to ? old : { from, to }));
    if (wants.current.asks === 0) Object.assign(wants.current, { rate: rates, part: { from, to } });
    if (now.look) setLook(now.look);
    if (now.why) setTrouble({ why: now.why, restart: true });
  });
  useEffect(() => {
    if (engine) engine.onplay = (now) => hear(now);
  }, [engine]);

  // After the two above: the picture has to be at the beginning, and somebody has to hear it play.
  useEffect(() => {
    if (begins !== "soon" || !ready || !engine || !filmId || !rate || waiting || playing) return;
    const play = () => {
      if (document.hidden) return;
      setBegins("told");
      const end = () => setBegins((now) => now !== "told" && now);
      // When this fails the engine is gone, and says so itself.
      engine.play("play.toggle", { film: filmId }).then(end, end);
    };
    play();
    document.addEventListener("visibilitychange", play);
    return () => document.removeEventListener("visibilitychange", play);
  }, [begins, ready, engine, filmId, rate, waiting, playing]);

  const refuse = useCallback((error: unknown, refused = false, fix?: string, at?: string) => {
    // When the engine stopped, the page says so already.
    if (!running.current) {
      dropped.current = true;
      return;
    }
    const why = error instanceof Error ? error.message : String(error);
    // The line with "Try again" says this one, whatever needed the part.
    if (why.startsWith(UNFETCHED) || why.startsWith(NO_PANELS)) return;
    setTrouble({ why, restart: false, refused, fix, at });
  }, []);

  /** What was typed for something, or nothing. Then the page says why. */
  const understood = useCallback(
    <Said extends object>(said: Said | Refused | undefined): Said | undefined => {
      const no = said && "refused" in said ? said.refused : undefined;
      if (no) refuse(no.say, true, no.fix);
      else setTrouble((old) => (old?.refused ? undefined : old));
      return said && "refused" in said ? undefined : (said as Said | undefined);
    },
    [refuse],
  );
  const read: ReadTime = useCallback(
    async (args) => understood(await running.current?.ask("time.read", args)),
    [understood],
  );

  /** What is not looked at does not play. */
  function stop() {
    wants.current.rate = 0;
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
    setFree(undefined);
    setShow(to);
  }

  /** As long as there is nothing to see in the film, the scene that is on screen stays. */
  function chooseFilm(id: string) {
    stop();
    setFilmChosen(id);
    if (hasFrames(filmAt(id))) lookAt(THE_FILM);
    else if (filmId && inView) enterScene(inView, shot?.camera ?? "");
  }

  /** Shows what somebody chose: a film, or a scene through one of its cameras. */
  function chooseShow(to: Show) {
    if (filmAt(to.show) >= 0) return chooseFilm(to.show);
    stop();
    lookAt(to);
  }

  /** It is in a scene what the time on screen is there, also when that is one of a film. */
  const inScene = (time: Time): Time =>
    "t" in look ? { ...time, seconds: look.t / FLICKS_PER_SECOND } : time;

  function enterScene(scene: string, camera: string) {
    stop();
    setShow({ show: scene, camera });
    setTime(inScene);
  }

  function lookAround(change: (from: Around) => Around) {
    if (!inView || !(isFree || look.camera)) return refused("badValue", "no scene is seen");
    if (!isFree) enterScene(inView, "");
    setFree((old) => {
      const from = old?.scene === inView ? old : undefined;
      const at = from?.at ?? around(look.camera ?? beginning());
      const seenShot = "shot" in look ? look.shot : undefined;
      const before = from?.before ?? { show, time: inScene(time) };
      const t = from ? from.t : flicks(inScene(time).seconds);
      return { scene: inView, at: change(at), before, shot: from ? from.shot : seenShot, t };
    });
  }

  /** This never chooses a film. As long as there is nothing to see in it, the scene stays. */
  function lookBack({ scene, before, shot }: Free) {
    const camera = byId(outline?.shots ?? [], shot)?.camera ?? "";
    setFree(undefined);
    setShow(shot && !hasFrames(format) ? { show: scene, camera } : before.show);
    setTime(before.time);
  }

  /** Opens another project. Nothing that was done is lost before somebody said so. */
  async function open(how: (engine: Engine, lose: boolean) => Promise<Outline | InTheWay>) {
    setTrouble(undefined);
    stop();
    const engine = running.current;
    try {
      if (!engine) return;
      // What was typed right before still belongs to the one that is open.
      await typedFirst(() => {});
      // It can stop meanwhile, and then this was not done.
      if (!running.current) return void refuse(MISSING);
      let opened = await how(running.current, false);
      if (typeof opened === "string") {
        if (!window.confirm(QUESTIONS[opened])) return;
        opened = await how(running.current, true);
      }
      if (typeof opened === "string") return;
      names.current.push(opened.name);
      setRecount(undefined);
      setProblem(undefined);
      // The first one, also when this is the same project once more.
      setFilmChosen("");
      lookAt(THE_FILM);
      setTime(BEGINNING);
      setBegins(false);
      return opened;
    } catch (error) {
      refuse(running.current === engine ? error : MISSING);
    }
  }

  async function startNew(commands: string, given: unknown) {
    const make = async (engine: Engine) => {
      // Those in the browser count too. When nobody can read them, or it takes long, they do not.
      const read = engine.keeps ? store.list().catch(() => []) : [];
      const soon = new Promise<[]>((resolve) => setTimeout(() => resolve([]), 1000));
      const kept = (await Promise.race([read, soon])).map(({ name }) => name);
      return engine.create(commands, untitled([...names.current, ...kept]), given);
    };
    return open(async (engine, lose) => engine.open(await make(engine), lose));
  }

  async function openExample() {
    const opened = await open(async (engine, lose) => {
      const { files, assets } = await example();
      return engine.open(files, lose, assets, true);
    });
    if (opened) setBegins("soon");
    return opened;
  }

  /** Opens one that is kept in this browser, or says why not. */
  async function openEarlier(id: string) {
    let no = refused("badValue", "no project was opened");
    const ask = async (lose: boolean) => {
      try {
        const said = await running.current?.openEarlier(id, lose);
        if (said) return said;
        no = unknownId(id);
      } catch (error) {
        no = refused("badValue", (error as Error).message);
      }
      throw new Error(no.refused.say);
    };
    // The one that is open stays as it is, also what is looked at and whether it plays.
    const first = ask(false);
    if ((await first.catch(() => {})) === "here") return;
    const opened = await open(
      (_, lose) => (lose ? ask(true) : first) as Promise<Outline | InTheWay>,
    );
    // Now more can be known about it.
    if (kept) store.list().catch(() => {});
    return opened ? undefined : no;
  }

  function saveZip(parts: BlobPart[], name: string, left: string[]) {
    saveAs(new Blob(parts, { type: "application/zip" }), `${name}.zip`);
    if (left.length > 0) refuse(`Not everything is in the zip. ${left.join(". ")}`);
  }

  async function download() {
    try {
      const engine = running.current;
      const files = await engine?.files();
      if (!engine || !files) return;
      const { parts, left } = await pack(files, await store.assets());
      saveZip(parts, outline?.name || "project", left);
      if (left.length === 0) await engine.exported();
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

  /** The folder of the last visit. The browser asks first, and only right after a press. */
  async function reopenFolder() {
    const { name, folder } = store.saving.value?.again ?? {};
    if (!folder) return refused("badValue", WHY.again, "use project.openFolder");
    if (!(await mayWrite(folder))) {
      const no = refused("badValue", `the browser does not let this page into the folder ${name}`);
      refuse(no.refused.say);
      return no;
    }
    return opened(open((engine, lose) => engine.openToSave(folder, lose, true)));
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
    const isOne = isTurn || name === "placement.setParent" || name === "placement.delete";
    const isSome =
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
        if (name === "placement.duplicate" || name === "drag.commit")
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
  async function placeCamera(
    { id, newEntity }: Pick<Args["camera.createFromView"], "id" | "newEntity">,
    from: Eye = eye ?? look.camera ?? beginning(),
  ) {
    if (!outline) return;
    const scene = inView ?? newId("sc");
    const names = outline.entities.map(({ name }) => name);
    const view = eyeOf(from);
    const length = Math.round(defaults.value.editor.shots.first * FLICKS_PER_SECOND);
    // Who looked around in the film sees the same moment of it by the new camera.
    const isSame = isFree && free.shot !== undefined && flicks(time.seconds) === free.t;
    const args = { id, newEntity, scene, name: nextName("Camera", names), view };
    const commands: Call[] = [{ name: "camera.createFromView", args }];
    if (outline.shots.length === 0) {
      const film = settings?.id ?? newId("fi");
      const create: Call = { name: "film.create", args: { id: film, name: "Film" } };
      if (outline.films.length === 0) commands.push(create);
      const shot = { id: newId("sh"), film, scene, camera: id, length };
      commands.push({ name: "shot.add", args: shot });
    }
    return put(intoScene("Place a camera", scene, commands), () => {
      if (isSame) lookBack(free);
      if (isSame || filmId) return setPreview(id);
      setFree(undefined);
      enterScene(scene, id);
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
      placeCamera(ids, standing(eye ?? look.camera ?? beginning(), at));
    });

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
    // A hand can take hold of the next thing before a key lets go of the last one.
    held.current?.commit();
    const { before, done } = turn ?? newTurn();
    const inTurn = async (command: Command) => {
      await before;
      if (command.name !== "drag.update") return run(command);
      return run({ ...command, args: { args: into(name, command.args.args as object, layer) } });
    };
    const { update, commit, cancel } = drag(inTurn, name, seenShot ?? moment(atOnce())?.shot);
    const end = (how: () => Promise<void>) => () => {
      if (held.current === started) held.current = undefined;
      return how().finally(done);
    };
    const started = { update, commit: end(commit), cancel: end(cancel) };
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

  /** Where the arrows are: at the chosen point of a path, or else at the first chosen thing. */
  function arrowsAt() {
    if (playing || drawing) return undefined;
    const [point] = seenOn?.points ?? [];
    const row = paths[seenOn?.placement ?? ""]?.points.find(({ id }) => id === point);
    // A point of a path has nothing above it.
    if (row) return { middle: row.middle, top: row.middle[1], all: precise };
    const [first, ...more] = every.flatMap(({ id }) => {
      const now = look.where[id];
      return now && "middle" in now ? [now] : [];
    });
    if (!first) return undefined;
    const many = more.length + 1;
    const sum = (i: 0 | 1 | 2) => more.reduce((sum, one) => sum + one.middle[i], first.middle[i]);
    const middle: Point = [sum(0) / many, sum(1) / many, sum(2) / many];
    const top = more.reduce((top, one) => Math.max(top, one.top), first.top);
    return { middle, top, all: precise };
  }

  /** What the rings at what is chosen turn, when they are not at a point of a path. */
  function spinsAt(arrows: ReturnType<typeof arrowsAt>): Spins | undefined {
    if (!arrows || (seenOn?.points.length ?? 0) > 0) return undefined;
    const only = itsAngles && "axes" in itsAngles ? itsAngles : undefined;
    // Around its own axes, which are not known yet.
    if (every.length === 1 && !only) return undefined;
    return {
      ...{ axes: only?.axes, angles: only?.e, why: only?.why ?? undefined },
      sizes: every.some(({ entity }) => hasSize(byId(outline?.entities ?? [], entity))),
      about: every.length > 1 && asOne ? arrows.middle : undefined,
    };
  }

  function touchAt(spot: Spot, aspect: number, { again, ...how }: Presses, eye?: Eye) {
    const [turn, now, engine] = [newTurn(), moment(atOnce(), eye), running.current];
    const touched = turn.before.then(() => {
      // Neither may be what it was when the hand came: something can still have been on its way.
      const chosen = () => {
        const ids = newest.current.picked.map(({ id }) => id);
        return placementsOf(engine?.watch("project.outline").value, ids);
      };
      const its = () => newest.current.bent;
      const isHere = here !== undefined;
      const as = { ...how, again: again ? taken.current : undefined };
      return engine && now && touch(engine, now, chosen, spot, aspect, isHere, its, as, layer);
    });
    return { turn, touched };
  }

  /** A hand that takes hold of the camera which is on screen. */
  const aimHands: Hands = {
    now: useSteady(() => moment(atOnce())),
    begin: useSteady(() => {
      const [now, engine] = [moment(atOnce()), running.current];
      if (!now || !engine || !through) return undefined;
      if (placementsOf(outline, [through])[0]?.pinned) {
        refuse("It is pinned");
        return undefined;
      }
      standStill(now);
      return { camera: through, now, engine, turn: newTurn() };
    }),
    drag: useSteady((shot, turn) => startDrag("camera.aim", shot, turn)),
    ask: useSteady((why, { camera, now: { when, shot } }) => {
      const ids = { take: newId("tk"), layer: newId("ly"), point: newId("pt"), start: newId("pt") };
      choose(camera);
      const args = { placement: camera, ...when, by: 0, axis: "y" as const, byHand: true, ...ids };
      setByHand({ why, args, shot });
    }),
  };

  /** What plays stops at the moment in which a hand took something. */
  function standStill({ when }: Moment) {
    if (!playing || !("T" in when)) return;
    go({ moment: when.T });
    stop();
  }

  /** Carries something from the library, until the button that is down is let go of. */
  const carry = useSteady((entity: string, from?: PointerEvent) => {
    setDown.current?.();
    if (!later) return;
    setDown.current = later.carry(window, { ...hands, entity }, from);
    if (!from) setCarrying(true);
  });
  const hands: Omit<Carried, "entity"> = {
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
  /** Sends how far something goes with a hand, which can be exactly to something. */
  function goingWith(
    touched: Touched,
    started: Drag,
    { by, args, only, ids, from }: Going,
  ): Pick<Moving, "to" | "commit" | "cancel"> {
    let went = false;
    let over = false;
    const end = (how: () => Promise<void>) => () => {
      return how().finally(() => {
        over = true;
        setMet(NO_MET);
      });
    };
    return {
      to: (spot, other) => {
        const way = by(spot);
        if (!way) return;
        const snaps = snapping.on !== other;
        started.update(async () => {
          let is = way;
          if (snaps && later) {
            const isBody = !touched.handle;
            const what = { ids, from, way, spot, only, isBody };
            const said = await later.snapped(running.current, touched, snapping, what);
            is = said.way;
            if (!over) setMet(said.met);
          } else setMet(NO_MET);
          went = is.some((x) => x !== 0);
          return args(is);
        });
      },
      commit: end(() => started.commit(() => went)),
      cancel: end(started.cancel),
    };
  }

  /** Begins to move what is chosen, when that is the first thing that was touched. */
  function grab(touched: Touched, { whole, alone }: Keys, turn: Turn): Moving | undefined {
    const { spin, moment } = touched;
    if (spin && later) {
      const { is, why } = spin;
      const nothing = async () => turn.done();
      const [one] = touched.placements;
      if (is.is === "turn" && why && one && !whole) {
        const ids = {
          take: newId("tk"),
          layer: newId("ly"),
          point: newId("pt"),
          start: newId("pt"),
        };
        const args = { placement: one.id, ...moment.when, by: 0, axis: is.name, byHand: true };
        const commit = async () => {
          turn.done();
          setByHand({ why, args: { ...args, ...ids }, shot: moment.shot });
        };
        return { says: why, to: () => {}, commit, cancel: nothing };
      }
      standStill(moment);
      const start = () => startDrag("batch", moment.shot, turn);
      const moving = later.spinning(
        { ...touched, spin },
        { whole, alone },
        start,
        () => newest.current.snaps,
      );
      return moving ?? { says: "", to: () => {}, commit: nothing, cancel: nothing };
    }
    const held = touched.handle ? pointOf(touched) : heldOf(touched);
    if (held) {
      const id = newId("pt");
      const path = touched.paths?.[held.placement];
      const { name, args, says } = bending(held, path, newest.current.on, id, alone);
      const { at } = held;
      const foot = touched.foot && ([at[0], touched.foot[1], at[2]] as const);
      const { drag, only } = pull(touched, at, foot && [...foot]);
      standStill(touched.moment);
      const started = startDrag(name, touched.moment.shot, turn);
      const is = touched.where[touched.placements.findIndex(({ id }) => id === held.placement)];
      let last = false;
      const goes = goingWith(touched, started, {
        ...{ ids: [], from: at, by: drag, only },
        args: (way) => {
          last = way.some((x) => x !== 0);
          return args(wayInside(is && "in" in is ? is.in : null, way) ?? [0, 0, 0]);
        },
      });
      const commit = async () => {
        await goes.commit();
        if (last && held.is === "line") setPoints({ placement: held.placement, points: [id] });
      };
      return { ...goes, says, commit };
    }
    const { first, handle } = touched;
    const at = touched.placements.findIndex(({ id }) => id === first?.placement);
    const one = touched.placements[handle ? 0 : at];
    const place = handle?.at ?? first?.at;
    if (!place || !one) return undefined;
    // Then these stay where they are, and new ones go.
    const isWhole = whole || alone;
    const { goes, stays, by, only } = hold(touched, isWhole ? "whole" : "drag", place);
    const tell = () => stays[0] !== undefined && refuse(`Not everything moves: ${stays[0]}`);
    tell();
    if (goes.length === 0) {
      const nothing = async () => turn.done();
      return { says: "", to: () => {}, commit: nothing, cancel: nothing };
    }
    standStill(touched.moment);
    const stands =
      "still" in look && look.still
        ? " · time stands still here, so it is one and the same moment"
        : "";
    const says = one.moves ? `Here at ${touched.moment.says}${stands}` : "Stands here all the time";
    const started = startDrag(alone ? "placement.duplicate" : "batch", moment.shot, turn);
    const ids = goes.map(({ args }) => args.placement);
    const is = touched.where[touched.placements.findIndex(({ id }) => id === ids[0])];
    const from = is && "p" in is ? is.p : place;
    const its = { placements: ids, ...moment.when, seed: newId("sd") };
    const args = (way: Point) =>
      alone ? { ...its, by: way } : together(whole ? "Move the whole path" : "Move", goes, way);
    const goesOn = goingWith(touched, started, { ids, from, by, only, args });
    return {
      ...goesOn,
      says: alone ? "Once more, here" : whole ? "Moves the whole path" : says,
      commit: async () => {
        changed.current = [];
        await goesOn.commit();
        if (alone) chooseNew(ids);
        tell();
      },
    };
  }

  /** Chooses what there is once more now. `from` is what it is a copy of. */
  function chooseNew(from: string[] | undefined) {
    const rows = changed.current.flatMap((one) => (one.list === "placements" ? [one.row] : []));
    const is = new Set(rows.map((row) => row?.id));
    // What goes along with another new one is only a part of that.
    const made = rows.flatMap((row) => (row && !is.has(row.parent?.placement) ? [row.id] : []));
    if (made.length === 0) return;
    copied.current = from && { from, made };
    chooseAll(made);
  }

  /** Where the middle of some of these is now. Nothing when nobody knows it of each. */
  async function middleOf(placements: string[]): Promise<Point | undefined> {
    const said = await engine?.ask("where", { placements, t: overTime.t ?? 0 });
    if (!said || !("all" in said)) return undefined;
    const all = said.all.flatMap((is) => ("p" in is ? [is.p] : []));
    if (all.length < placements.length || all.length === 0) return undefined;
    const sum = (i: 0 | 1 | 2) => all.reduce((sum, p) => sum + p[i], 0) / all.length;
    return [sum(0), sum(1), sum(2)];
  }

  /**
   * Puts these there once more. While what this made last is still chosen, it goes as far again
   * as that is away by now.
   */
  function duplicate(given: Partial<Args["placement.duplicate"]>) {
    // Whoever presses again before it is there means the one that comes.
    const next = copying.current.then((made) => copyOf(given, made));
    const made = next.then((done) => (done ? copied.current?.made : undefined));
    copying.current = made;
    made.then(() => {
      if (copying.current === made) copying.current = Promise.resolve(undefined);
    });
    return next;
  }
  async function copyOf(given: Partial<Args["placement.duplicate"]>, made: string[] | undefined) {
    const those = made ?? leading(picked, (id) => parentOf(id)).map(({ id }) => id);
    const placements = given.placements ?? those;
    const last = copied.current;
    const same = last && String([...last.made].sort()) === String([...placements].sort());
    let by = given.by;
    if (same && !by && (given.times ?? 1) === 1) {
      await idle();
      const [was, is] = await Promise.all([middleOf(last.from), middleOf(last.made)]);
      if (was && is) by = was.map((x, i) => Math.round(((is[i] ?? 0) - x) * 1e6) / 1e6) as Point;
    }
    const seed = given.seed ?? newId("sd");
    const done = await command("placement.duplicate", { ...given, placements, by, seed });
    if (done) chooseNew((given.times ?? 1) === 1 ? placements : undefined);
    return done;
  }
  const parentOf = (id: string) => outline && byId(outline.placements, id)?.parent?.placement;

  /** The chosen point of a path, when the arrows are at that. */
  function pointOf({ handle }: Touched): Held | undefined {
    const { on } = newest.current;
    const [id] = on?.points ?? [];
    if (!handle || !on || !id) return undefined;
    return { is: "point", placement: on.placement, points: [id], at: handle.at };
  }

  /** Something was pressed: it is chosen, or this is where what is chosen has to be now. */
  function pressAt(touched: Touched | undefined, { more, twice, again }: Pressed) {
    // Who only presses an arrow means nothing by that.
    if (!touched || touched.handle || touched.spin) return;
    if (!here) {
      const held = heldOf(touched);
      if (held?.is === "point") return setPoints((on) => choosing(on, held, more));
      if (held?.is === "line" && twice) {
        const { placement, after, u } = held;
        const id = newId("pt");
        // Nobody waits for it here, because it waits until this turn is over.
        run({ name: "motion.insertPoint", args: { placement, after, u, point: id } }).then(
          (done) => done && setPoints({ placement, points: [id] }),
        );
      }
      // One press on a line could be the first of two, and must not choose something else.
      if (held) return;
      // The first of two already chose something.
      if (twice) return;
      const ids = [...new Set(touched.hits.map(({ placement }) => placement))];
      // Another press at the same place takes what is behind, and after the last the first. When
      // something else is in front by now it is a first press again.
      const { current: last } = taken;
      const before = again && !more && last ? ids.indexOf(last) : -1;
      const isSame = ids.slice(0, before + 1).join() === over.current;
      const id = ids[((isSame ? before : -1) + 1) % ids.length];
      over.current = ids.slice(0, id ? ids.indexOf(id) + 1 : 0).join();
      taken.current = id;
      if (id || !more) choose(id ?? "", more);
      return;
    }
    setHere(undefined);
    putHere(touched);
  }

  /** What is chosen has to be where this was touched. */
  async function putHere(touched: Touched) {
    const [first] = touched.where;
    if (!first || "refused" in first) return refuse(first?.refused.say ?? "it is not there");
    const { goes, by } = hold(touched, "here", touched.foot ?? first.p);
    const way = (await wayOnto(touched, first.p)) ?? by(touched.spot);
    const name = `Be here at ${touched.moment.says}`;
    if (!way) return refuse("It is behind the camera, so nothing says how far away it has to be");
    run({ name: "batch", args: together(name, goes, way), seenShot: touched.moment.shot });
  }

  /**
   * How far the first of these goes to stand on what is seen there. Nothing when nothing is, and
   * for what has no body and floats anyway.
   */
  async function wayOnto({ moment, sight, spot, placements }: Touched, from: Point) {
    const [first] = placements;
    const stands = first && hasSize(chosenIn(outline, first.id).entity);
    if (!stands) return undefined;
    const aspect = Math.hypot(...sight.right) / Math.hypot(...sight.up);
    const ask = { ...moment.ask, placement: first.id, point: spot, aspect };
    const said = await running.current?.ask("view.step", ask);
    // Those that go along with it are no place for it.
    if (!said || "refused" in said || !said.on) return undefined;
    if (placements.some(({ id }) => id === said.on)) return undefined;
    return said.at.map((x, i) => Math.round((x - (from[i] ?? 0)) * 1e6) / 1e6) as Point;
  }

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
  }, []);
  /** Chooses these and nothing else. All is about the first one. */
  const chooseAll = useCallback((ids: string[]) => {
    setAll(ids);
    setJoint(undefined);
    setSound("");
  }, []);
  const chooseSound = useCallback(
    (id: string) => {
      chooseAll([]);
      setSound(id);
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

  /** The frame somebody sees who does something right now. */
  const atOnce = () => went.current ?? (playing ? heard.current : n);
  // biome-ignore lint/correctness/useExhaustiveDependencies: another frame is when
  useLayoutEffect(() => {
    went.current = undefined;
  }, [n]);

  /** Stops there. */
  function stopAt(to: number) {
    const { frames } = seen;
    if (!frames) return refused("badValue", "No film is seen now");
    if (playing) stop();
    const there = Math.min(Math.max(to, 0), frames.frames - 1);
    // Nothing is drawn anew when it is there already.
    if (there !== n) went.current = there;
    go({ moment: startOf(there, frames.fps) });
  }

  /** The points of what is chosen, as frames of the shot that is on screen. */
  async function toPoint(by: number) {
    const at = atOnce();
    const engine = running.current;
    if (!engine || !filmId) return;
    const placements = picked.map(({ id }) => id);
    const its = await engine.ask("motion.path", { placements });
    if ("refused" in its) return its;
    const paths = its.paths.flatMap((path) => ("points" in path ? path.points : []));
    const moments = paths.flatMap(({ t }) => t ?? []);
    const said = await engine.ask("film.framesAt", { film: filmId, at, moments });
    if ("refused" in said) return said;
    const to = nextOf(said.frames, at, by);
    if (to !== undefined) stopAt(to);
  }

  /** What J, K and L do, by themselves and while K is held down. */
  function shuttle(way: 1 | 0 | -1, held: boolean) {
    const is = slowly.current;
    if (way === 0) {
      is.k = true;
      if (!held) act("play.stop");
    } else if (!is.k) {
      if (!held) act("play.shuttle", { rate: faster(wants.current.rate, way) });
    } else if (!held) {
      act("play.step", { frames: way });
    } else if (!is.goes) {
      is.goes = true;
      act("play.shuttle", { rate: way / 2 });
    }
  }

  /** Lets somebody choose a sound, which begins at the frame somebody sees who does it. */
  async function addSound({ track }: Args["sound.add"]) {
    if (!engine || !settings) return;
    const [film, fps] = [settings.id, settings.fps];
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
      const its = all.sounds.find((one) => one.sound === sound)?.track;
      const more = { tracks: all.tracks, track: track ?? its };
      const isShot = "frames" in shots && at < shots.frames;
      const t = startOf(at, fps);
      if (!(await run(putSound({ id, film, file: is, t, isShot, ...more })))) return;
      chooseSound(id);
      setAdded({ sound: id, silence: is.silence });
    } catch (error) {
      return refused("badValue", error instanceof Error ? error.message : String(error));
    } finally {
      done();
    }
  }

  /** Cuts right before a frame. From there on the shot has this camera, when one is meant. */
  function cut(at: number, camera?: string, id = newId("sh")) {
    if (!settings) return;
    const args = { id, film: settings.id, t: startOf(at, settings.fps) };
    if (camera) return run({ name: "shot.cutTo", args: { ...args, camera } });
    return run({ name: "shot.split", args });
  }

  /** Adds a shot of what is seen. The next one goes after this one, and so on. */
  async function addShot({ id }: { id: string }) {
    if (!outline || !settings) return;
    const seeing = { outline, film: settings, seen, look, time, chosen };
    const args = { id, film: settings.id, ...whatIsSeen(seeing) };
    if (!(await run({ name: "shot.add", args }))) return false;
    choose(id);
    const row = outline.shots.filter(({ film }) => film === settings.id);
    const before = args.after ? row.findIndex(({ id }) => id === args.after) + 1 : row.length;
    // The first one that is on is also the first that can be seen of the film.
    if (filmId === settings.id || lengthOf(row) === 0)
      goInFilm(nearestFrame(lengthOf(row.slice(0, before)), settings.fps));
  }

  /** Whether the two shots of the joint still stand side by side. */
  function isJoined() {
    const on = outline?.shots.filter((shot) => shot.film === settings?.id && !shot.off) ?? [];
    // By now one of them can be gone, or something else stands between them.
    const at = on.findIndex(({ id }) => id === joint?.front);
    return at >= 0 && on[at + 1]?.id === joint?.back;
  }

  /** What a key does here. A film is there whatever was clicked last, but letters stay letters. */
  function keyOf(event: KeyboardEvent) {
    const pressed = shortcut(event);
    const deletes = pressed?.does === "shot.delete" && on !== undefined;
    const always =
      deletes || /^(history|motion|placement|plan|find|help|view\.swap)/.test(pressed?.does ?? "");
    return always || (ready && filmId) ? pressed : undefined;
  }

  /** The next press on the picture puts there what is chosen, or that is called off. */
  function placeHere() {
    setHere(here || picked.length === 0 ? undefined : all);
  }

  const press = useEffectEvent((event: KeyboardEvent) => {
    if (held.current) {
      if (event.key !== "Escape") return;
      held.current.cancel();
      return;
    }
    if (event.key === "Escape") {
      if (isFull(front.current)) return act("view.full", { on: false });
      setTool(false);
      setHere(undefined);
      // Not when it called off what a hand did with them, nor as long as it is held down then.
      if (!event.defaultPrevented && !event.repeat) setPoints(undefined);
    }
    const pressed = keyOf(event);
    if (!pressed) return;
    // Right now, or the browser does something else with it.
    event.preventDefault();
    const { does, camera, way = 0, far, end } = pressed;
    if (/^history/.test(does)) return act(does);
    if (does === "play.shuttle") return shuttle(way, event.repeat);
    if (does === "play.step") return act(does, { frames: far ? way * 10 : way });
    if (does === "play.toShot" || does === "play.toPoint") return act(does, { by: way });
    // The others do nothing more as long as they are held down.
    if (event.repeat) return;
    if (does === "help.show") return explain(event);
    if (does === "play.setRange") {
      const { frames } = seen;
      if (!frames) return;
      const { from, to } = end ? partWith(wants.current.part, end, atOnce(), frames) : ALL;
      return act(does, { ...(from !== null && { from }), ...(to !== null && { to }) });
    }
    if (does === "shot.delete" && on) return act("motion.deletePoints");
    if (does === "plan.fit") return act(does, { what: "chosen" });
    if (does === "view.nextLens") return act(does, { back: way < 0 });
    if (does === "shot.delete" && joint) return act("shot.join");
    if (does === "shot.delete" && sound) return act("audio.deleteClip", { clip: sound });
    if (!camera) return act(does);
    const shot = outline && film && shotAt(outline, film, atOnce());
    const wanted = outline && camerasIn(outline, shot?.scene)[camera - 1]?.id;
    if (wanted) act(does, { camera: wanted });
  });
  /** Tells about what the mouse is over, or about where somebody writes. */
  function explain({ target }: KeyboardEvent) {
    // A button that is off hears nothing of the mouse, but this finds it too.
    const over = [...front.current.querySelectorAll("[data-do]:hover")].at(-1);
    const its = (target as Partial<Element> | null)?.closest?.("[data-do]");
    const one = (takesText(target) ? undefined : over) ?? its;
    const name = about(one?.getAttribute("data-do") ?? "")?.name;
    if (name) act("help.show", { name });
    else act("find.open");
  }
  const release = useEffectEvent((event: KeyboardEvent) => {
    // This is when a button would be pressed.
    const { does, way } = keyOf(event) ?? {};
    if (does === "play.toggle") event.preventDefault();
    if (does !== "play.shuttle") return;
    const is = slowly.current;
    if (way === 0) is.k = false;
    if (is.goes) act("play.stop");
    is.goes = false;
  });
  const hide = useEffectEvent(() => {
    // A hidden page gets no pictures, and all of them would count as missed.
    if (document.hidden) stop();
  });
  const isTyping = () =>
    [document, second?.window.document].some((page) => page?.querySelector(UNSENT));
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
    const down = (event: KeyboardEvent) => press(event);
    const up = (event: KeyboardEvent) => release(event);
    const hidden = () => hide();
    const there = ({ currentTarget }: Event) => {
      front.current = (currentTarget as Window).document;
    };
    const windows = [window, second?.window];
    window.addEventListener("beforeunload", leaving);
    for (const one of windows) {
      // Before anything else hears of it.
      for (const press of ["keydown", "click"]) one?.addEventListener(press, there, true);
      one?.addEventListener("keydown", down);
      one?.addEventListener("keyup", up);
    }
    document.addEventListener("visibilitychange", hidden);
    return () => {
      window.removeEventListener("beforeunload", leaving);
      for (const one of windows) {
        for (const press of ["keydown", "click"]) one?.removeEventListener(press, there, true);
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
  const newest = useRef({ picked, on, bent, snaps: snapping.on });
  /** What the last press on the picture took. */
  const taken = useRef<string>(undefined);
  /** What was in front of that then, and itself. */
  const over = useRef("");
  useLayoutEffect(() => {
    newest.current = { picked, on, bent, snaps: snapping.on };
  });
  // Once something else is chosen, or it is gone, nobody expects that a press still moves it.
  if (here && (here !== all || picked.length === 0)) setHere(undefined);
  const seenNow = moment(n);
  const below = useBelow(({ spot: point, aspect, isPlan }) => {
    const now = playing ? undefined : moment(n, isPlan ? plan.eye : undefined);
    return now && engine?.ask("view.pick", { ...now.ask, point, aspect });
  });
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
  const arrows = arrowsAt();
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
  /** What is not seen does not play. One that is not there or has no frame the engine refuses. */
  const unseen = (id: string) =>
    id !== filmId && byId(seen.films, id)
      ? refused("badValue", "this film is not seen now", "view.scene shows it")
      : undefined;
  // When something went wrong, the top of the page says what.
  const opened = async (how: Promise<Outline | undefined>) =>
    (await how) ? undefined : refused("badValue", "no project was opened");
  /** Says so when the other tab does not give the project away. */
  const turning = async (coming: Promise<Refused | undefined>) => {
    const no = await coming.catch(({ message }: Error) => refused("badValue", message));
    if (no) refuse(no.refused.say, true, no.refused.fix);
    return no;
  };
  /** Nobody else says why something with the projects of this browser cannot be done. */
  const saying = async (does: () => Promise<Listed | Refused | undefined>) => {
    const said = await does().catch(({ message }: Error) => refused("badValue", message));
    if (said && "refused" in said) refuse(said.refused.say);
    return said;
  };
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
  /** What the page does itself. The buttons call the same functions. */
  const app = {
    "project.new": ({ kind, with: given }) => {
      const { projects } = defaults.value;
      const commands = Object.hasOwn(projects, kind) ? projects[kind] : undefined;
      if (commands !== undefined) return opened(startNew(commands, given));
      return refused("badValue", `there is no "${kind}", only ${Object.keys(projects).join(", ")}`);
    },
    "project.openExample": () => opened(openExample()),
    "project.open": () => files.current?.click(),
    "project.openFolder": () =>
      picker()
        ? opened(openToSave())
        : refused("badValue", "this browser cannot write to a folder"),
    "project.reopenFolder": reopenFolder,
    "project.list": () =>
      saying(async () => {
        const all = await store.list();
        setKept(true);
        return { all };
      }),
    "project.openEarlier": ({ project }) => openEarlier(project),
    "project.downloadEarlier": ({ project }) =>
      saying(async () => {
        const its = await store.raw(project);
        if (!its) return unknownId(project);
        const { parts, lost } = await zip(its.files);
        const left = lost.map(({ path, why }) => `${path}: ${why}`);
        saveZip(parts, its.name || project, left);
      }),
    "project.keepInBrowser": async () => {
      stop();
      const said = await running.current?.keepInBrowser();
      if (!said || !("refused" in said)) return;
      refuse(said.refused.say, true);
      return said;
    },
    "project.editHere": () => turning(store.editHere()),
    "project.followOther": () => turning(store.followOther()),
    "project.download": download,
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
    "sound.add": addSound,
    "sound.listen": () =>
      typedFirst(() => settings && engine?.export({ film: settings.id, as: "listen" })),
    "view.choose": ({ id, more }) => {
      if (id.startsWith("au_")) return chooseSound(id);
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
    "view.look": ({ x, y, nearer: by }) =>
      lookAround((from) => nearer(turned(from, x ?? 0, y ?? 0), by ?? 0)),
    "view.back": () =>
      isFree ? lookBack(free) : refused("badValue", "nobody looked around in this scene"),
    "placement.hold": ({ entity }) =>
      byId(outline?.entities ?? [], entity) ? carry(entity) : unknownId(entity),
    "placement.vary": ({ turn, size }) => {
      const now = { turn: turn ?? vary.turn, size: size ?? vary.size };
      if (!(now.turn >= 0 && now.turn <= 180)) {
        return refused("outOfRange", "it is turned by 0 to 180 degrees to either side");
      }
      if (!(now.size >= 0 && now.size <= 0.9)) {
        return refused("outOfRange", "it is larger or smaller by 0 to 90% (0.9) of its size");
      }
      if (typeof turn === "number") differs({ turn });
      if (typeof size === "number") differs({ size });
    },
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
    "view.quality": setQuality,
    "view.setOnion": ({ on, count, every }) => {
      if ((count ?? 1) < 1 || (count ?? 1) > 10)
        return refused("outOfRange", "there can be 1 to 10 before and after");
      if ((every ?? 1) < 1 || (every ?? 1) > 240)
        return refused("outOfRange", "from one to the next there can be 1 to 240 frames");
      setOnion((is) => ({
        on: on ?? (count || every ? true : !is.on),
        count: count ?? is.count,
        every: every ?? is.every,
      }));
    },
    "view.setGuides": ({ on, thirds, middle, safe, frames }) => {
      const wrong = frames?.find((one) => !later?.ratioOf(one));
      if (wrong !== undefined || (frames?.length ?? 0) > 2)
        return refused("badValue", `there can be two ratios like 16:9 or 2.39, not ${frames}`);
      const isMore = [thirds, middle, safe, frames].some(
        (one) => one !== undefined && one !== null,
      );
      setGuides((is) => ({
        on: on ?? (isMore || !is.on),
        thirds: thirds ?? is.thirds,
        middle: middle ?? is.middle,
        safe: safe ?? is.safe,
        frames: frames ?? is.frames,
      }));
    },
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
    "view.setTimeline": ({ from, to, times }) => {
      if ((times ?? 1) <= 0 || (from ?? 0) >= (to ?? Number.POSITIVE_INFINITY))
        return refused("outOfRange", "it ends after it begins, and `times` is above 0");
      setStretch({ from, to, times });
    },
    "view.setStripes": ({ on }) => setStripes((is) => on ?? !is),
    "view.setArrows": ({ on }) => setPrecise((is) => on ?? !is),
    "view.setTogether": ({ on }) => setAsOne((is) => on ?? !is),
    "view.setSnap": ({ on, grid, things, onto }) => {
      if (!((grid ?? 0) >= 0 && (grid ?? 0) <= 100))
        return refused("outOfRange", "a step is from 0 to 100 meters");
      const isMore = [grid, things, onto].some((one) => typeof one !== "undefined" && one !== null);
      setSnapping((is) => ({
        on: on ?? (isMore || !is.on),
        grid: grid ?? is.grid,
        things: things ?? is.things,
        onto: onto ?? is.onto,
      }));
    },
    "view.onlyInShot": ({ on }) => setOnlyInShot((is) => on ?? !is),
    "view.paths": ({ all }) => setAllPaths((is) => all ?? !is),
    "path.to": ({ point, nth, higher, aside }) => {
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
    "play.stop": () => {
      wants.current.rate = 0;
      return running.current?.play("play.stop");
    },
    "play.shuttle": async (args) => {
      const no = unseen(args.film);
      if (no) return no;
      const is = wants.current;
      is.rate = args.rate;
      is.asks++;
      const said = await running.current?.play("play.shuttle", args).catch(() => undefined);
      is.asks--;
      return said;
    },
    "play.setRange": async (args) => {
      const no = unseen(args.film);
      if (no) return no;
      const is = wants.current;
      is.part = { from: args.from ?? null, to: args.to ?? null };
      is.asks++;
      const said = await running.current?.play("play.setRange", args).catch(() => undefined);
      is.asks--;
      return said;
    },
    "play.loop": (args) => running.current?.play("play.loop", args),
    "play.step": ({ frames }) => stopAt(atOnce() + frames),
    "play.toShot": ({ by }) => {
      const { frames } = seen;
      return frames && stopAt(shotStart(frames, atOnce(), by));
    },
    "play.toPoint": ({ by }) => toPoint(by),
    "play.toStart": () => stopAt(0),
    "play.toEnd": () => stopAt(Number.MAX_SAFE_INTEGER),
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
    "export.open": (args) => exporter.current?.["export.open"](args),
    "export.size": (args) => exporter.current?.["export.size"](args),
    "export.part": (args) => exporter.current?.["export.part"](args),
    "export.how": (args) => exporter.current?.["export.how"](args),
    "export.video": (args) => typedFirst(() => exporter.current?.["export.video"](args)),
    "export.pictures": (args) => typedFirst(() => exporter.current?.["export.pictures"](args)),
    "export.sound": (args) => typedFirst(() => exporter.current?.["export.sound"](args)),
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
    "picture.save": notYet,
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
      return store.projects.value;
    },
    sound,
    get sounds() {
      // Nobody asks for them where they are not seen.
      if (room !== "sound" || !settings) return undefined;
      const said = engine?.watch("film.sounds", { film: settings.id }).value;
      return said && "tracks" in said ? said : undefined;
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
  /** The commands that need more than their name and what is given. */
  const own: { [N in Name]?: (args: Args[N]) => unknown } = {
    "camera.createFromView": placeCamera,
    "history.undoThis": undoThis,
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
    "placement.unpin": ({ placements }) => {
      const pinned = every.flatMap(({ id, pinned }) => (pinned ? [id] : []));
      return command("placement.unpin", { placements: placements ?? pinned });
    },
    "placement.pinOthers": pinOthers,
    "placement.align": ({ placements = picked.map(({ id }) => id), ...more }) =>
      command("placement.align", { placements, ...more }),
    "placement.distribute": ({ placements = picked.map(({ id }) => id), ...more }) =>
      command("placement.distribute", { placements, ...more }),
    "placement.duplicate": duplicate,
    "placement.drop": ({ id, entity }) => drop(id, byId(outline?.entities ?? [], entity)),
    "placement.setShow": ({ placements = every.map(({ id }) => id), picture, shadow }) =>
      command("placement.setShow", {
        placements,
        picture: picture ?? (shadow === undefined ? !every[0]?.shown : undefined),
        shadow,
      }),
    "placement.toGround": ({ placements = picked.map(({ id }) => id), ...more }) =>
      command("placement.toGround", { placements, ...more }),
    "scene.applySet": ({ scene, set, seed }) =>
      outline && later && put(later.putIn(outline, scene, set as SetFile, seed)),
    "shot.add": addShot,
    "shot.cutTo": ({ id, camera }) => cut(atOnce(), camera, id),
    "shot.join": () => joint && command("shot.join", joint),
    "shot.roll": ({ by }) => joint && command("shot.roll", { ...joint, by }),
    "shot.split": ({ id }) => cut(atOnce(), undefined, id),
  };

  /** Shows the field in which one finds things, or in which one is asked. */
  function ask(first: Finding) {
    // When it cannot be read, there is nothing to choose from.
    store.list().catch(() => {});
    setFinding({ first, turn: performance.now(), page: front.current });
  }

  /** Runs a command. What is new is chosen from then on, and what is gone no more. */
  async function command(name: Name, args: Given) {
    const done = await run({ name, args } as Command);
    if (done && /^(shot\.(delete|join)|audio\.delete.*)$/.test(name)) choose("");
    if (done && /^(entity\.create|shot\.duplicate)$/.test(name)) choose(String(args.id));
    if (done && name === "film.create") chooseFilm(String(args.id));
    return done;
  }

  /**
   * Everything that can be done is done here, whoever wants it: a button, a key or the finder.
   * Returns why nothing was done, when that is clear at once.
   */
  const act: Doing["act"] = useSteady((name, given = {}, line) => {
    // As long as a way is drawn, this takes back its last place.
    if (name === "history.undo" && drawer.current) return void drawer.current.back();
    const no = why(name, facts.value, given);
    // What is on its way can be taken back too, and only the engine knows about that.
    if (no && !/^history\.(un|re)do$/.test(name)) return refused("badValue", no);
    // Until something is there, a second press waits.
    if (putting && /^(placement\.drop|camera\.create|scene\.applySet)/.test(name)) return;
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
    const is = about(name);
    // A field can be empty. The engine looks at its commands, but nobody else looks at these.
    const bad = is?.kind === "app" && wrong(is, args);
    if (bad) return bad;
    const does = { ...app, ...commands.current, ...own }[name as keyof App];
    const end = (said: unknown) => {
      if (typeof said === "object" && said && "refused" in said) {
        // Whoever opens a project hears of it already.
        if (!name.startsWith("project.")) refuse((said as Refused).refused.say, true);
      } else if (said !== false && !/^(find|help)/.test(name)) {
        panels.whenHere(({ idOf, wayOf }) => did(idOf(line ?? wayOf(name, given))));
      }
    };
    const go = () => (does ? does(args as never) : command(name, args));
    // These would reach the engine before what the same press sends of a field.
    const waits =
      /^(history\.(undo|redo|goTo|undoThis)|project\.(download|new|openEarlier|openExample))$/.test(
        name,
      );
    Promise.resolve(waits ? typedFirst(go) : go()).then(end, refuse);
  });
  const [doing] = useState<Doing>(() => ({ act, facts, panels }));
  const doEarly = useEffectEvent(() => {
    if (coming === "here") for (const { name, given } of early) act(name, given);
    if (early.length > 0) setEarly([]);
  });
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
    ready: outline?.name,
    failed: trouble?.why,
    reopening: "Opening again…",
  };
  const [left, right] = [
    has("library") || has("scene"),
    has("values") || has("sounds") || has("grade"),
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
    touch: touchAt,
    press: pressAt,
    grab,
    box: (box, more, covered, eye) => {
      chooseIn({ box, more, covered }, eye).then((why) => why && refuse(why.refused.say));
    },
    size: settings?.size,
    handles: arrows,
    spins: spinsAt(arrows),
    rings: later,
    met,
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
        hands={aimHands}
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
    <Library {...{ engine, outline, quiet, chosen, carry }} disabled={putting}>
      {later && <later.Vary vary={vary} change={varies} read={readAmount} />}
    </Library>
  );
  const whole = lengthOf(outline?.shots.filter(({ film }) => film === settings?.id) ?? []);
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
      missed={missed}
      silent={playing && counts === false}
      rate={rates}
      part={part}
      again={loops}
      disabled={!ready}
      strip={
        settings && (
          <Safe part="The shots" again={tries}>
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
              chooseJoint={(joint) => {
                chooseAll([]);
                setJoint(joint);
              }}
              tool={tool}
              cut={cut}
              go={goInFilm}
              run={run}
              disabled={!ready}
            />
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
            choose={(placement, point) => {
              choose(placement);
              setPoints(point ? { placement, points: [point] } : undefined);
            }}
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
                open={kept}
                close={() => setKept(false)}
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
          open(async (engine, lose) => engine.open(await readFolder(files), lose, assetsOf(files)))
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
              />
            </Safe>
          ) : (
            <Do name="export.open">Export</Do>
          )
        }
      >
        <SecondButtons open={second !== undefined} />
        {!(later && has("values")) && <Undo />}
      </Top>
      <div className="middle">
        {left && (
          <aside style={{ width: `max(180px, min(${sizes.left}px, 100% - 572px))` }}>
            {has("library") && library}
            {outline && has("scene") && (
              <Safe part="The scene" again={tries}>
                <Scene
                  outline={outline}
                  scene={shot && film ? (shot.scene ?? "") : sceneId}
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
                            disabled={putting}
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
                disabled={putting}
                carry={carryCamera}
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
            isLess={!hasOwn && isSlow === true}
            {...{ quality, setQuality, allPaths, onion, engine, outline, seen, look }}
            setOnion={(to) => setOnion((is) => ({ ...is, ...to }))}
            guides={guides}
            guideChoices={
              later && (
                <Safe part="The guides" again={tries}>
                  <later.GuideChoices
                    {...guides}
                    change={(to) => setGuides((is) => ({ ...is, ...to }))}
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
            setSnapping={(to) => setSnapping((is) => ({ ...is, ...to }))}
            show={chooseShow}
            free={isFree}
            carrying={carrying}
            drawing={drawing && later && <later.Drawing beside={drawing.beside} />}
            hit={below.hit}
          >
            <Picture id="main" what={big} quality={quality.level} {...shared} />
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
                  {...{ engine, run }}
                  film={settings}
                  chosen={sound}
                  added={added}
                  jobs={list}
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
                  </Do>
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
              tell={tell}
              onScreen={onScreen}
              settled={idle}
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
      <CellsContext value={cells}>{page}</CellsContext>
    </DoingContext>
  );
}
