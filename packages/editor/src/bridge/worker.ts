import init, { Engine, Files, newProject, Video } from "../../wasm/kino.js";
import { chooseCodec } from "./codec.ts";
import type { Write } from "./disk.ts";
import { EMPTY } from "./empty.ts";
import { type Film, makePictures, makeVideo, ZIP } from "./export.ts";
import type {
  Alone,
  Answer,
  Answers,
  Ask,
  Exported,
  Exporting,
  Exports,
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
  SceneView,
  SmallPicture,
  Tell,
  Told,
  Views,
} from "./messages.ts";
import type { Rate } from "./time.ts";

/** When nothing was done for so long, in milliseconds, the engine writes the files. */
const REST = 2000;

const OUTLINE = '{"name":"project.outline"}';
const VIEWS = '{"name":"engine.views"}';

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
/** What plays, as the engine said it last. */
let playing: PlayState | undefined;
/** Whether its first picture is still to come. */
let begins = false;
/** Whether the next picture of the screen is waited for. Two who do that would draw twice. */
let due = false;
/** Whether the engine draws a picture for somebody else than the screen. Nobody can call it then. */
let drawing = false;
/** The film that is made into a file, and what stops that. */
let exporting: { id: number; stop: AbortController } | undefined;
/** The placements that somebody wants to know the place of. */
let near: string[] = [];

type Handled = { value: string; views?: Views; small?: SmallPicture };

/** A graphics card that was lost is only back after a moment. */
async function begin(patience: number): Promise<Engine> {
  const until = performance.now() + patience;
  for (;;) {
    try {
      return await Engine.start();
    } catch (error) {
      if (performance.now() >= until) throw error;
      await new Promise((again) => setTimeout(again, 200));
    }
  }
}

async function handle(ask: Ask): Promise<Handled> {
  if (ask.do === "start") {
    await listen(ask.saver, ask.lock);
    await init();
    engine = await begin(ask.patience);
    engine.cardLost().then((lost) => self.postMessage({ lost } satisfies Lost));
    return { value: "" };
  }
  if (!engine) throw new Error("the engine has not started");
  if (ask.do === "addView") {
    engine.addView(JSON.stringify(ask.view), ask.canvas);
    return { value: "" };
  }
  if (ask.do === "dropView") {
    engine.dropView(ask.id);
    return { value: "" };
  }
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
    if ("at" in said) {
      playing = said;
      begins = said.playing;
    }
    wait();
    return { value };
  }
  if (ask.do === "smallPicture") {
    drawing = true;
    const drawn = await engine.smallPicture(JSON.stringify(ask.of), ask.known).finally(() => {
      drawing = false;
    });
    if (!drawn) return { value: "" };
    const [print, width, height, bytes] = drawn;
    const points = bytes as Uint8Array<ArrayBuffer>;
    return { value: "", small: { print, width, height, points } };
  }
  if (ask.do === "export") return { value: JSON.stringify(await startExport(engine, ask)) };
  if (ask.do === "stopExport") {
    if (exporting?.id === ask.id) {
      exporting.stop.abort();
      exporting = undefined;
    }
    return { value: "" };
  }

  // Another size empties the canvas. Nobody sees that when the picture follows at once.
  if (ask.views) engine.setViews(JSON.stringify(ask.views));
  let value = "";
  if (ask.do === "look") value = look(engine, ask);
  else if (ask.do === "lookFilm") value = lookFilm(engine, ask, ask.views !== undefined);
  else if (ask.do === "showSample") engine.showSample(ask.flicks);
  else engine.show(ask.flicks);
  return { value, views: JSON.parse(engine.ask(VIEWS)) };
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
function look(engine: Engine, { scene, camera, eye, flicks, placements }: SceneView): string {
  const from = eye && JSON.stringify(eye);
  const shown: Omit<Look, "where"> = JSON.parse(engine.showScene(scene, camera, flicks, from));
  return JSON.stringify({ ...shown, where: where(engine, placements, flicks) } satisfies Look);
}

