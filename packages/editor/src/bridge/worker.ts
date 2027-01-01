import init, { type Card, Engine, Files, Pace, type Photo } from "../../wasm/kino.js";
import initMedia, { PhotoFile, Video } from "../../wasm/media.js";
import { BACK, WAITS } from "./card.ts";
import { EMPTY } from "./empty.ts";
import { newId } from "./id.ts";
import { Jobs, type Says, type Work } from "./jobs.ts";
import { sumOfAll } from "./keep/browser.ts";
import type { Write } from "./keep/disk.ts";
import { ZIP } from "./keep/zip.ts";
import { type Codec, tooLarge } from "./media/codec.ts";
import { type Film, MeasureWork, type Source, some, VideoWork } from "./media/export.ts";
import { type Into, type Photos, PicturesWork, PlainFile } from "./media/photos.ts";
import { type Between, type Needed, PictureWork, Reader } from "./media/pictures.ts";
import { SmallWork, type Wanted } from "./media/small.ts";
import { Sounding } from "./media/sounding.ts";
import { Mixing, type SoundsOf, SoundWork } from "./media/sounds.ts";
import { lookOver } from "./media/whole.ts";
import type {
  Alone,
  Answer,
  Answers,
  Ask,
  Editing,
  FilmLook,
  FilmView,
  Heard,
  InTheWay,
  Kept,
  LastOne,
  Look,
  Lost,
  Marked,
  News,
  Part,
  PartOfFilm,
  Played,
  PlayState,
  ProjectFile,
  Refused,
  SceneView,
  Sounded,
  Speaks,
  Tell,
  Told,
  Turned,
  Usual,
  Views,
} from "./messages.ts";
import { type Rate, startOf } from "./time.ts";

/** How long a film waits before it looks again whether its pictures are read. */
const SOON = 50;
/** So long after a project was opened its files are looked at, and so long after somebody wanted
 * something. */
const REST = { opened: 1000, wanted: 200 };
/** About so long a card draws at a frame of a file before others have their turn. */
const BIT = 16;
/** So often within so many milliseconds is often for a graphics card to go away. */
const OFTEN = { times: 3, within: 60_000 };
/** When something failed because of the card, that is known at most so much later. */
const HEARD = 1000;
/** A browser that lost its card may never tell of the next picture of the screen again. When none
 * came for so long, the film goes on without, and looks this often whether it is time. */
const LATE = 250;
const OFTEN_ENOUGH = 8;

const OUTLINE = '{"name":"project.outline"}';
const VIEWS = '{"name":"engine.views"}';

let engine: Engine | undefined;
/** What is heard while a film plays. */
const sounding = new Sounding({
  sounds: (film) => {
    try {
      return engine && soundsOf(engine, { film }, true);
    } catch (error) {
      if (isBroken(error)) throw error;
      // There is no such film any more, or nothing of it.
      return undefined;
    }
  },
  course: () => (engine && JSON.parse(engine.course())) ?? undefined,
  beginAt: (device) => engine?.beginAt(device),
  part: () => needMedia(),
  lost: () => tell({ needs: "speaker" }),
});
/** The way to the one who saves, and who waits for its answers. */
let saver: MessagePort | undefined;
const waiting: ((told: Told | undefined) => void)[] = [];
/** How much it was told. */
let sent = 0;
/** Grows with every command and project, and what it was when the files were given out. */
let changes = 0;
let given = -1;
/** Whether the browser can keep projects, and where the open one is. */
let browser = false;
let place: "browser" | "folder" | "nowhere" = "nowhere";
/** Who changes the open project, and how often another one was opened. */
let editing: Editing = "here";
let uses = 0;
/** Whether it is only a copy of what another page changes. Nothing of that is written. */
let isCopy = false;
/** What opening the project made of its history. It is written before the next thing that is. */
let held: Write[] = [];
let rest: ReturnType<typeof setTimeout> | undefined;
/** What plays, as the engine said it last. */
let playing: PlayState | undefined;
/** Whether its first picture is still to come. */
let begins = false;
/** Whether the next picture of the screen is waited for. Two who do that would draw twice. */
let due = false;
/** What goes on with the film when that never comes, and how long it waits before it does. */
let instead: ReturnType<typeof setTimeout> | undefined;
let patience = LATE;
/** Whether the card has to finish what it has. A film that plays waits meanwhile. */
let finishing = false;
/** Everything that takes long. It never keeps the engine while it waits. */
const jobs = new Jobs({
  tell: (jobs) => tell({ jobs }),
  made: (id, file) => tell({ made: { id, file } }),
  broke: (error) => {
    if (isBroken(error)) tell({ broken: whatOf(error) });
    return isBroken(error);
  },
  pace: () => new Pace(),
});
let small: { id: string; work: SmallWork } | undefined;
/** Which graphics card this is, counted from the first one, and since when it is there. */
const card = { n: 0, since: 0 };
/** Whether there is none right now. */
let away = false;
/** What waits for the card. A card that is gone may never answer. */
const waiters = new Set<() => void>();
/** When the last ones went away, and how often one was asked for in vain since then. */
let losses: number[] = [];
let tries = 0;
/** The views that the engine has. */
const shown = new Set<string>();
/** The jobs that read pictures for the open project. */
const reading = new Set<string>();
/** Files of projects that were left. Films of them that are not made yet still need these. */
let behind = new Map<string, Blob>();
/** The part that the page fetches for all of us, for whoever needs it. */
let media: PromiseWithResolvers<WebAssembly.Module> | undefined;
/** The pictures that could not be read because it did not come. */
const unread = new Set<string>();
/** Why it did not come. */
let noMedia: string | undefined;
/** How often somebody began to look whether the files are what they were. */
let looks = 0;
/** Whether a hand moves something right now. */
let dragging = false;
/** The placements that somebody wants to know the place of. They have a line around them. */
let near: string[] = [];

