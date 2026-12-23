import init, { Engine, Files, newProject } from "../../wasm/kino.js";
import type { Write } from "./disk.ts";
import { EMPTY } from "./empty.ts";
import type {
  Alone,
  Answer,
  Ask,
  FilmLook,
  FilmView,
  InTheWay,
  Kept,
  LastOne,
  Look,
  Lost,
  Played,
  PlayState,
  ProjectFile,
  Refused,
  ShotPicture,
  Size,
  Tell,
  Told,
  View,
} from "./messages.ts";

/** When nothing was done for so long, in milliseconds, the engine writes the files. */
const REST = 2000;

const OUTLINE = '{"name":"project.outline"}';

let engine: Engine | undefined;
/** The way to the one who saves, and who waits for its answers. */
let saver: MessagePort | undefined;
const waiting: ((told: Told | undefined) => void)[] = [];
/** How much it was told. */
let sent = 0;
/** Whether the browser can keep projects, and where the open one is. */
let browser = false;
let place: "browser" | "folder" | "nowhere" = "nowhere";
let rest: ReturnType<typeof setTimeout> | undefined;
/** The size that was wanted last, which can be more than what the card can do. */
let wanted = "";
/** What plays, as the engine said it last. */
let playing: PlayState | undefined;
/** Whether the next picture of the screen is waited for. Two who do that would draw twice. */
let due = false;
/** Whether the engine draws a small picture. Until it has, nobody can call it. */
let drawing = false;
/** The placements that somebody wants to know the place of. */
let near: string[] = [];

type Handled = { value: string; size?: Size; small?: ShotPicture };

async function handle(ask: Ask): Promise<Handled> {
  if (ask.do === "start") {
    await listen(ask.saver, ask.lock);
    await init();
    engine = await Engine.start(ask.canvas);
    engine.cardLost().then((lost) => self.postMessage({ lost } satisfies Lost));
    return { value: "" };
  }
  if (!engine) throw new Error("the engine has not started");
  if (ask.do === "create") return { value: newProject(ask.project) };
  if (ask.do === "openLast") return { value: JSON.stringify(await openLast(engine)) };
  if (ask.do === "open") {
    const why = await leave(engine);
    if (why && engine.touched() && !ask.lose) return { value: JSON.stringify(why) };
    const files = filesOf(ask.files);
    engine.open(files);
    files.free();
    playing = undefined;
    keep(engine);
    return { value: engine.ask(OUTLINE) };
  }
  if (ask.do === "openToSave") {
    const why = await leave(engine);
    const told = await askSaver({ do: "look", folder: ask.folder });
    if (told && "why" in told) throw new Error(told.why);
    if (!told || !("files" in told)) throw new Error("the part that saves stopped");
    if (!engine.openToSave(filesOf(told.files), !!why, ask.lose)) {
      return { value: JSON.stringify(why) };
    }
    playing = undefined;
    place = "folder";
    tellSaver({ do: "use", place, writes: writesOf(engine) });
    return { value: engine.ask(OUTLINE) };
  }
  if (ask.do === "run") {
    const answer = engine.run(ask.command);
    const writes = writesOf(engine);
    const run = writes.length > 0;
    engine.tick(Date.now());
    write([...writes, ...writesOf(engine)], run);
    clearTimeout(rest);
    // In the row with the asks: an engine that is drawing a small picture cannot be called.
    const running = engine;
    rest = setTimeout(() => {
      last = last.then(() => save(running)).catch((error) => tell({ broken: whatOf(error) }));
    }, REST);
    return { value: answer };
  }
  if (ask.do === "files") {
    tellSaver({ do: "exported" });
    return { value: engine.files() };
  }
  if (ask.do === "ask") return { value: engine.ask(ask.question) };
  if (ask.do === "play") {
    const value = engine.play(ask.command);
    const said: PlayState | Refused = JSON.parse(value);
    if ("at" in said) playing = said;
    wait();
    return { value };
  }
  if (ask.do === "shotPicture") {
    drawing = true;
    const drawn = await engine.shotPicture(ask.shot, ask.known).finally(() => {
      drawing = false;
    });
    if (!drawn) return { value: "" };
    const [print, width, height, bytes] = drawn;
    const points = bytes as Uint8Array<ArrayBuffer>;
    return { value: "", small: { print, width, height, points } };
  }

  // Another size empties the canvas. Nobody sees that when the picture follows at once.
  const size = resize(engine, ask.size);
  let value = "";
  if (ask.do === "look") value = look(engine, ask);
  else if (ask.do === "lookFilm") value = lookFilm(engine, ask);
  else if (ask.do === "showSample") engine.showSample(ask.flicks);
  else engine.show(ask.flicks);
  return size ? { value, size } : { value };
}

function resize(engine: Engine, size: Size | undefined): Size | undefined {
  if (!size || wanted === size.join()) return;
  wanted = size.join();
  const [width = 0, height = 0] = engine.resize(...size);
  return [width, height];
}

function filesOf(all: ProjectFile[]): Files {
  const files = new Files();
  for (const { path, bytes } of all) files.add(path, bytes);
  return files;
}

/** Gets to know the one who saves. The lock is let go of when this worker is gone, however. */
async function listen(port: MessagePort, lock: string): Promise<void> {
  saver = port;
  port.onmessage = ({ data }: MessageEvent<Told>) => waiting.shift()?.(data);
  await new Promise<void>((held) => {
    if (!navigator.locks) return held();
    navigator.locks.request(lock, () => {
      held();
      return new Promise(() => {});
    });
  });
}

