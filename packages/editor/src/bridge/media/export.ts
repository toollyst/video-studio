import type { Says, Work } from "../jobs.ts";
import { Zip } from "../keep/zip.ts";
import { keyFrames, type Rate, timestampOf } from "../time.ts";
import { bytesOf, COLORS, type Codec, codecsFor, type How, type Trial, tryCodec } from "./codec.ts";
import type { FromPng, ToPng } from "./png.ts";
import type { Mixing } from "./sounds.ts";

/**
 * A film that is made into a file. `cuts` are the first frames of its shots, and `parts` says which
 * frames of the whole film it has: where each part begins and what comes after its end.
 */
export type Film = {
  frames: number;
  rate: Rate;
  cuts: number[];
  parts: number[];
  size: [width: number, height: number];
};

/** A frame that the card is done with. Once all rows are turned it is what an encoder wants. */
export type Drawn = {
  turn(rows: number): boolean;
  take(): Uint8Array<ArrayBuffer>;
  free(): void;
};

/** Where the pictures come from. It holds the film as it was when somebody asked for it. */
export type Source = {
  /** Whether nothing is missing in this one. Otherwise something else in the row goes first. */
  ready: (n: number) => Promise<boolean>;
  /**
   * Gives nothing when it is not whole yet, or when the graphics card went away meanwhile. Then it
   * is asked for once more.
   */
  draw: (n: number) => Promise<Drawn | undefined>;
  /** Which graphics card this is, counted from the first one, and whether it went away since. */
  card: () => number;
  wasLost: (card: number) => Promise<boolean>;
  /** The pictures on surfaces that could not be used so far, and why. */
  notShown: () => string[];
  free: () => void;
};

/** What is needed here of the `Video` that writes the file. */
export type Mp4 = {
  /** Whether more of the sound has to come before this picture. */
  needsSound(n: number): boolean;
  sound(packets: Uint8Array): void;
  piece(n: number, key: boolean, data: Uint8Array, about?: Uint8Array): Uint8Array | undefined;
  finish(): [
    head: Uint8Array<ArrayBuffer>,
    rest: Uint8Array<ArrayBuffer>,
    frames: number,
    seconds: number,
  ];
  free(): void;
};

/** So many pictures may wait for the encoder. With more, the next one is not drawn yet. */
const WAITING = 4;
/** So many frames are made to find out how long all take, or fewer when it took so many ms. */
const TRIED = 10;
const ENOUGH = 20_000;
/** After so many ms it is said from what there is, also when that is only a part of a frame. */
const LONGEST = 30_000;
/** So many rows are turned before it looks at the clock again. */
const ROWS = 8;
/** For so many seconds an encoder may say nothing while it is tried, and while it works. */
const PATIENCE = { try: 10, work: 30 };

/** What a video and a row of pictures have in common: one frame after another. */
class Frames {
  protected film: Film;
  protected says: Says;
  /** The next one, and that one when it is drawn already. */
  protected n = 0;
  protected drawn: Drawn | undefined;
  protected freed = false;
  protected source: Source;

  constructor(film: Film, source: Source, says: Says) {
    this.film = film;
    this.source = source;
    this.says = says;
  }

  protected async draw(): Promise<void> {
    if (!(await this.source.ready(this.n)) || this.freed) return;
    const drawn = await this.source.draw(this.n);
    if (this.freed) drawn?.free();
    else this.drawn = drawn;
  }

  protected take(drawn: Drawn): Uint8Array<ArrayBuffer> {
    const points = drawn.take();
    drawn.free();
    this.drawn = undefined;
    return points;
  }

  protected next(): void {
    this.n++;
    this.says.done(this.n, this.film.frames);
  }