const ELSEWHERE = ["this project is being edited in another tab", "use project.editHere"] as const;
/** Why nothing can be done, and how that changes. */
const READ_ONLY: Record<Exclude<Editing, "here">, readonly [say: string, fix: string]> = {
  tab: ELSEWHERE,
  waiting: ELSEWHERE,
  taken: ["another tab took this project over", "use project.keepInBrowser or project.followOther"],
};

type Handled = { value: string; views?: Views };

/** There is no graphics card, or the browser does not give one now. */
class NoCard extends Error {}

async function begin(): Promise<Engine> {
  try {
    return await Engine.start();
  } catch (error) {
    throw isBroken(error) ? error : new NoCard(whatOf(error));
  }
}

/** How much is done for the pictures of files when nobody says anything. */
let forFiles = "{}";

function setUsual(engine: Engine, { usual, marks, worlds, work, files }: Usual): string {
  try {
    engine.setUsual(usual, marks, worlds, work);
    engine.setQuality(`{"files":${files}}`);
    forFiles = files;
    return "";
  } catch (error) {
    if (isBroken(error)) throw error;
    return whatOf(error);
  }
}

async function handle(ask: Ask): Promise<Handled> {
  if (ask.do === "start") {
    const held = await listen(ask.saver, ask.lock);
    await init();
    engine = await begin();
    // One that was kept here can be older than what the engine wants to know. Then it takes its own.
    setUsual(engine, ask.usual);
    listenToCard(engine);
    return { value: held ? "held" : "" };
  }
  if (!engine) throw new Error("the engine has not started");
  if (ask.do === "addView") {
    engine.addView(JSON.stringify(ask.view), ask.canvas);
    shown.add(ask.view.id);
    return { value: "" };
  }
  if (ask.do === "dropView") {
    await finish(engine);
    engine.dropView(ask.id);
    shown.delete(ask.id);
    return { value: "" };
  }
  if (ask.do === "create") {
    const { name, seed, commands, given } = ask;
    return { value: engine.newProject(name, seed, commands, given) };
  }
  if (ask.do === "setUsual") return { value: setUsual(engine, ask.usual) };
  if (ask.do === "openLast") return { value: JSON.stringify(await openLast(engine)) };
  if (ask.do === "openEarlier") {
    const { project, lose } = ask;
    return { value: (await openEarlier(engine, { project }, lose)) ?? "null" };
  }
  if (ask.do === "open") {
    const example = ask.example && browser ? await sumOfAll(ask.files) : undefined;
    const copy =
      example &&
      (await openEarlier(engine, { example }, ask.lose).catch((error) => {
        // Otherwise a new copy is as good.
        if (isBroken(error)) throw error;
      }));
    if (copy) return { value: copy };
    const why = await leave(engine);
    if (why && engine.touched() && !ask.lose) return { value: JSON.stringify(why) };
    // The files that its records name are there before it is.
    const { assets = [] } = ask;
    const told = assets.length > 0 ? await askSaver({ do: "bring", assets }) : undefined;
    if (told && "why" in told) throw new Error(told.why);
    const files = filesOf(ask.files);
    try {
      engine.open(files);
    } catch (error) {
      if (assets.length > 0) await askSaver({ do: "bring", assets: [] });
      throw error;
    } finally {
      files.free();
    }
    leaves(engine);
    keep(engine, example);
    return { value: engine.ask(OUTLINE) };
  }
  if (ask.do === "keep") {
    if (editing !== "here") {
      const [say, fix] = READ_ONLY[editing];
      return { value: JSON.stringify({ refused: { code: "readOnly", say, fix } }) };
    }
    const told = await askSaver({ do: "put", path: ask.path, bytes: ask.bytes });
    if (!told) throw new Error("the part that saves stopped");
    if ("why" in told) throw new Error(told.why);
    engine.pictureCame(ask.asset);
    tell({ again: "pictures" });
    return { value: "" };
  }
  if (ask.do === "openToSave") {
    const why = await leave(engine);
    const told = await askSaver({ do: "look", folder: ask.folder, again: ask.again });
    if (told && "why" in told) throw new Error(told.why);
    if (!told || !("files" in told)) throw new Error("the part that saves stopped");
    if (!engine.openToSave(filesOf(told.files), true, ask.lose || !why)) {
      return { value: JSON.stringify(why) };
    }
    leaves(engine);
    place = "folder";
    goesTo({ place, writes: writesOf(engine) });
    return { value: engine.ask(OUTLINE) };
  }
  if (ask.do === "keepInBrowser") {
    if (!browser) {
      const refused = no("this browser cannot keep projects", "open a folder to save in");
      return { value: JSON.stringify(refused) };
    }
    if (place !== "browser" || editing === "taken") {
      clearTimeout(rest);
      const told = await askSaver({ do: "bring", assets: "ours" });
      if (told && "why" in told) {
        return { value: JSON.stringify(no(told.why, "make room, or open an empty folder")) };
      }
      leaves(engine);
      // Nothing more goes to where it was: that may never work again.
      keep(engine);
      tellSaver({ do: "write", writes: [], files: [], run: true });
    }
    return { value: engine.ask(OUTLINE) };
  }
  if (ask.do === "run") {
    changes++;
    const answer = engine.run(ask.command);
    const { name }: { name: string } = JSON.parse(ask.command);
    if (name.startsWith("drag.") && !("refused" in JSON.parse(answer))) {
      drags(name === "drag.begin" || name === "drag.update");
    }
    if (playing?.playing) sounding.changed("project");
    const writes = writesOf(engine);
    const run = writes.length > 0;
    engine.tick(Date.now());
    write(writes, writesOf(engine), run);
    clearTimeout(rest);
    // In the row with the asks, so that it never comes in the middle of one.
    const running = engine;
    rest = setTimeout(() => {
      last = last.then(() => save(running)).catch((error) => tell({ broken: whatOf(error) }));
    }, engine.restsAfter());
    return { value: answer };
  }
  if (ask.do === "files") {
    given = changes;
    return { value: engine.files() };
  }
  if (ask.do === "exported") {
    if (given === changes) tellSaver({ do: "exported" });
    return { value: "" };
  }
  if (ask.do === "ask") return { value: engine.ask(ask.question) };
  if (ask.do === "askDrawn") {
    const drawn = engine;
    const draw = () => drawn.askDrawn(ask.question);
    // Without a card it says so.
    const value = (await unlessLost(draw)) ?? (await draw());
    // What it did not find is there when it is asked for again.
    readPictures(engine);
    return { value };
  }
  if (ask.do === "play") {
    const value = engine.play(ask.command);
    const said: PlayState | Refused = JSON.parse(value);
    if ("at" in said) {
      plays(said);
      begins = said.playing;
      sounding.changed("play");
    }
    wait();
    return { value };
  }
  if (ask.do === "drawSmall") {
    engine.setQuality(JSON.stringify({ small: ask.draws }));
    return { value: "" };
  }
  if (ask.do === "wantSmall") {
    wantSmall(engine, ask.all);
    return { value: "" };
  }
  if (ask.do === "addJob" || ask.do === "job") {
    const refused = ask.do === "job" ? jobs.do(ask.ask) : addJob(engine, ask);
    return { value: refused ? JSON.stringify(refused) : "" };
  }

  // Those that went away with a card come again.
  const views = ask.views?.filter(({ id }) => shown.has(id));
  if (ask.better || views?.some(({ size }) => size)) await finish(engine);
  // Another size empties the canvas. Nobody sees that when the picture follows at once.
  if (views?.length) engine.setViews(JSON.stringify(views));
  if (ask.better) engine.showBetter();
  let value = "";
  if (ask.do === "look") value = look(engine, ask);
  else if (ask.do === "lookFilm") value = lookFilm(engine, ask, ask.views !== undefined);
  else if (ask.do === "showSample") engine.showSample(ask.flicks);
  else engine.show(ask.flicks);
  return { value, views: JSON.parse(engine.ask(VIEWS)) };
}

