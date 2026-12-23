import init, { Engine, Files } from "../../wasm/kino.js";
import type { Answer, Ask, Lost } from "./messages.ts";

let engine: Engine | undefined;

async function handle(ask: Ask): Promise<string> {
  if (ask.do === "start") {
    await init();
    engine = await Engine.start(ask.canvas);
    engine.cardLost().then((lost) => self.postMessage({ lost } satisfies Lost));
    return "";
  }
  if (!engine) throw new Error("the engine has not started");
  if (ask.do === "open") {
    const files = new Files();
    for (const { path, bytes } of ask.files) files.add(path, bytes);
    engine.open(files);
    files.free();
    return engine.outline();
  }
  if (ask.do === "run") return engine.run(ask.command);
  if (ask.do === "showSample") engine.showSample(ask.flicks);
  else engine.show(ask.flicks);
  return "";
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