  /** What it became, and which pictures are not in it. Of many only the first three. */
  protected made(says: string, file: Blob, lacks = false): void {
    const all = this.source.notShown();
    const more = all.length > 3 ? [`and ${all.length - 3} more`] : [];
    const missing = [...all.slice(0, 3), ...more].join("; ");
    const what = missing ? `${says}. Not shown: ${missing}` : says;
    this.says.made(what, file, lacks || !!missing);
  }

  /** Whether there was still something to let go of. */
  protected letGo(): boolean {
    if (this.freed) return false;
    this.freed = true;
    this.drawn?.free();
    this.source.free();
    return true;
  }
}

/**
 * Makes a video, picture by picture. Nothing here waits for a screen, and no more than a few
 * pictures are in the memory at a time.
 */
export class VideoWork extends Frames implements Work {
  #open: (codec: Codec) => Promise<Mp4>;
  /** Those that are not tried yet, the first one as it is tried, and those that said nothing. */
  #codecs: Codec[];
  #all: Codec[];
  #heard: string;
  #trial: Trial | undefined;
  #dumb: string[] = [];
  #codec: Codec | undefined;
  #encoder: VideoEncoder | undefined;
  #mp4: Mp4 | undefined;
  /** Begins to mix what is heard, if anything is. */
  #mix: (() => Mixing) | undefined;
  #sound: Mixing | undefined;
  #keys: Set<number>;
  /** Which pictures are in the encoder, by their time. They may come out in another order. */
  #inside = new Map<number, number>();
  #parts: Blob[] = [];
  #count = 0;
  #flush: "asked" | "done" | undefined;
  #broken: unknown;
  /** The graphics card that was there when the encoder began. Many of them work on it. */
  #card = 0;
  /** For how many seconds nothing was heard, and how to end waiting for it. */
  #silent = 0;
  #wake = () => {};
  #rested = false;

