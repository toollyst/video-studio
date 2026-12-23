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
  View,
} from "./messages.ts";

/** When nothing was done for so long, in milliseconds, the engine writes the files. */
const REST = 2000;

let engine: Engine | undefined;
/** The folder everything is saved in, when there is one. */
let disk: FolderDisk | undefined;
let rest: ReturnType<typeof setTimeout> | undefined;

async function handle(ask: Ask): Promise<string> {
  if (ask.do === "start") {
    await init();
    engine = await Engine.start(ask.canvas);
    engine.cardLost().then((lost) => self.postMessage({ lost } satisfies Lost));
    return "";
  }
  if (!engine) throw new Error("the engine has not started");
  if (ask.do === "create") return newProject(ask.project);
  if (ask.do === "open") {
    if (engine.unsaved() && !ask.lose) return "null";
    await leave(engine);
    const files = filesOf(ask.files);
    engine.open(files);
    files.free();
    disk = undefined;
    say({ state: "none" });
    return engine.outline();
  }
  if (ask.do === "openToSave") {
    await leave(engine);
    const next = new FolderDisk(ask.folder, say);
    if (!engine.openToSave(filesOf(await next.read()), ask.lose)) return "null";
    disk = next;
    const writes = engine.takeWrites() as Write[];
    if (writes.length === 0) say({ state: "saved" });
    disk.write(writes);
    return engine.outline();
  }
  if (ask.do === "run") {
    const answer = engine.run(ask.command);
    save(engine);
    clearTimeout(rest);
    rest = setTimeout(save, REST, engine);
    return answer;
  }
  if (ask.do === "ask") return engine.ask(ask.question);
  if (ask.do === "look") return look(engine, ask);
  if (ask.do === "lookFilm") return lookFilm(engine, ask);
  if (ask.do === "showSample") engine.showSample(ask.flicks);
  else engine.show(ask.flicks);
  return "";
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
    let answer: Answer;
    try {
      answer = { ok: true, value: await handle(event.data) };
    } catch (error) {
      answer = { ok: false, why: error instanceof Error ? error.message : String(error) };
    }
    self.postMessage(answer);
  });
};
