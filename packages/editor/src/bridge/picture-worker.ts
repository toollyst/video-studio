// Reads one picture, apart from the engine and from the page.
import init, { Levels, pictureFile, pictureSum } from "../../wasm/media.js";
import type { ReaderSays, ToReader } from "./pictures.ts";

let levels: Levels | undefined;

async function answer(ask: ToReader): Promise<ReaderSays> {
  if (ask === "next") return { level: levels?.next() };
  await init({ module_or_path: ask.part });
  const bytes = new Uint8Array(await ask.file.arrayBuffer());
  if ("name" in ask) {
    const [path, answer] = pictureFile(ask.name, bytes);
    return { path, answer };
  }
  const sum = ask.sum && pictureSum(bytes);
  if (sum && sum !== ask.sum) return { sum };
  levels = new Levels(bytes, ask.wanted);
  return { line: levels.line() };
}

self.onmessage = async ({ data }: MessageEvent<ToReader>) => {
  const says = await answer(data).catch((error) => ({
    // Whatever stops in the middle has said nothing about why.
    why: error instanceof WebAssembly.RuntimeError ? "it could not be read" : error.message,
  }));
  const transfer = "level" in says && says.level ? [says.level.buffer] : [];
  self.postMessage(says, { transfer });
};
