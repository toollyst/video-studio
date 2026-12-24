// Reads one picture, apart from the engine and from the page.
import init, { Levels, pictureFile } from "../../wasm/kino.js";
import type { ReaderAsk, ReaderSays } from "./pictures.ts";

let levels: Levels | undefined;

async function answer(ask: ReaderAsk): Promise<ReaderSays> {
  if (ask === "next") return { level: levels?.next() };
  await init();
  const bytes = new Uint8Array(await ask.file.arrayBuffer());
  if ("name" in ask) {
    const [path, answer] = pictureFile(ask.name, bytes);
    return { path, answer };
  }
  levels = new Levels(bytes, ask.wanted);
  return { line: levels.line() };
}

self.onmessage = async ({ data }: MessageEvent<ReaderAsk>) => {
  const says = await answer(data).catch((error) => ({
    // Whatever stops in the middle has said nothing about why.
    why: error instanceof WebAssembly.RuntimeError ? "it could not be read" : error.message,
  }));
  const transfer = "level" in says && says.level ? [says.level.buffer] : [];
  self.postMessage(says, { transfer });
};
