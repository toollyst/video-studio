// Reads one picture, or mixes the sounds of a film, apart from the engine and from the page.
import init, { Levels, pictureFile, pictureSum, Sounds, soundFile } from "../../../wasm/media.js";
import type { Mixed, ReaderSays, ToReader } from "./pictures.ts";

let levels: Levels | undefined;
let sounds: Sounds | undefined;

const bytesOf = async (file: Blob) => new Uint8Array(await file.arrayBuffer());

function mixed(sounds: Sounds, piece: Uint8Array<ArrayBuffer>): Mixed {
  const all = { piece, needed: sounds.needed(), left: sounds.pieces() };
  if (all.left > 0) return { ...all, said: "" };
  return { ...all, said: sounds.said(), head: sounds.head() };
}

async function answer(ask: ToReader): Promise<ReaderSays> {
  if (ask === "next") return { level: levels?.next() };
  if ("give" in ask) {
    if (!sounds) throw new Error("there is no list of sounds");
    for (const [hash, file] of ask.give) {
      // One that cannot be read any more is as good as gone.
      const bytes = file && (await bytesOf(file).catch(() => undefined));
      sounds.give(hash, bytes);
    }
    return mixed(sounds, sounds.next());
  }
  await init({ module_or_path: ask.part });
  if ("list" in ask) {
    sounds = new Sounds(ask.list, ask.into);
    return mixed(sounds, new Uint8Array());
  }
  const bytes = await bytesOf(ask.file);
  if ("name" in ask) {
    const [path, answer] =
      ask.of === "sound" ? soundFile(ask.name, bytes, ask.quiet) : pictureFile(ask.name, bytes);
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
  const bytes = "level" in says ? says.level : "piece" in says ? says.piece : undefined;
  self.postMessage(says, { transfer: bytes ? [bytes.buffer] : [] });
};