/** Gives nothing when nobody saves. */
function askSaver(ask: Tell): Promise<Told | undefined> {
  return new Promise((told) => {
    if (!saver) return told(undefined);
    waiting.push(told);
    saver.postMessage(ask);
  });
}

function tellSaver(tell: Tell): void {
  sent++;
  saver?.postMessage(tell);
}

const writesOf = (engine: Engine) => engine.takeWrites() as Write[];

/** Nobody waits for it: what was pressed is answered right away. */
function write(writes: Write[], run: boolean): void {
  if (writes.length > 0) tellSaver({ do: "write", writes, run });
}

/** Writes the files of the project now. */
function save(engine: Engine): void {
  engine.tick();
  write(writesOf(engine), false);
}

/**
 * Before another project is opened, everything of this one has to be saved. Says why it would
 * be gone all the same.
 */
async function leave(engine: Engine): Promise<InTheWay | undefined> {
  clearTimeout(rest);
  save(engine);
  const told = await askSaver({ do: "finish" });
  const saved = told && "failed" in told && !told.failed;
  if (place === "nowhere" || !saved) return "unsaved";
  return place === "browser" ? "stays" : undefined;
}

/** Puts a project that was just opened into a new place in the browser, when it has any. */
function keep(engine: Engine): void {
  place = browser ? "browser" : "nowhere";
  if (browser) engine.openToSave(new Files(), true, true);
  tellSaver({ do: "use", place: browser ? "new" : "nowhere", writes: writesOf(engine) });
}

/** Goes on with what is saved. Gives nothing when there is no place to save anything in. */
async function openLast(engine: Engine): Promise<LastOne | null> {
  const told = await askSaver({ do: "last" });
  if (told && "why" in told) throw new Error(told.why);
  const kept: Kept | undefined = told && "kept" in told ? told.kept : undefined;
  if (!kept) return null;
  browser = kept.browser;
  let why = kept.why;
  try {
    engine.openToSave(filesOf(kept.files), false, true);
    place = kept.folder ? "folder" : "browser";
    write(writesOf(engine), false);
  } catch (error) {
    if (isBroken(error)) throw error;
    why = `The last project could not be opened: ${whatOf(error)}`;
    engine.open(filesOf(EMPTY));
    keep(engine);
  }
  return { outline: JSON.parse(engine.ask(OUTLINE)), why, browser };
}

/** The picture and the numbers of the same moment. */
function look(engine: Engine, { scene, camera, eye, flicks, placements }: View): string {
  const from = eye && JSON.stringify(eye);
  const shown: Omit<Look, "where"> = JSON.parse(engine.showScene(scene, camera, flicks, from));
  return JSON.stringify({ ...shown, where: where(engine, placements, flicks) } satisfies Look);
}

function lookFilm(engine: Engine, { film, n, placements }: FilmView): string {
  near = placements;
  // Whoever asks cannot know how far it has come.
  const at = playing?.playing && playing.film === film ? playing.at : n;
  return JSON.stringify(placed(engine, JSON.parse(engine.showFilm(film, at))));
}

function placed(engine: Engine, look: Omit<FilmLook, "where"> | null): FilmLook | null {
  return look && { ...look, where: where(engine, near, look.t) };
}

/** Goes on with the film at the next picture of the screen, as long as it plays. */
function wait(): void {
  if (due || !playing?.playing) return;
  due = true;
  requestAnimationFrame(playOn);
}

function playOn(now: number): void {
  due = false;
  if (!engine || !playing?.playing) return;
  if (drawing) {
    wait();
    return;
  }
  try {
    const text = engine.playOn(now);
    if (text) {
      const { look, ...said }: PlayState & { look: FilmLook | null } = JSON.parse(text);
      playing = said;
      self.postMessage({ ...said, look: placed(engine, look) } satisfies Played);
    }
  } catch (error) {
    const said = { ...playing, playing: false };
    playing = said;
    const why = whatOf(error);
    self.postMessage(isBroken(error) ? { broken: why } : { ...said, look: null, why });
  }
  wait();
}

function where(engine: Engine, placements: string[], t: number): Look["where"] {
  const all = placements.map((placement) => {
    const question = { name: "where", args: { placement, t } };
    return [placement, JSON.parse(engine.ask(JSON.stringify(question)))];
  });
  return Object.fromEntries(all);
}

const whatOf = (error: unknown) => (error instanceof Error ? error.message : String(error));

/** The engine stopped in the middle of something. What it left behind can be anything. */
const isBroken = (error: unknown) => error instanceof WebAssembly.RuntimeError;

function tell(what: Answer | Lost | Played, transfer: Transferable[] = []): void {
  self.postMessage(what, { transfer });
}

// One after another, so that answers come back in the order of the asks.
let last: Promise<void> = Promise.resolve();
self.onmessage = ({ data }: MessageEvent<Ask | Alone>) => {
  if (data.do === "alone") {
    [saver, browser, place] = [undefined, false, "nowhere"];
    for (const told of waiting.splice(0)) told(undefined);
    return;
  }
  last = last.then(async () => {
    let answer: Answer | Lost;
    try {
      answer = { ok: true, ...(await handle(data)), sent };
    } catch (error) {
      const why = whatOf(error);
      answer = isBroken(error) ? { broken: why } : { ok: false, why };
    }
    tell(answer, "small" in answer && answer.small ? [answer.small.points.buffer] : []);
  });
};
