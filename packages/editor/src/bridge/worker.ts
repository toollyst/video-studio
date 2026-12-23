import init, { Engine, Files, newProject } from "../../wasm/kino.js";
import type { Answer, Ask, FilmLook, FilmView, Look, Lost, View } from "./messages.ts";

let engine: Engine | undefined;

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
    const files = new Files();
    for (const { path, bytes } of ask.files) files.add(path, bytes);
    engine.open(files);
    files.free();
    return engine.outline();
  }
  if (ask.do === "run") return engine.run(ask.command);
  if (ask.do === "ask") return engine.ask(ask.question);
  if (ask.do === "look") return look(engine, ask);
  if (ask.do === "lookFilm") return lookFilm(engine, ask);
  if (ask.do === "showSample") engine.showSample(ask.flicks);
  else engine.show(ask.flicks);
  return "";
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
