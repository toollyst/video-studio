import type { Says, Work } from "../jobs.ts";
import { crc32, Zip } from "../keep/zip.ts";
import { type Film, Frames, numberIn, type Source } from "./export.ts";

/** A part of a picture: red, green, blue and opacity of its points, each with one byte or two. */
export type Piece = [width: number, height: number, points: Uint8Array<ArrayBuffer>];

/** Where the pictures come from, part by part. */
export type Photos = Pick<Source, "notShown" | "free"> & {
  /** How many parts one has in a row, and how many rows. Nothing while something is missing. */
  parts: (n: number) => Promise<[across: number, down: number] | undefined>;
  /** Gives nothing when it is not whole yet, or when the graphics card went away meanwhile. */
  part: (n: number, which: number) => Promise<Piece | undefined>;
};

/** What is needed here of the `PhotoFile` that writes one. */
export type Writer = {
  rows(points: Uint8Array<ArrayBuffer>): Uint8Array<ArrayBuffer>;
  finish(): Uint8Array<ArrayBuffer> | Promise<Uint8Array<ArrayBuffer>>;
  free(): void;
};

/**
 * Writes one with what the browser has, for when the part with our own way cannot be fetched. That
 * cannot be open or deep.
 */
export class PlainFile implements Writer {
  #canvas: OffscreenCanvas;
  #quality: number | undefined;
  #written = 0;

  constructor(width: number, height: number, quality: number | undefined) {
    this.#canvas = new OffscreenCanvas(width, height);
    this.#quality = quality;
  }

