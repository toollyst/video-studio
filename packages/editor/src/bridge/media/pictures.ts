// The pictures on surfaces. The engine says which ones it needs. A worker of its own reads each
// of them, so nobody waits for that, and all the memory it took is given back in the end. Sounds
// are read and mixed in such a worker too.
import type { Says, Work } from "../jobs.ts";
import PictureWorker from "./picture-worker.ts?worker&inline";

/** So much is given to the engine at once. */
const PIECE = 8 << 20;

/**
 * What the reader is given first. With a `name` it only says what the file is, and with a `sum`,
 * which is a SHA-256, it only reads a file that has it. A `list` is that of the sounds of a film,
 * and what they become: a file that ends with that, or the packets for a video. What it `adds` is
 * the next piece of a file of which only the SHA-256 is wanted, after the last one.
 */
type First =
  | { file: Blob; name: string; of: "picture" | "sound"; quiet: number }
  | { file: Blob; wanted: string; sum?: string | undefined }
  | { adds: Blob; last: boolean }
  | { list: Uint8Array<ArrayBuffer>; into: Into };
/** What the sounds of a film become. */
/** The last one is packets, which are FLAC or AAC with so much noise. */
export type Into = ".wav" | ".flac" | "flac" | `${number}`;
/** The files of sounds that it said it needs, each with its hash. */
type Give = { give: [hash: string, file: Blob | undefined][] };
export type ReaderAsk = First | Give | "next";
/** With the first ask goes the code that reads. */
export type ToReader = (First & { part: WebAssembly.Module }) | Give | "next";
/** It answers every ask once. After the last level comes one that is nothing. */
export type ReaderSays =
  | { path: string; answer: string }
  /** The one that the file has. It is empty while there is more to come. */
  | { sum: string }
  | { line: string }
  | { level: Uint8Array<ArrayBuffer> | undefined }
  | Mixed
  | { why: string };
/**
 * The next piece of a file with sounds, or packets for a video. The first one is empty. For the one
 * after that these files are `needed`. So many are `left`, and after the last one it says what is in
 * the file, whether every sound in it is as it should be, and what stands at its beginning.
 */
export type Mixed = {
  piece: Uint8Array<ArrayBuffer>;
  needed: string[];
  left: number;
  said: string;
  whole?: boolean;
  head?: Uint8Array<ArrayBuffer>;
};

/** A worker that reads one file, or the sounds of a film, as soon as the code for that is there. */
export class Reader {
  // It is in the text of whoever starts it, so nothing has to be fetched for that.
  #worker = new PictureWorker();
  #part: Promise<WebAssembly.Module>;
  /** Tells whoever waits for an answer that there will be none. */
  #fail: (why: Error) => void = () => {};

  constructor(part: Promise<WebAssembly.Module>) {
    this.#part = part;
  }

  ask(ask: ReaderAsk): Promise<Exclude<ReaderSays, { why: string }>> {
    return new Promise((answer, fail) => {
      this.#fail = fail;
      this.#worker.onmessage = ({ data }: MessageEvent<ReaderSays>) =>
        "why" in data ? fail(new Error(data.why)) : answer(data);
      // It has no room for a picture that large, or it could not be loaded.
      this.#worker.onerror = () => fail(new Error("reading it took more memory than there is"));
      if (ask === "next" || "give" in ask) return this.#worker.postMessage(ask);
      const begin = (part: WebAssembly.Module) => {
        this.#worker.postMessage({ ...ask, part } satisfies ToReader);
      };
      this.#part.then(begin).catch(fail);
    });
  }

  /** This can come at any time, also while somebody waits for an answer. */
  close(): void {
    this.#worker.terminate();
    this.#fail(new Error("it was cancelled"));
  }
}

/** One of those that the engine needs, see `take_wanted` there. */
export type Needed = {
  key: string;
  asset: string;
  /** What people call it, or nothing. */
  name: string;
  wanted: string;
  files: string[];
  kept: string;
};

/** Where its files are, and the engine that gets it. */
export type Between = {
  file: (path: string) => Promise<Blob | undefined>;
  keep: (path: string, bytes: Blob) => void;
  /**
   * Which of its levels are needed: from the first one to the one before the second. Nothing when
   * it is not needed any more.
   */
  starts: (key: string, line: string) => Iterable<number> | undefined;
  rows: (key: string, level: number, first: number, bytes: Uint8Array) => void;
  /** What is in its file is not what it was. Ends it, and says that for people. */
  wrong: (key: string, path: string, sum: string) => string | undefined;
  ends: (key: string, why?: string) => void;
  /** Somebody cancelled it. What came of it stays. */
  stops: (key: string) => void;
  read: () => Pick<Reader, "ask" | "close">;
};

/** How many rows every level has, and how many bytes a row. */
export function levelsOf(line: string): { rows: number; row: number }[] {
  const [, width = 0, height = 0, kind] = line.split(" ").map((word, at) => {
    return at === 1 || at === 2 ? Number(word) : word;
  }) as [string, number, number, string];
  const all = [];
  for (let level = 0; Math.max(width, height) >> level > 0; level++) {
    const row = Math.max(1, width >> level) * (kind === "light16f" ? 8 : 4);
    all.push({ rows: Math.max(1, height >> level), row });
  }
  return all;
}