  constructor(
    film: Film,
    source: Source,
    says: Says,
    how: How,
    open: (codec: Codec) => Promise<Mp4>,
    mix?: () => Mixing,
  ) {
    super(film, source, says);
    [this.#open, this.#mix, this.#card] = [open, mix, source.card()];
    this.#all = codecsFor(film.size, film.rate, how);
    this.#heard = how.sound ?? "AAC";
    this.#codecs = [...this.#all];
    this.#keys = keyFrames(film.frames, film.cuts, film.rate);
  }

  async step(until: number, rested: boolean): Promise<"more" | "done"> {
    if (rested) [this.#silent, this.#rested] = [0, true];
    const encoder = this.#encoder;
    if (!encoder) await this.#choose();
    else if (this.#broken) await this.#again();
    else if (this.#silent >= PATIENCE.work) {
      throw new Error(`the encoder has not answered for ${PATIENCE.work} seconds`);
    } else if (this.#needsSound()) await this.#hearMore();
    else if (this.n === this.film.frames) {
      if (await this.#finish(encoder)) return "done";
    } else if (encoder.encodeQueueSize > WAITING) await this.#sign();
    else if (!this.drawn) await this.draw();
    else this.#encode(encoder, this.drawn, until);
    return "more";
  }

  free(): void {
    if (!this.letGo()) return;
    this.#trial?.close();
    this.#close();
    this.#wake();
  }

  #close(): void {
    const encoder = this.#encoder;
    this.#encoder = undefined;
    if (encoder && encoder.state !== "closed") encoder.close();
    this.#mp4?.free();
    this.#mp4 = undefined;
    this.#sound?.close();
    this.#sound = undefined;
    this.#parts = [];
  }

  /** Whether the file needs more to hear before the next picture, or before it ends. */
  #needsSound(): boolean {
    if (!this.#sound) return false;
    if (this.n < this.film.frames) return this.#mp4?.needsSound(this.n) ?? false;
    return this.#sound.last?.left !== 0;
  }

  async #hearMore(): Promise<void> {
    const mp4 = this.#mp4;
    const said = await this.#sound?.next();
    if (said && !this.freed) mp4?.sound(said.piece);
    this.#silent = 0;
  }

  /** Until somebody says something, but no longer than a second. */
  #sign(): Promise<void> {
    return new Promise((go) => {
      // Not by the clock: that also goes on while a computer is asleep.
      const timer = setTimeout(() => {
        this.#silent++;
        go();
      }, 1000);
      this.#wake = () => {
        clearTimeout(timer);
        go();
      };
    });
  }

  /** What one says that is closed already counts for nothing. */
  #hear(encoder: VideoEncoder, does: () => void): void {
    if (encoder !== this.#encoder) return;
    does();
    this.#silent = 0;
    this.#wake();
  }

  /** Looks for the first codec that this browser can really make a film of this size with. */
  async #choose(): Promise<void> {
    const { size, rate } = this.film;
    const no = "this browser cannot make a video:";
    if (typeof VideoEncoder === "undefined") throw new Error(`${no} it has no encoder`);
    const [codec] = this.#codecs;
    if (!codec && (await this.source.wasLost(this.#card))) {
      // They worked on the card that went away.
      [this.#card, this.#codecs, this.#dumb] = [this.source.card(), [...this.#all], []];
      return;
    }
    if (!codec) {
      const all = this.#all.map(({ config }) => config.codec);
      const none = `it has none of ${all.join(", ")} for ${size.join(" × ")} points`;
      const dumb = this.#dumb.length > 0 ? `. No answer came for ${this.#dumb.join(", ")}` : "";
      throw new Error(`${no} ${none}${dumb}`);
    }
    this.#trial ??= tryCodec(codec, rate, () => this.#wake());
    const { works, close } = this.#trial;
    const patient = this.#silent < PATIENCE.try;
    if (works === undefined && patient) return this.#sign();
    close();
    [this.#trial, this.#silent] = [undefined, 0];
    if (works) return this.#start(codec);
    if (works === undefined) this.#dumb.push(codec.config.codec);
    this.#codecs.shift();
  }

  async #start(codec: Codec): Promise<void> {
    this.#codec = codec;
    this.#card = this.source.card();
    const opens = this.#open(codec);
    // What writes the file can still have to be fetched. Whoever cancels does not wait for that.
    const gone = new Promise<undefined>((go) => {
      this.#wake = () => this.freed && go(undefined);
    });
    const mp4 = await Promise.race([opens, gone]);
    if (!mp4 || this.freed) return void opens.then((late) => late.free()).catch(() => {});
    this.#mp4 = mp4;
    this.#sound = this.#mix?.();
    const encoder: VideoEncoder = new VideoEncoder({
      output: (chunk, about) => this.#hear(encoder, () => this.#take(chunk, about)),
      error: (error) =>
        this.#hear(encoder, () => {
          this.#broken ??= error;
        }),
    });
    this.#encoder = encoder;
    encoder.addEventListener("dequeue", () => this.#hear(encoder, () => {}));
    encoder.configure(codec.config);
  }

  /**
   * A browser may take an encoder away that has had nothing to do for a while, or it goes away
   * with the graphics card. A new one could describe its pieces in another way than the first, so
   * the film begins once more.
   */
  async #again(): Promise<void> {
    const taken = this.#broken instanceof Error && this.#broken.name === "QuotaExceededError";
    const again = (taken && this.#rested) || (await this.source.wasLost(this.#card));
    if (this.freed) return;
    if (!again || !this.#codec) throw this.#broken;
    this.#close();
    this.#inside.clear();
    // One that was drawn before the rest is not the first one.
    this.drawn?.free();
    [this.n, this.#count, this.#silent, this.#rested] = [0, 0, 0, false];
    [this.drawn, this.#broken, this.#flush] = [undefined, undefined, undefined];
    this.says.done(0, this.film.frames);
    // Another card may have none like that.
    this.#codecs = [...this.#all];
  }

  #encode(encoder: VideoEncoder, drawn: Drawn, until: number): void {
    while (!drawn.turn(ROWS)) if (performance.now() >= until) return;
    const [codedWidth, codedHeight] = this.film.size;
    const [n, { rate }] = [this.n, this.film];
    const timestamp = timestampOf(n, rate);
    const duration = timestampOf(n + 1, rate) - timestamp;
    const about = { codedWidth, codedHeight, timestamp, duration, colorSpace: COLORS };
    const frame = new VideoFrame(this.take(drawn), { ...about, format: "I420" });
    this.#inside.set(timestamp, n);
    try {
      encoder.encode(frame, { keyFrame: this.#keys.has(n) });
    } finally {
      frame.close();
    }
    this.#silent = 0;
    this.next();
  }

  #take(chunk: EncodedVideoChunk, about?: EncodedVideoChunkMetadata): void {
    if (this.#broken) return;
    try {
      const n = this.#inside.get(chunk.timestamp);
      if (n === undefined) throw new Error("the encoder gave back a picture that it never got");
      this.#inside.delete(chunk.timestamp);
      const data = new Uint8Array(chunk.byteLength);
      chunk.copyTo(data);
      const { description } = about?.decoderConfig ?? {};
      const is = description && bytesOf(description);
      const part = this.#mp4?.piece(n, chunk.type === "key", data, is);
      // The browser can put this on the disk.
      if (part) this.#parts.push(new Blob([part as Uint8Array<ArrayBuffer>]));
      this.#count++;
    } catch (error) {
      this.#broken = error;
    }
  }

  async #finish(encoder: VideoEncoder): Promise<boolean> {
    if (!this.#flush) {
      this.#flush = "asked";
      const done = () => {
        this.#flush = "done";
      };
      const failed = (error: unknown) => {
        this.#broken ??= error;
      };
      encoder.flush().then(
        () => this.#hear(encoder, done),
        (error) => this.#hear(encoder, () => failed(error)),
      );
    }
    if (this.#flush === "asked") await this.#sign();
    if (this.#flush === "asked" || this.#broken || !this.#mp4) return false;
    const { frames } = this.film;
    // A browser does not say so when it leaves a picture out.
    if (this.#count !== frames) {
      throw new Error(`the encoder made ${this.#count} pictures of ${frames}`);
    }
    const [head, rest, count, seconds] = this.#mp4.finish();
    const file = new Blob([head, ...this.#parts, rest], { type: "video/mp4" });
    const last = this.#sound?.last;
    const heard = last ? ` and ${this.#heard}, ${last.said}` : "";
    const says = `${count} frames, ${seconds.toFixed(3)} s, ${this.#codec?.name}${heard}`;
    this.made(says, file, last?.whole === false);
    return true;
  }
}

/** Which frame of the whole film the frame `n` of its file is. */
export function numberIn(parts: number[], n: number): number {
  let left = n;
  for (let at = 0; at < parts.length; at += 2) {
    const [first = 0, end = 0] = parts.slice(at, at + 2);
    if (left < end - first) return first + left;
    left -= end - first;
  }
  return n;
}

/** Another worker that makes one PNG at a time. */
class PngMaker {
  #worker = new Worker(new URL("./png.ts", import.meta.url), { type: "module" });
  #fail = (_: Error) => {};

  make(points: Uint8Array<ArrayBuffer>, [width, height]: Film["size"]) {
    return new Promise<Exclude<FromPng, { why: string }>>((made, fail) => {
      this.#fail = fail;
      this.#worker.onmessage = ({ data }: MessageEvent<FromPng>) =>
        "why" in data ? fail(new Error(data.why)) : made(data);
      this.#worker.onerror = ({ message }) => fail(new Error(message || "no PNG could be made"));
      this.#worker.postMessage({ points, width, height } satisfies ToPng, [points.buffer]);
    });
  }

  close(): void {
    this.#worker.terminate();
    this.#fail(new Error("it was closed"));
  }
}

/**
 * Makes a zip with every picture as a PNG, called as `kino pictures` calls them. Whoever only
 * `looks` gets the first one alone.
 */
export class PicturesWork extends Frames implements Work {
  #png: PngMaker | undefined;
  #zip = new Zip();
  #looks: boolean;

  constructor(film: Film, source: Source, says: Says, looks = false) {
    super(film, source, says);
    this.#looks = looks;
  }

  async step(): Promise<"more" | "done"> {
    const { frames, rate, size } = this.film;
    if (this.n === frames) {
      const seconds = ((frames * rate[1]) / rate[0]).toFixed(3);
      const file = new Blob(this.#zip.finish(), { type: "application/zip" });
      this.made(`${frames} frames, ${seconds} s, PNG`, file);
      return "done";
    }
    if (!this.drawn) {
      await this.draw();
      return "more";
    }
    this.#png ??= new PngMaker();
    const { bytes, crc } = await this.#png.make(this.take(this.drawn), size);
    if (this.freed) return "done";
    const is = `${numberIn(this.film.parts, this.n)}`;
    if (this.#looks) {
      this.next();
      this.made(`Frame ${is}, ${size.join(" × ")}`, new Blob([bytes], { type: "image/png" }));
      return "done";
    }
    this.#zip.add({ path: `film-${is.padStart(6, "0")}.png`, bytes }, crc);
    this.next();
    return "more";
  }

  free(): void {
    if (this.letGo()) this.#png?.close();
  }
}

/** Frames from all over a film: how many there are, and which one of the file each of them is. */
export function some(frames: number): { count: number; at: (n: number) => number } {
  const count = Math.min(frames, TRIED + 1);
  // The first one also has to get everything ready, and does not count.
  return { count, at: (n) => (n === 0 ? 0 : Math.floor(((n - 0.5) * frames) / (count - 1))) };
}

/**
 * Lets a work make `count` frames of so many, and says how long all of them would take. What else
 * went on meanwhile does not count.
 */
export class MeasureWork implements Work {
  #frames: number;
  #count: number;
  #says: Says;
  #work: Work;
  #done = 0;
  #took = 0;
  /** With the first frame, which does not count otherwise. */
  #all = 0;
  /** How much there is of the frame that is being drawn, from 0 to 1. */
  #part: () => number;

  constructor(
    [frames, count]: [frames: number, count: number],
    says: Says,
    make: (says: Says) => Work,
    part: () => number,
  ) {
    [this.#frames, this.#count, this.#says, this.#part] = [frames, count, says, part];
    const done = (n: number) => {
      // It begins once more after the graphics card went away.
      if (n < this.#done) [this.#took, this.#all] = [0, 0];
      this.#done = n;
      says.done(n, count);
    };
    this.#work = make({ ...says, done, made: () => {} });
  }

  async step(until: number, rested: boolean): Promise<"more" | "done"> {
    const first = this.#count > 1 ? 1 : 0;
    const [since, before] = [performance.now(), this.#done];
    const is = await this.#work.step(until, rested);
    const took = performance.now() - since;
    this.#all += took;
    if (before >= first) this.#took += took;
    const measured = this.#done - first;
    const enough = this.#done > before && measured >= 2 && this.#took > ENOUGH;
    let one = this.#took / measured;
    if (is !== "done" && !enough) {
      const drawn = measured + (this.#done > before ? 0 : this.#part());
      if (this.#all < LONGEST || drawn + first <= 0) return "more";
      // With too little after the first one, that has to count as well.
      one = drawn >= 0.25 ? this.#took / drawn : this.#all / (drawn + first);
    }
    const seconds = (one * this.#frames) / 1000;
    this.#says.found({ seconds, frames: this.#frames, measured: Math.max(measured, 0) });
    return "done";
  }

  free(): void {
    this.#work.free();
  }
}