function lookFilm(engine: Engine, { film, n, placements }: FilmView, resized: boolean): string {
  near = placements;
  const plays = playing?.playing && playing.film === film;
  // The first picture comes by itself, and would only come later after another one of the same.
  if (plays && begins && !resized) return "null";
  // Whoever asks cannot know how far it has come.
  const at = plays && playing ? playing.at : n;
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
    // While a film is exported something is always drawn, so this has to stand in the row too.
    due = true;
    inTurn(async () => playOn(now));
    return;
  }
  try {
    const text = engine.playOn(now);
    if (text) {
      begins = false;
      const { look, ...said }: PlayState & { look: FilmLook | null } = JSON.parse(text);
      playing = said;
      const views: Views = JSON.parse(engine.ask(VIEWS));
      self.postMessage({ ...said, look: placed(engine, look), views } satisfies Played);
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
  if (placements.length === 0) return {};
  // Once for all of them, because a drag that goes on is done again for every question.
  const question = { name: "where", args: { placements, t } };
  const said: Answers["where"] = JSON.parse(engine.ask(JSON.stringify(question)));
  return "all" in said ? Object.fromEntries(said.all.map((one, at) => [placements[at], one])) : {};
}

const whatOf = (error: unknown) => (error instanceof Error ? error.message : String(error));

/** The engine stopped in the middle of something. What it left behind can be anything. */
const isBroken = (error: unknown) => error instanceof WebAssembly.RuntimeError;

function tell(what: Answer | Lost | Played, transfer: Transferable[] = []): void {
  self.postMessage(what, { transfer });
}

const no = (say: string, fix: string): Refused => ({ refused: { code: "badValue", say, fix } });

/** Begins to make a file of a film as it is now. What is asked for after this changes nothing. */
async function startExport(
  engine: Engine,
  { id, film, width, height, as }: Extract<Ask, { do: "export" }>,
): Promise<Exports | Refused> {
  if (exporting) return no("a film is being exported already", "stop that one first");
  const { side }: { side: number } = JSON.parse(engine.ask('{"name":"engine.card"}'));
  if (Math.max(width, height) > side) {
    const say = `the graphics card makes up to ${side} points on a side, not ${width} × ${height}`;
    return no(say, "take a smaller size");
  }
  const kept = engine.export(film);
  const { frames } = kept;
  const cannot = (refused: Refused) => {
    kept.free();
    return refused;
  };
  if (frames === 0) return cannot(no("the film has no frames", "make one of its shots longer"));
  if (as === "pictures" && frames > ZIP.files) {
    const say = `a zip holds up to ${ZIP.files} pictures, and the film has ${frames}`;
    return cannot(no(say, "make a video"));
  }
  const rate = [...kept.rate] as Rate;
  const about: Film = { frames, rate, cuts: [...kept.cuts], size: [width, height] };
  const codec = as === "video" ? await chooseCodec(about.size, rate) : null;
  if (codec && "refused" in codec) return cannot(codec);

  const stop = new AbortController();
  const { signal } = stop;
  const mine = { id, stop };
  exporting = mine;
  const say = (what: { done: number } | Exported | { failed: string }) => {
    if (!signal.aborted) self.postMessage({ exporting: { id, ...what } } satisfies Exporting);
  };
  const draw = (n: number) =>
    inTurn(async () => {
      signal.throwIfAborted();
      drawing = true;
      const drawn = engine.pictureOf(kept, n, width, height, codec !== null);
      return (await drawn.finally(() => {
        drawing = false;
      })) as Uint8Array<ArrayBuffer>;
    });
  const way = { draw, done: (done: number) => say({ done }), signal };
  (async () => {
    if (!codec) return say(await makePictures(about, way));
    const mp4 = new Video(codec.name, codec.level, width, height, rate, frames);
    try {
      say(await makeVideo(about, codec, mp4, way));
    } finally {
      mp4.free();
    }
  })()
    .catch((error) => {
      if (isBroken(error)) tell({ broken: whatOf(error) });
      else say({ failed: whatOf(error) });
    })
    .finally(() => {
      if (exporting === mine) exporting = undefined;
      kept.free();
    });
  return { frames, codec: codec?.name ?? null };
}

// One after another, so that answers come back in the order of the asks.
let last: Promise<void> = Promise.resolve();

/** Does something with the engine when everything before it is done. */
function inTurn<T>(does: () => Promise<T>): Promise<T> {
  const done = last.then(does);
  last = done.then(
    () => {},
    () => {},
  );
  return done;
}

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