  rows(points: Uint8Array<ArrayBuffer>): Uint8Array<ArrayBuffer> {
    const rows = new ImageData(new Uint8ClampedArray(points), this.#canvas.width);
    const context = this.#canvas.getContext("2d");
    if (!context) throw new Error("the browser cannot write a picture that large");
    context.putImageData(rows, 0, this.#written);
    this.#written += rows.height;
    return new Uint8Array();
  }

  async finish(): Promise<Uint8Array<ArrayBuffer>> {
    const how =
      this.#quality === undefined
        ? { type: "image/png" }
        : { type: "image/jpeg", quality: this.#quality / 100 };
    return new Uint8Array(await (await this.#canvas.convertToBlob(how)).arrayBuffer());
  }

  free(): void {}
}

/** What kind of file a picture becomes: a JPG when it has a `quality`, and otherwise a PNG. */
export type Kind = { open: boolean; deep: boolean; quality?: number | undefined };

/** Where they go: one alone, all into one zip, or each into a new folder in this one. */
export type Into = "one" | "zip" | { folder: FileSystemDirectoryHandle; name: string };

/** One that is being made. */
type Begun = {
  file: Writer;
  parts: [across: number, down: number];
  /** The part that comes next, those of its row so far, and how many of their rows are written. */
  which: number;
  row: Piece[];
  written: number;
  bytes: Uint8Array<ArrayBuffer>[];
  crc: number;
};

/** So many rows are written before it looks at the clock again. */
const ROWS = 8;
/** So many folders with one name are looked at. */
const MOST = 1000;

/**
 * Makes pictures of any size. Each is drawn in parts, and what a row of parts has goes into the
 * file before the next one is drawn. In a zip or a folder they are called as `kino pictures` calls
 * them.
 */
export class PicturesWork extends Frames<Photos> implements Work {
  #open: () => Promise<Writer>;
  #kind: Kind;
  #into: Into;
  #zip = new Zip();
  #folder: FileSystemDirectoryHandle | undefined;
  #now: Begun | undefined;

  constructor(
    film: Film,
    source: Photos,
    says: Says,
    [open, kind, into]: [open: () => Promise<Writer>, kind: Kind, into: Into],
  ) {
    super(film, source, says);
    [this.#open, this.#kind, this.#into] = [open, kind, into];
  }

  async step(until: number): Promise<"more" | "done"> {
    if (this.n === this.film.frames) return this.#end();
    const now = this.#now ?? (await this.#begin());
    if (!now || this.freed) return "more";
    const [across, down] = now.parts;
    if (now.row.length === across) this.#write(now, until);
    else if (now.which === across * down) return this.#finish(now);
    else {
      const piece = await this.source.part(this.n, now.which);
      if (!piece || this.freed) return "more";
      now.row.push(piece);
      now.which++;
      if (this.#into === "one") this.says.done(now.which, across * down);
    }
    return "more";
  }

  free(): void {
    if (this.letGo()) this.#now?.file.free();
  }

  get #name(): string {
    return this.#kind.quality === undefined ? "PNG" : "JPG";
  }

  async #begin(): Promise<Begun | undefined> {
    const parts = await this.source.parts(this.n);
    if (!parts || this.freed) return undefined;
    const file = await this.#open();
    if (this.freed) return void file.free();
    this.#now = { file, parts, which: 0, row: [], written: 0, bytes: [], crc: 0 };
    return this.#now;
  }

  #add(now: Begun, bytes: Uint8Array<ArrayBuffer>): void {
    if (bytes.length === 0) return;
    now.bytes.push(bytes);
    if (this.#into === "zip") now.crc = crc32(bytes, now.crc);
  }

  /** Parts lie side by side, and a file has one whole row after another. */
  #write(now: Begun, until: number): void {
    const each = this.#kind.deep ? 8 : 4;
    const wide = this.film.size[0] * each;
    const high = now.row[0]?.[1] ?? 0;
    while (now.written < high) {
      const count = Math.min(ROWS, high - now.written);
      const rows = new Uint8Array(count * wide);
      for (let y = 0; y < count; y++) {
        let to = y * wide;
        for (const [width, , points] of now.row) {
          const long = width * each;
          const from = (now.written + y) * long;
          rows.set(points.subarray(from, from + long), to);
          to += long;
        }
      }
      this.#add(now, now.file.rows(rows));
      now.written += count;
      if (performance.now() >= until) return;
    }
    [now.row, now.written] = [[], 0];
  }

  async #finish(now: Begun): Promise<"more" | "done"> {
    this.#now = undefined;
    this.#add(now, await now.file.finish());
    if (this.freed) return "done";
    const [name, is] = [this.#name, `${numberIn(this.film.parts, this.n)}`];
    const type = name === "PNG" ? "image/png" : "image/jpeg";
    const file = new Blob(now.bytes, { type });
    if (this.#into === "one") {
      this.made(`Frame ${is}, ${this.film.size.join(" × ")}`, file);
      return "done";
    }
    const path = `film-${is.padStart(6, "0")}.${name.toLowerCase()}`;
    if (this.#into === "zip") this.#zip.add({ path, bytes: file }, now.crc);
    else {
      this.#folder ??= await newFolder(this.#into.folder, this.#into.name);
      const to = await (await this.#folder.getFileHandle(path, { create: true })).createWritable();
      // Only when it is closed it is there under its name.
      await to.write(file);
      await to.close();
    }
    if (!this.freed) this.next();
    return "more";
  }

  #end(): "done" {
    const { frames, rate } = this.film;
    const seconds = ((frames * rate[1]) / rate[0]).toFixed(3);
    const says = `${frames} frames, ${seconds} s, ${this.#name}`;
    if (this.#folder) this.made(`${says}, in the folder "${this.#folder.name}"`, undefined);
    else this.made(says, new Blob(this.#zip.finish(), { type: "application/zip" }));
    return "done";
  }
}

/** Nothing that is there is written over: the next one is called "… 2", and so on. */
async function newFolder(
  inside: FileSystemDirectoryHandle,
  name: string,
): Promise<FileSystemDirectoryHandle> {
  for (let n = 1; ; n++) {
    const called = n === 1 ? name : `${name} ${n}`;
    const isThere = await inside.getDirectoryHandle(called).then(
      () => true,
      // A file can have that name too.
      (error) => !(error instanceof DOMException && error.name === "NotFoundError"),
    );
    if (!isThere) return inside.getDirectoryHandle(called, { create: true });
    if (n === MOST) throw new Error(`there are too many folders called "${name}"`);
  }
}
