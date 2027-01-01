// Reads one picture, or mixes the sounds of a film, apart from the engine and from the page.
import init, {
  Levels,
  Live,
  pictureFile,
  pictureSum,
  Sounds,
  Sum,
  soundFile,
} from "../../../wasm/media.js";
import { Playing, type ToLive } from "./live.ts";
import type { Mixed, ReaderSays, ToReader } from "./pictures.ts";

let levels: Levels | undefined;
let sounds: Sounds | undefined;
let sum: Sum | undefined;
/** One who mixes what plays does nothing else. */
let playing: Playing | undefined;

const bytesOf = async (file: Blob) => new Uint8Array(await file.arrayBuffer());

function mixed(sounds: Sounds, piece: Uint8Array<ArrayBuffer>): Mixed {
  const all = { piece, needed: sounds.needed(), left: sounds.pieces() };
  if (all.left > 0) return { ...all, said: "" };
  return { ...all, said: sounds.said(), whole: sounds.whole(), head: sounds.head() };
}

type LiveAsk = { live: ToLive; part?: WebAssembly.Module };

async function plays({ live, part }: LiveAsk): Promise<void> {
  try {
    if (part) {
      await init({ module_or_path: part });
      const open = (list: Uint8Array, room: number) => new Live(list, room);
      playing = new Playing(open, (says) => self.postMessage(says));
    }
    playing?.hear(live);
  } catch (error) {
    self.postMessage({ why: error instanceof Error ? error.message : String(error) });
  }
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
  if ("adds" in ask) {
    sum ??= new Sum();
    sum.add(await bytesOf(ask.adds));
    if (!ask.last) return { sum: "" };
    const all = sum.finish();
    sum = undefined;
    return { sum: all };
  }
  const bytes = await bytesOf(ask.file);
  if ("name" in ask) {
    const [path, answer] =
      ask.of === "sound" ? soundFile(ask.name, bytes, ask.quiet) : pictureFile(ask.name, bytes);
    return { path, answer };
  }
  const is = ask.sum && pictureSum(bytes);
  if (is && is !== ask.sum) return { sum: is };
  levels = new Levels(bytes, ask.wanted);
  return { line: levels.line() };
}

self.onmessage = async ({ data }: MessageEvent<ToReader | LiveAsk>) => {
  if (typeof data === "object" && "live" in data) return plays(data);
  const says = await answer(data).catch((error) => ({
    // Whatever stops in the middle has said nothing about why.
    why: error instanceof WebAssembly.RuntimeError ? "it could not be read" : error.message,
  }));
  const bytes = "level" in says ? says.level : "piece" in says ? says.piece : undefined;
  self.postMessage(says, { transfer: bytes ? [bytes.buffer] : [] });
};
