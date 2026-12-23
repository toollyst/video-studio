import init, { Engine, Files, newProject } from "../../wasm/kino.js";
import { FolderDisk, type Write } from "./disk.ts";
import type {
  Answer,
  Ask,
  FilmLook,
  FilmView,
  Look,
  Lost,
  ProjectFile,
  Saved,
  Saving,
  Size,
  View,
} from "./messages.ts";

/** When nothing was done for so long, in milliseconds, the engine writes the files. */
const REST = 2000;

const OUTLINE = '{"name":"project.outline"}';

let engine: Engine | undefined;
/** The folder everything is saved in, when there is one. */
let disk: FolderDisk | undefined;
let rest: ReturnType<typeof setTimeout> | undefined;
/** The size that was wanted last, which can be more than what the card can do. */
let wanted = "";

async function handle(ask: Ask): Promise<{ value: string; size?: Size }> {
  if (ask.do === "start") {
    await init();
    engine = await Engine.start(ask.canvas);
    engine.cardLost().then((lost) => self.postMessage({ lost } satisfies Lost));
    return { value: "" };
  }
  if (!engine) throw new Error("the engine has not started");
  if (ask.do === "create") return { value: newProject(ask.project) };
  if (ask.do === "open") {
    if (engine.unsaved() && !ask.lose) return { value: "null" };
    await leave(engine);
    const files = filesOf(ask.files);
    engine.open(files);
    files.free();
    disk = undefined;
    say({ state: "none" });
    return { value: engine.ask(OUTLINE) };
  }
  if (ask.do === "openToSave") {
    await leave(engine);
    const next = new FolderDisk(ask.folder, say);
    if (!engine.openToSave(filesOf(await next.read()), ask.lose)) return { value: "null" };
    disk = next;
    const writes = engine.takeWrites() as Write[];
    if (writes.length === 0) say({ state: "saved" });
    disk.write(writes);
    return { value: engine.ask(OUTLINE) };
  }
  if (ask.do === "run") {
    const answer = engine.run(ask.command);
    save(engine);
    clearTimeout(rest);
    rest = setTimeout(save, REST, engine);
    return { value: answer };
  }
  if (ask.do === "ask") return { value: engine.ask(ask.question) };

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

function say(saving: Saving): void {
  self.postMessage({ saving } satisfies Saved);
}

/** Nobody waits for it: what was pressed is answered right away. */
function save(engine: Engine): void {
  engine.tick(Date.now());
  disk?.write(engine.takeWrites() as Write[]);
}

/** Before another project is opened, everything of this one has to be saved. */
async function leave(engine: Engine): Promise<void> {
  clearTimeout(rest);
  engine.tick();
  disk?.write(engine.takeWrites() as Write[]);
  await disk?.finish();
}

/** The picture and the numbers of the same moment. */
function look(engine: Engine, { scene, camera, flicks, placements }: View): string {
  const leftOut = JSON.parse(engine.showScene(scene, camera, flicks));
  return JSON.stringify({ leftOut, where: where(engine, placements, flicks) } satisfies Look);
}

function lookFilm(engine: Engine, { film, n, placements }: FilmView): string {
  const shown: Omit<FilmLook, "where"> | null = JSON.parse(engine.showFilm(film, n));
  if (!shown) return "null";
  return JSON.stringify({ ...shown, where: where(engine, placements, shown.t) } satisfies FilmLook);
}

function where(engine: Engine, placements: string[], t: number): Look["where"] {
  const all = placements.map((placement) => {
    const question = { name: "where", args: { placement, t } };
    return [placement, JSON.parse(engine.ask(JSON.stringify(question)))];
  });
  return Object.fromEntries(all);
}

// One after another, so that answers come back in the order of the asks.
let last = Promise.resolve();
self.onmessage = (event: MessageEvent<Ask>) => {
  last = last.then(async () => {
    let answer: Answer | Lost;
    try {
      answer = { ok: true, ...(await handle(event.data)) };
    } catch (error) {
      const why = error instanceof Error ? error.message : String(error);
      // The engine stopped in the middle of something. What it left behind can be anything.
      const broken = error instanceof WebAssembly.RuntimeError;
      answer = broken ? { broken: why } : { ok: false, why };
    }
    self.postMessage(answer);
  });
};