/** Waits for the card, which can be lost when a canvas changes in the middle of a picture. */
async function finish(engine: Engine): Promise<void> {
  if (away) return;
  finishing = true;
  try {
    await orLost(engine.finished());
  } finally {
    finishing = false;
  }
}

function listenToCard(engine: Engine): void {
  card.n++;
  card.since = performance.now();
  engine.cardLost().then((why) => goOnWithout(engine, why));
}

/**
 * Goes on without a graphics card until there is another one. Commands are done, and what needs a
 * picture waits or says so.
 */
async function goOnWithout(engine: Engine, why: string): Promise<void> {
  const now = performance.now();
  losses = [...losses.filter((at) => now - at < OFTEN.within), now];
  if (now - card.since > BACK) tries = 0;
  away = true;
  for (const leave of waiters) leave();
  waiters.clear();
  haveToWait();
  let next: Card | undefined;
  for (let said = why; !next; ) {
    const wait = WAITS[Math.min(tries++, WAITS.length - 1)] ?? 0;
    tell({ cardIs: { gone: said, wait } });
    if (wait > 0) await new Promise((later) => setTimeout(later, wait));
    next = await Engine.openCard().catch((error) => {
      if (isBroken(error)) tell({ broken: whatOf(error) });
      said = whatOf(error);
      return undefined;
    });
  }
  const came = next;
  // In the row with the asks, so that it never comes in the middle of one.
  last = last.then(() => {
    engine.takeCard(came);
    shown.clear();
    for (const id of reading) jobs.drop(id);
    reading.clear();
    away = false;
    const often = losses.length >= OFTEN.times;
    if (often) losses = [];
    haveToWait();
    tell({ cardIs: { back: true, often } });
    listenToCard(engine);
    wait();
  });
}

/** The same, or nothing when the graphics card goes away before. */
function orLost<T>(does: Promise<T>): Promise<T | undefined> {
  return new Promise((resolve, reject) => {
    const leave = () => resolve(undefined);
    if (away) leave();
    waiters.add(leave);
    does.then(resolve, reject).finally(() => waiters.delete(leave));
  });
}

/** Whether the graphics card went away since it was the `n`th one. */
async function wasLost(n: number): Promise<boolean> {
  if (!away && card.n === n) await new Promise((later) => setTimeout(later, HEARD));
  return away || card.n !== n;
}