/** Gets what is needed of one picture to the engine: from what was kept of it, or its file. */
export class PictureWork implements Work {
  #is: Needed;
  #says: Says;
  #how: Between;
  /** Gives the bytes of a level, once its turn comes. */
  #level: ((level: number) => Promise<Uint8Array>) | undefined;
  #levels: ReturnType<typeof levelsOf> = [];
  /** Those that are still to come, one after the other. */
  #left: number[] = [];
  /** Which of them the engine wants, and how many there were. */
  #wants: number[] = [];
  #count = 0;
  #now: { bytes: Uint8Array; level: number; first: number } | undefined;
  #reader: ReturnType<Between["read"]> | undefined;
  /** What is kept for the next time. */
  #parts: BlobPart[] = [];
  #ended = false;

  constructor(is: Needed, says: Says, how: Between) {
    [this.#is, this.#says, this.#how] = [is, says, how];
  }

  async step(): Promise<"more" | "done"> {
    try {
      return this.#ended ? "done" : await this.#step();
    } catch (error) {
      // Whoever ended it knows why.
      if (this.#ended) return "done";
      this.#end(error instanceof Error ? error.message : String(error));
      throw error;
    }
  }

  async #step(): Promise<"more" | "done"> {
    if (!this.#level) {
      if (!(await this.#kept()) && !(await this.#read())) return "done";
    } else if (!this.#now && this.#left.length > 0) {
      const [level = 0] = this.#left;
      const bytes = await this.#level(level).catch((error) => {
        if (this.#reader || this.#ended) throw error;
      });
      if (bytes) {
        this.#left.shift();
        const [from = 0, to = 0] = this.#wants;
        // Its file gives all of them, and the others are only kept.
        if (level >= from && level < to) this.#now = { bytes, level, first: 0 };
      } else {
        // What was made of it before is gone since it was opened. Its file gives the rest.
        if (!(await this.#read())) return "done";
      }
    } else if (this.#now) this.#piece(this.#now);
    else {
      const { kept } = this.#is;
      if (this.#parts.length > 0) this.#how.keep(kept, new Blob(this.#parts));
      this.#end();
      return "done";
    }
    return this.#ended ? "done" : "more";
  }

  #piece(now: { bytes: Uint8Array; level: number; first: number }): void {
    if (this.#ended) return;
    const { rows, row } = this.#levels[now.level] ?? { rows: 0, row: 1 };
    const end = Math.min(rows, now.first + Math.max(1, Math.floor(PIECE / row)));
    const bytes = now.bytes.subarray(now.first * row, end * row);
    this.#how.rows(this.#is.key, now.level, now.first, bytes);
    now.first = end;
    if (end < rows) return;
    this.#now = undefined;
    this.#says.done(this.#count - this.#left.length, this.#count);
  }

  /** Whether what was made of it before is there and whole. It can go at any time. */
  async #kept(): Promise<boolean> {
    const file = await this.#how.file(this.#is.kept).catch(() => undefined);
    const text = await file
      ?.slice(0, 200)
      .text()
      .catch(() => undefined);
    if (!file || text === undefined) return false;
    const [line = ""] = text.split("\n", 1);
    const levels = levelsOf(line);
    const starts: number[] = [];
    let at = line.length + 1;
    for (const { rows, row } of levels) {
      starts.push(at);
      at += rows * row;
    }
    if (levels.length === 0 || at !== file.size) return false;
    // When nobody waits for it any more its file does not have to be read either.
    if (!this.#wanted(line)) return true;
    // The coarse ones are small. With them there is something to see at once.
    const [from = 0, to = 0] = this.#wants;
    this.#list(Array.from({ length: to - from }, (_, n) => to - 1 - n));
    this.#level = async (level) => {
      const piece = file.slice(starts[level], starts[level + 1]);
      return new Uint8Array(await piece.arrayBuffer());
    };
    return true;
  }

  /** Asks which levels are wanted. When there are none it is done. */
  #wanted(line: string): boolean {
    const wants = this.#ended ? undefined : this.#how.starts(this.#is.key, line);
    if (!wants) {
      this.#close();
      return false;
    }
    [this.#wants, this.#levels] = [[...wants], levelsOf(line)];
    return true;
  }

  #list(levels: number[]): void {
    [this.#left, this.#count] = [levels, levels.length];
  }

  /** Begins to read its file. Gives `false` when nobody needs it any more. */
  async #read(): Promise<boolean> {
    const { key, asset, wanted, files } = this.#is;
    // Only what is called by a SHA-256 can be told from something else.
    const sum = asset.length === 64 ? asset : undefined;
    let wrong: { path: string; sum: string } | undefined;
    for (const path of files) {
      const file = await this.#how.file(path);
      if (this.#ended) return false;
      if (!file) continue;
      const reader = this.#how.read();
      this.#reader = reader;
      const said = await reader.ask({ file, wanted, sum });
      if ("line" in said) return this.#begin(reader, said.line);
      reader.close();
      this.#reader = undefined;
      if ("sum" in said) wrong ??= { path, sum: said.sum };
    }
    const why = wrong && this.#how.wrong(key, wrong.path, wrong.sum);
    throw new Error(why ?? "its file is missing");
  }

  #begin(reader: ReturnType<Between["read"]>, line: string): boolean {
    if (!this.#wanted(line)) return false;
    this.#list(this.#levels.map((_, level) => level));
    this.#parts = [line];
    this.#level = async () => {
      const next = await reader.ask("next");
      if (!("level" in next) || !next.level) throw new Error("not all of it could be read");
      this.#parts.push(next.level);
      return next.level;
    };
    return true;
  }

  #end(why?: string): void {
    if (this.#close()) this.#how.ends(this.#is.key, why);
  }

  /** Whether it went on until now. */
  #close(): boolean {
    if (this.#ended) return false;
    this.#ended = true;
    this.#reader?.close();
    this.#parts = [];
    return true;
  }

  free(): void {
    if (this.#close()) this.#how.stops(this.#is.key);
  }
}
