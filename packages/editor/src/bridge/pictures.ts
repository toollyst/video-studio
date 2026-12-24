// The pictures on surfaces. The engine says which ones it needs. A worker of its own reads each
// of them, so nobody waits for that, and all the memory it took is given back in the end.
import type { Says, Work } from "./jobs.ts";

/** So much is given to the engine at once. */
const PIECE = 8 << 20;

/** What the reader is given first. With a `name` it only says what the file is. */
export type ReaderAsk = { file: Blob; name: string } | { file: Blob; wanted: string } | "next";
/** It answers every ask once. After the last level comes one that is nothing. */
export type ReaderSays =
  | { path: string; answer: string }
  | { line: string }
  | { level: Uint8Array<ArrayBuffer> | undefined }
  | { why: string };

/** A worker that reads one picture. */
export class Reader {
  #worker = new Worker(new URL("./picture-worker.ts", import.meta.url), { type: "module" });
  /** Tells whoever waits for an answer that there will be none. */
  #fail: (why: Error) => void = () => {};

  ask(ask: ReaderAsk): Promise<Exclude<ReaderSays, { why: string }>> {
    return new Promise((answer, fail) => {
      this.#fail = fail;
      this.#worker.onmessage = ({ data }: MessageEvent<ReaderSays>) =>
        "why" in data ? fail(new Error(data.why)) : answer(data);
      // It has no room for a picture that large, or it could not be loaded.
      this.#worker.onerror = () => fail(new Error("reading it took more memory than there is"));
      this.#worker.postMessage(ask);
    });
  }

  /** This can come at any time, also while somebody waits for an answer. */
  close(): void {
    this.#worker.terminate();
    this.#fail(new Error("it was cancelled"));
  }
}

/** One of those that the engine needs, see `take_wanted` there. */
export type Needed = { key: string; asset: string; wanted: string; files: string[]; kept: string };

/** Where its files are, and the engine that gets it. */
export type Between = {
  file: (path: string) => Promise<Blob | undefined>;
  keep: (path: string, bytes: Blob) => void;
  /** Says whether it is still needed. */
  starts: (key: string, line: string) => boolean;
  rows: (key: string, level: number, first: number, bytes: Uint8Array) => void;
  ends: (key: string, why?: string) => void;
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

/** Gets one picture to the engine, level after level: what was kept of it, or its file. */
export class PictureWork implements Work {
  #is: Needed;
  #says: Says;
  #how: Between;
  /** Gives the bytes of a level, once its turn comes. */
  #level: ((level: number) => Promise<Uint8Array>) | undefined;
  #levels: ReturnType<typeof levelsOf> = [];
  #now: { bytes: Uint8Array; level: number; first: number } | undefined;
  #next = 0;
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
    } else if (!this.#now && this.#next < this.#levels.length) {
      const [level, bytes] = [this.#next, await this.#level(this.#next)];
      this.#now = { bytes, level, first: 0 };
      this.#next++;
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
    this.#says.done(this.#next, this.#levels.length);
  }

  /** Whether what was made of it before is there and whole. */
  async #kept(): Promise<boolean> {
    const file = await this.#how.file(this.#is.kept);
    if (!file) return false;
    const [line = ""] = (await file.slice(0, 200).text()).split("\n", 1);
    const levels = levelsOf(line);
    const starts: number[] = [];
    let at = line.length + 1;
    for (const { rows, row } of levels) {
      starts.push(at);
      at += rows * row;
    }
    if (levels.length === 0 || at !== file.size) return false;
    if (this.#ended || !this.#how.starts(this.#is.key, line)) return false;
    this.#levels = levels;
    this.#level = async (level) => {
      const piece = file.slice(starts[level], starts[level + 1]);
      return new Uint8Array(await piece.arrayBuffer());
    };
    return true;
  }

  /** Begins to read its file. Gives `false` when nobody needs it any more. */
  async #read(): Promise<boolean> {
    let file: Blob | undefined;
    for (const path of this.#is.files) file ??= await this.#how.file(path);
    if (!file) throw new Error("its file is missing");
    if (this.#ended) return false;
    const reader = this.#how.read();
    this.#reader = reader;
    const said = await reader.ask({ file, wanted: this.#is.wanted });
    if (!("line" in said) || this.#ended) return false;
    if (!this.#how.starts(this.#is.key, said.line)) return false;
    this.#levels = levelsOf(said.line);
    this.#parts.push(said.line);
    this.#level = async () => {
      const next = await reader.ask("next");
      if (!("level" in next) || !next.level) throw new Error("not all of it could be read");
      this.#parts.push(next.level);
      return next.level;
    };
    return true;
  }

  #end(why?: string): void {
    if (this.#ended) return;
    this.#ended = true;
    this.#reader?.close();
    this.#parts = [];
    this.#how.ends(this.#is.key, why);
  }

  free(): void {
    this.#end("it was cancelled");
  }
}