/** Gives nothing when it failed because the card went away. */
async function unlessLost<T>(draw: () => Promise<T>): Promise<T | undefined> {
  const { n } = card;
  try {
    return await orLost(draw());
  } catch (error) {
    if (isBroken(error) || !(await wasLost(n))) throw error;
    return undefined;
  }
}

/** Says to everything that takes long why it cannot go on now, if it cannot. */
function haveToWait(): void {
  if (away) jobs.waits = "the graphics card is coming back";
  else jobs.waits = playing?.playing ? "the film is playing" : undefined;
}

function filesOf(all: ProjectFile[]): Files {
  const files = new Files();
  for (const { path, bytes } of all) files.add(path, bytes);
  return files;
}

/**
 * Gets to know the one who saves, and says whether it holds the lock. That is let go of when this
 * worker is gone, however. A browser that keeps nothing for this page refuses locks as well.
 */
function listen(port: MessagePort, lock: string): Promise<boolean> {
  saver = port;
  port.onmessage = ({ data }: MessageEvent<Told | Turned | undefined>) => {
    if (!data || !("uses" in data)) return waiting.shift()?.(data);
    // In the row with the asks, so that it never comes in the middle of one.
    last = last
      .then(() => turns(data))
      .catch((error) => tell({ broken: whatOf(error) }))
      .then(() => port.postMessage({ do: "turned" } satisfies Tell));
  };
  return new Promise((held) => {
    const hold = () => {
      held(true);
      return new Promise(() => {});
    };
    const ask = async () => navigator.locks.request(lock, hold);
    ask().catch(() => held(false));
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

function writesOf(engine: Engine): Write[] {
  const writes = engine.takeWrites() as Write[];
  return isCopy ? [] : writes;
}

/** Nobody waits for it: what was pressed is answered right away. */
function write(writes: Write[], files: Write[], run: boolean): void {
  if (writes.length + files.length === 0) return;
  tellSaver({ do: "write", writes: [...held, ...writes], files, run });
  held = [];
}

/** From here on everything goes there. */
function goesTo(how: Omit<Extract<Tell, { do: "use" }>, "do">): void {
  uses++;
  tellSaver({ do: "use", ...how });
  // It is the same project when it is only the turn of this page.
  if (how.place !== "turn") looksOver();
}

/** From here on the files of the open project are looked at, one after another. */
async function looksOver(): Promise<void> {
  if (!engine) return;
  const n = ++looks;
  const running = engine;
  // At once, because what was found in the project before says nothing about this one.
  const all: string[][] = JSON.parse(running.lookOver());
  const is = () => n === looks;
  const wait = (ms: number) => new Promise((later) => setTimeout(later, ms));
  const rest = async () => {
    while (is() && (asked > 0 || playing?.playing || dragging || !jobs.rests)) {
      await wait(REST.wanted);
    }
    return is();
  };
  await wait(REST.opened);
  try {
    await lookOver(all, {
      ...{ file: fileOf, rest },
      read: async () => new Reader(Promise.resolve(await needMedia())),
      found: (...what) => {
        if (running.lookedAt(...what)) tell({ again: "pictures" });
      },
    });
  } catch (error) {
    if (isBroken(error)) tell({ broken: whatOf(error) });
  }
}

/** Who changes the project from here on. What is being dragged is where it was. */
function edits(engine: Engine, now: Editing): void {
  editing = now;
  engine.setReadOnly(...(now === "here" ? [] : READ_ONLY[now]));
}

/** Another page changed the project or wants to, or it is the turn of this one. */
async function turns({ editing: now, files, uses: of }: Turned): Promise<void> {
  // What is about a project from before is old.
  if (!engine || of !== uses) return;
  if (!files) {
    const wasDragging = dragging;
    edits(engine, now);
    drags(false);
    if (wasDragging) tell({ opened: JSON.parse(engine.ask(OUTLINE)) });
    return;
  }
  await keepForExports(engine);
  const before = playing;
  try {
    if (now === "here") engine.takeOver(filesOf(files));
    else engine.openToSave(filesOf(files), false, true);
  } catch (error) {
    if (isBroken(error)) throw error;
    if (now === "here") tellSaver({ do: "comesNot", why: whatOf(error) });
    return;
  }
  // It goes on below, so nobody has to hear that it stopped.
  plays(undefined);
  leaves(engine, now);
  const writes = writesOf(engine);
  if (now === "here") goesTo({ place: "turn", writes });
  tell({ opened: JSON.parse(engine.ask(OUTLINE)) });
  if (before?.playing) goOn(engine, before);
}

/** Plays on after the project was read again, or says that it cannot. */
function goOn(engine: Engine, { film, at }: PlayState): void {
  const frames: Answers["film.frames"] = JSON.parse(
    engine.ask(JSON.stringify({ name: "film.frames", args: { film } })),
  );
  const play = (name: string, args: object): PlayState | Refused =>
    JSON.parse(engine.play(JSON.stringify({ name, args })));
  if ("fps" in frames && at < frames.frames) {
    play("play.seek", { film, t: startOf(at, frames.fps) });
    const said = play("play.toggle", { film });
    if ("at" in said) {
      plays(said);
      sounding.changed("play");
      begins = false;
      wait();
      return;
    }
  }
  tellStopped(engine, film, at);
}

/** What played before the project was opened does not play any more. */
function tellStopped(engine: Engine, film: string | null, at: number): void {
  const { from, to, again }: PlayState = JSON.parse(engine.ask('{"name":"play.state"}'));
  tell({ film, at, playing: false, missed: 0, rate: 0, from, to, again, look: null });
}

/**
 * What has to be written after a project of the browser was opened. Usually that is only its
 * history once more, but shorter. It is whole without that, and stays as somebody left it.
 */
function writesOfOpening(engine: Engine): Write[] {
  const writes = writesOf(engine);
  const ours = (path: unknown) => String(path).startsWith(".history/");
  const only = writes.every(([what, path, rest]) => {
    return what === "sync" || (ours(path) && (what !== "rename" || ours(rest)));
  });
  held = only ? writes : [];
  return only ? [] : writes;
}

/** Writes the files of the project now. */
function save(engine: Engine): void {
  engine.tick();
  write([], writesOf(engine), false);
  tell({ written: true });
}

/** Before another project is opened, everything of this one is saved. Says when it cannot be. */
async function leave(engine: Engine): Promise<InTheWay | undefined> {
  clearTimeout(rest);
  save(engine);
  const told = await askSaver({ do: "finish" });
  await keepForExports(engine);
  const saved = told && "failed" in told && !told.failed;
  return place === "nowhere" || !saved ? "unsaved" : undefined;
}

/** What films need that are not made yet stays. */
async function keepForExports(engine: Engine): Promise<void> {
  const files = new Map<string, Blob>();
  const needed: string[] = JSON.parse(engine.filesForExports());
  for (const path of new Set(needed)) {
    const file = behind.get(path) ?? (await fileOf(path).catch(() => undefined));
    if (file) files.set(path, file);
  }
  behind = files;
}

/**
 * Opens a project that is in the browser, or a copy of this example that nobody changed. Gives
 * the outline, or what is in the way, and nothing when there is no such project. One that is
 * open already is `"here"`, and an example then begins once more.
 */
async function openEarlier(
  engine: Engine,
  which: { project: string } | { example: string },
  lose: boolean,
): Promise<string | undefined> {
  const told = await askSaver({ do: "earlier", ...which });
  if (told && "why" in told) throw new Error(told.why);
  if (!told || !("earlier" in told)) throw new Error("the part that saves stopped");
  const { earlier } = told;
  if (earlier === "unknown") return undefined;
  if (earlier === "here") return "example" in which ? engine.ask(OUTLINE) : '"here"';
  const why = await leave(engine);
  if (why && engine.touched() && !lose) {
    tellSaver({ do: "drop" });
    return JSON.stringify(why);
  }
  try {
    engine.openToSave(filesOf(earlier), false, true);
  } catch (error) {
    tellSaver({ do: "drop", why: whatOf(error) });
    throw error;
  }
  leaves(engine, told.editing);
  place = "browser";
  goesTo({ place: "earlier", writes: writesOfOpening(engine) });
  return engine.ask(OUTLINE);
}

/** One of the files next to the records of the open project. It is not read yet. */
async function fileOf(path: string): Promise<Blob | undefined> {
  const told = await askSaver({ do: "file", path });
  if (told && "why" in told) throw new Error(told.why);
  return told && "file" in told ? told.file : undefined;
}

/** Puts a project that was just opened into a new place in the browser, when it has any. */
function keep(engine: Engine, example?: string): void {
  place = browser ? "browser" : "nowhere";
  if (browser) engine.openToSave(new Files(), true, true);
  goesTo({ place: browser ? "new" : "nowhere", writes: writesOf(engine), example });
}

/** Goes on with what is saved. Gives nothing when there is no place to save anything in. */
async function openLast(engine: Engine): Promise<LastOne | null> {
  uses++;
  const told = await askSaver({ do: "last" });
  if (told && "why" in told) throw new Error(told.why);
  const kept: Kept | undefined = told && "kept" in told ? told.kept : undefined;
  if (!kept) return null;
  browser = kept.browser;
  let why = kept.why;
  try {
    engine.openToSave(filesOf(kept.files), false, true);
    place = kept.folder ? "folder" : "browser";
    edits(engine, kept.editing);
    isCopy = kept.editing === "tab" || kept.editing === "waiting";
    write([], kept.folder ? writesOf(engine) : writesOfOpening(engine), false);
  } catch (error) {
    if (isBroken(error)) throw error;
    why = `The last project could not be opened: ${whatOf(error)}`;
    engine.open(filesOf(EMPTY));
    keep(engine);
  }
  askSaver({ do: "opened" });
  looksOver();
  const fresh = kept.files.length === 0 && !kept.why;
  return { outline: JSON.parse(engine.ask(OUTLINE)), why, browser, fresh };
}

function mark(engine: Engine, { placements, layer, paths = false, onion }: Marked) {
  const { count = 0, every = 0 } = onion ?? {};
  engine.mark(placements.join(" "), layer, paths, count, every);
}

/** The picture and the numbers of the same moment. */
function look(engine: Engine, view: SceneView): string {
  const { scene, film, camera, eye, flicks, placements } = view;
  const from = eye && JSON.stringify(eye);
  engine.chooseFilm(film);
  mark(engine, view);
  const shown: Omit<Look, "where"> = JSON.parse(engine.showScene(scene, camera, flicks, from));
  return JSON.stringify({ ...shown, where: where(engine, placements, flicks) } satisfies Look);
}

function lookFilm(engine: Engine, view: FilmView, resized: boolean): string {
  const { film, n, camera, placements } = view;
  near = placements;
  mark(engine, view);
  const plays = playing?.playing && playing.film === film;
  // The next picture comes by itself, and would only come later after another one of this.
  if (plays && !resized) {
    engine.showSoon();
    return "null";
  }
  // Whoever asks cannot know how far it has come.
  const at = plays && playing ? playing.at : n;
  return JSON.stringify(
    placed(engine, JSON.parse(engine.showFilm(film, at, plays ? undefined : camera))),
  );
}

function placed(engine: Engine, look: Omit<FilmLook, "where"> | null): FilmLook | null {
  return look && { ...look, where: where(engine, near, look.t, look.shot) };
}

/** Goes on with the film at the next picture of the screen, as long as it plays. */
function wait(): void {
  if (!playing?.playing) return;
  if (!due) {
    due = true;
    requestAnimationFrame((now) => {
      due = false;
      clearTimeout(instead);
      instead = undefined;
      patience = LATE;
      playOn(now);
    });
  }
  if (card.n > 1) {
    instead ??= setTimeout(() => {
      instead = undefined;
      patience = OFTEN_ENOUGH;
      playOn(performance.now());
    }, patience);
  }
}

function playOn(now: number): void {
  if (!engine || !playing?.playing) return;
  // Its first picture is there while the card and its sounds are made ready.
  if (finishing) {
    wait();
    return;
  }
  try {
    if (!begins && !engine.rehearsed(now)) {
      sounding.waitsLonger();
      wait();
      return;
    }
    if (!begins && sounding.waits()) {
      wait();
      return;
    }
    const text = engine.playOn(now);
    if (text) {
      begins = false;
      const { look, ...said }: PlayState & { look: FilmLook | null } = JSON.parse(text);
      plays(said);
      if (!said.playing) sounding.changed("play");
      const views: Views = JSON.parse(engine.ask(VIEWS));
      self.postMessage({ ...said, look: placed(engine, look), views } satisfies Played);
      readPictures(engine);
    }
  } catch (error) {
    const said = { ...playing, playing: false, rate: 0 };
    plays(said);
    if (!isBroken(error)) sounding.changed("play");
    const why = whatOf(error);
    self.postMessage(isBroken(error) ? { broken: why } : { ...said, look: null, why });
  }
  wait();
}

function where(engine: Engine, placements: string[], t: number, shot?: string): Look["where"] {
  if (placements.length === 0) return {};
  // Once for all of them, because a drag that goes on is done again for every question.
  const question = { name: "where", args: { placements, t, shot } };
  const said: Answers["where"] = JSON.parse(engine.ask(JSON.stringify(question)));
  return "all" in said ? Object.fromEntries(said.all.map((one, at) => [placements[at], one])) : {};
}

const whatOf = (error: unknown) => (error instanceof Error ? error.message : String(error));

/** The engine stopped in the middle of something. What it left behind can be anything. */
const isBroken = (error: unknown) => error instanceof WebAssembly.RuntimeError;

function tell(what: Answer | Lost | Played | News, transfer: Transferable[] = []): void {
  self.postMessage(what, { transfer });
}

const no = (say: string, fix: string): Refused => ({ refused: { code: "badValue", say, fix } });

/** Puts a film as it is now into the row. What is asked for after this changes nothing in it. */
function addJob(engine: Engine, ask: Extract<Ask, { do: "addJob" }>): Refused | undefined {
  if (!("width" in ask)) return addSounds(engine, ask);
  const { id, title, film, width, height, as, shots, from, to } = ask;
  const { how = { bits: 0, noise: 1, codec: "any" }, kind = { open: false, deep: false } } = ask;
  const { side }: { side: number } = JSON.parse(engine.ask('{"name":"engine.card"}'));
  // Pictures are drawn in parts.
  const isVideo = (as === "measure" ? ask.of : as) === "video";
  if (isVideo && Math.max(width, height) > side) {
    const say = `a video cannot be ${width} × ${height}: ${tooLarge(side)}`;
    return no(say, "take a smaller size");
  }
  // Now it can come again.
  readAgain();
  engine.setQuality(JSON.stringify({ files: ask.draws }));
  const kept = engine.export(film, shots, from, to);
  // What is measured from now on is in the picture that files usually have.
  engine.setQuality(`{"files":${forFiles}}`);
  const { frames, tape, title: called } = kept;
  const cannot = (refused: Refused) => {
    kept.free();
    return refused;
  };
  if (frames === 0) return cannot(no("the film has no frames", "make one of its shots longer"));
  if (as === "pictures" && !ask.folder && frames > ZIP.files) {
    const say = `a zip holds up to ${ZIP.files} pictures, and these are ${frames}`;
    return cannot(no(say, "make a video, or put them into a folder"));
  }
  const rate = [...kept.rate] as Rate;
  const { count, at } = as === "measure" ? some(frames) : { count: frames, at: (n: number) => n };
  const about: Film = {
    ...{ frames: count, rate, cuts: [...kept.cuts], parts: [...kept.parts] },
    size: [width, height],
  };
  // Of a frame that is the mean of many pictures only some are drawn at a time, so that nobody who
  // works meanwhile waits for all of them.
  let [begun, many] = [-1, 1];
  const drawMore = async (n: number, draw: (many: number) => boolean) => {
    const since = performance.now();
    const isWhole = draw(many);
    begun = isWhole ? -1 : n;
    if (isWhole) return true;
    await engine.finished();
    const took = performance.now() - since;
    if (took > BIT) many = Math.max(1, many >> 1);
    else if (took < BIT / 3) many = Math.min(1024, many * 2);
    return false;
  };
  const both = {
    ready: async (nth: number) => {
      const n = at(nth);
      if (n === begun) return true;
      await orLost(engine.settled());
      if (engine.isReady(kept, n, width, height)) {
        // To go on without them would give a file that only looks finished.
        const no = noMedia;
        const why = no && kept.notShown().find((one) => one.includes(no));
        if (why) throw new Error(why);
        return true;
      }
      readPictures(engine);
      await new Promise((later) => setTimeout(later, SOON));
      return false;
    },
    notShown: () => kept.notShown(),
  };
  const source: Source = {
    ...both,
    draw: async (nth) => {
      const n = at(nth);
      const size = new Uint32Array([width, height]);
      const draw = (many: number) => engine.drawMore(kept, n, size, many);
      const isWhole = await unlessLost(() => drawMore(n, draw));
      if (isWhole === undefined) begun = -1;
      return isWhole ? unlessLost(() => engine.pictureOf(kept, n, width, height)) : undefined;
    },
    card: () => card.n,
    wasLost,
    free: () => kept.free(),
  };
  /** The frame that is drawn in parts, and how much of that is there. */
  let photo: { n: number; is: Photo } | undefined;
  let sofar = [0, 1] as [done: number, all: number];
  const photoOf = (n: number) => {
    if (photo?.n !== n) {
      photo?.is.free();
      photo = undefined;
      photo = { n, is: engine.photo(kept, n, width, height, kind.open, kind.deep) };
    }
    return photo.is;
  };
  const photos: Photos = {
    notShown: both.notShown,
    parts: async (nth) => {
      if (!(await both.ready(nth))) return undefined;
      const is = await unlessLost(async () => photoOf(at(nth)));
      if (!is) return undefined;
      const [across = 1, down = 1] = is.parts;
      sofar = [0, across * down];
      return [across, down];
    },
    part: async (nth, which) => {
      // The card can be another one since, which has no pictures yet.
      if (!(await both.ready(nth))) return undefined;
      const [n, is] = [at(nth), photoOf(at(nth))];
      const draw = (many: number) => engine.drawPart(kept, is, which, many);
      const isWhole = await unlessLost(() => drawMore(n, draw));
      if (isWhole === undefined) begun = -1;
      const piece = isWhole ? await unlessLost(() => engine.partOf(kept, is, which)) : undefined;
      if (piece) sofar[0] = which + 1;
      return piece;
    },
    free: () => {
      photo?.is.free();
      kept.free();
    },
  };
  const part = () => {
    const [done, all] = isVideo ? [0, 1] : sofar;
    return Math.min(1, (done + engine.partDrawn()) / all);
  };
  const add = (make: (says: Says) => Work) =>
    jobs.add({ id, kind: "export", title, total: count }, make);
  const pictures = (into: Into) => (says: Says) => {
    let isPlain = false;
    const open = async () => {
      try {
        if (!isPlain) await initMedia({ module_or_path: await needMedia() });
      } catch (error) {
        if (kind.open || kind.deep) throw error;
        isPlain = true;
      }
      if (isPlain) return new PlainFile(width, height, kind.quality);
      return new PhotoFile(width, height, kind.open, kind.deep, kind.quality);
    };
    return new PicturesWork(about, photos, says, [open, kind, into]);
  };
  if (as === "look" || as === "photo") return void add(pictures("one"));
  const measures = (make: (says: Says) => Work) => (says: Says) =>
    as === "measure" ? new MeasureWork([frames, count], says, make, part) : make(says);
  if (as === "pictures" || ask.of === "pictures") {
    const { folder, called } = ask;
    const name = `${[kept.title, called].filter(Boolean).join(" ")}-pictures`;
    return void add(measures(pictures(folder ? { folder, name } : "zip")));
  }
  const all = as === "video" ? soundsOf(engine, ask, false) : undefined;
  const sounds = all?.files.size ? all : undefined;
  const into = how.sound === "FLAC" ? "flac" : (`${how.noise}` as const);
  const open = async ({ name, level }: Codec) => {
    await initMedia({ module_or_path: await needMedia() });
    const list = sounds?.list;
    return new Video(name, level, width, height, rate, count, list, into, tape, called);
  };
  const mix = sounds && (() => new Mixing(sounds, new Reader(needMedia()), into));
  add(measures((says) => new VideoWork(about, source, says, how, open, mix)));
}

/**
 * What is heard in a film or a part of it as it is now, and the files for that. Only who listens
 * here hears some tracks alone.
 */
function soundsOf(
  engine: Engine,
  { film, shots, from, to }: PartOfFilm,
  listens: boolean,
): SoundsOf {
  const [list, paths] = engine.soundList(film, listens, shots, from, to);
  // Asked for at once, because another project can be open by the time they are needed.
  const find = async (all: string[]) => {
    for (const path of all) {
      const file = await fileOf(path).catch(() => undefined);
      if (file) return file;
    }
  };
  return { list, files: new Map(paths.map(([hash = "", ...all]) => [hash, find(all)])) };
}

function addSounds(
  engine: Engine,
  { id, title, as, ...part }: { id: string; title: string } & Sounded,
): Refused | undefined {
  const sounds = soundsOf(engine, part, as === "listen");
  jobs.add({ id, kind: "export", title, total: 0 }, (says) => {
    const into = as === "flac" ? ".flac" : ".wav";
    return new SoundWork(sounds, says, into, () => new Reader(needMedia()));
  });
  return undefined;
}

/** Whoever asks while it is on its way gets the same one, and hears the same when it fails. */
function needMedia(): Promise<WebAssembly.Module> {
  if (!media) {
    media = Promise.withResolvers();
    tell({ needs: "media" });
  }
  return media.promise;
}

function mediaCame({ module, why }: Part): void {
  if (!module) {
    media?.reject(new Error(why));
    [media, noMedia] = [undefined, why];
    return;
  }
  media ??= Promise.withResolvers();
  media.resolve(module);
  if (readAgain()) tell({ again: "pictures" });
}

/** The pictures that could not be read count as new ones. Gives whether there were any. */
function readAgain(): boolean {
  const any = unread.size > 0;
  for (const asset of unread) engine?.pictureCame(asset);
  unread.clear();
  return any;
}

/** Puts the pictures into the row that the engine turned out to need. Everything waits for them. */
function readPictures(engine: Engine): void {
  const all: Needed[] = JSON.parse(engine.takeWanted());
  // Asked for once, or many pictures would wait for a slow connection one after another. When
  // somebody asks again after it did not come, that counts.
  let part: Promise<WebAssembly.Module> | undefined;
  const how: Omit<Between, "read"> = {
    file: async (path) => (await fileOf(path)) ?? behind.get(path),
    // Without that it only takes longer the next time.
    keep: (path, bytes) => void askSaver({ do: "put", path, bytes }),
    starts: (key, line) => engine.pictureStarts(key, line),
    rows: (key, level, first, bytes) => void engine.pictureRows(key, level, first, bytes),
    wrong: (key, path, sum) => engine.pictureIsWrong(key, path, sum),
    ends: (key, why) => {
      engine.pictureEnds(key, why);
      tell({ again: "pictures" });
    },
    stops: (key) => {
      engine.pictureStops(key);
      tell({ again: "pictures" });
    },
  };
  for (const one of all) {
    const title = `Read ${one.name || "a picture"}`;
    const about = { id: newId("jb"), kind: "import", title, total: 0 } as const;
    reading.add(about.id);
    const read = () => {
      part = media?.promise ?? part ?? needMedia();
      const its = part.catch((error) => {
        unread.add(one.asset);
        throw error;
      });
      return new Reader(its);
    };
    jobs.add(about, (says) => new PictureWork(one, says, { ...how, read }), true);
  }
}

/** Small pictures go before everything else in the row. */
function wantSmall(engine: Engine, all: Wanted[]): void {
  if (!small || !jobs.has(small.id)) {
    const id = newId("jb");
    const make = (says: Says) => {
      const work = new SmallWork(says, (one) => drawSmall(engine, one));
      small = { id, work };
      return work;
    };
    jobs.add({ id, kind: "small", title: "Small pictures", total: 0 }, make, true);
    jobs.hold(id, dragging);
  }
  small?.work.want(all);
}

async function drawSmall(engine: Engine, one: Wanted): Promise<(() => void) | undefined> {
  const { of, known } = one;
  await orLost(engine.settled());
  const { n } = card;
  const drawn = await unlessLost(() => engine.smallPicture(JSON.stringify(of), known));
  if (away || card.n !== n) return undefined;
  readPictures(engine);
  if (!drawn) return () => tell({ small: { of } });
  const [print, width, height, points] = drawn;
  const picture = { print, width, height, points };
  return () => tell({ small: { of, picture } }, [points.buffer]);
}

/** While a hand moves something no small picture begins. */
function drags(now: boolean): void {
  dragging = now;
  if (small) jobs.hold(small.id, now);
}

/** Another project is open, or the same one was read again. */
function leaves(engine: Engine, now: Editing = "here"): void {
  edits(engine, now);
  isCopy = now !== "here";
  changes++;
  held = [];
  // Also when it began to play after the page asked for another project.
  if (playing?.playing) tellStopped(engine, playing.film, playing.at);
  plays(undefined);
  sounding.changed("project");
  dragging = false;
  if (small) jobs.drop(small.id);
  for (const id of reading) jobs.drop(id);
  reading.clear();
}

function plays(now: PlayState | undefined): void {
  playing = now;
  haveToWait();
}

// One after another, so that answers come back in the order of the asks.
let last: Promise<void> = Promise.resolve();

/** How many asks have no answer yet. */
let asked = 0;

self.onmessage = ({ data }: MessageEvent<Ask | Alone | Heard | Speaks | Part>) => {
  if (data.do === "part") return mediaCame(data);
  if (data.do === "heard") {
    engine?.heard(data.device ?? undefined, data.at - performance.timeOrigin);
    sounding.heard(data);
    return;
  }
  if (data.do === "speaks") {
    sounding.speaks(data.speaker);
    return;
  }
  if (data.do === "alone") {
    [saver, browser, place] = [undefined, false, "nowhere"];
    for (const told of waiting.splice(0)) told(undefined);
    return;
  }
  asked++;
  jobs.busy = true;
  last = last.then(async () => {
    let answer: Answer | Lost;
    try {
      answer = { ok: true, ...(await handle(data)), sent };
      if (engine) readPictures(engine);
    } catch (error) {
      const why = whatOf(error);
      const card = error instanceof NoCard;
      answer = isBroken(error) ? { broken: why } : { ok: false, why, card };
    }
    tell(answer);
    asked--;
    if (asked === 0) jobs.busy = false;
  });
};
