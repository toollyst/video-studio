import { afterEach, beforeEach, expect, test, vi } from "vitest";
import type { Says } from "../src/bridge/jobs.ts";
import { Jobs } from "../src/bridge/jobs.ts";
import {
  askCodecs,
  askEncoder,
  codecsFor,
  type How,
  NAMES,
  sizeFor,
  sizesFor,
  videoSizes,
  whyNot,
} from "../src/bridge/media/codec.ts";
import {
  type Film,
  MeasureWork,
  type Mp4,
  numberIn,
  type Source,
  some,
  VideoWork,
} from "../src/bridge/media/export.ts";
import { type Into, type Photos, PicturesWork, type Piece } from "../src/bridge/media/photos.ts";
import type { Mixed } from "../src/bridge/media/pictures.ts";
import { Mixing } from "../src/bridge/media/sounds.ts";
import type { Found, Job } from "../src/bridge/messages.ts";
import { keyFrames, type Rate, timestampOf } from "../src/bridge/time.ts";
import { APP, type FileSize } from "../src/defaults/defaults.ts";

type Picture = { timestamp: number };

/** What was made and has to be let go of. Doing that twice is a mistake. */
const held = new Set<object>();
function hold<T extends object>(it: T) {
  const free = () => {
    if (!held.delete(all)) throw new Error("it was let go of twice");
  };
  const all = { ...it, free };
  held.add(all);
  return all;
}

/** An encoder that takes everything and is done with a picture when the test says so. */
class Slow extends EventTarget {
  /** What comes out for the picture at a time. */
  static make = (timestamp: number) => ({ timestamp, avcC: [0x67, 0x64] });
  static all: Slow[] = [];
  static isConfigSupported = async (_: { codec: string; width: number }) => {
    now("choose");
    if (Slow.takes() !== undefined) await new Promise((done) => setTimeout(done, 2));
    return { supported: true };
  };
  /** How long it takes for a picture by itself, or for ever. */
  static takes: () => number | undefined = () => undefined;

  waiting: number[] = [];
  /** How many it was given. Whoever only tries it gives it one. */
  given = 0;
  state = "configured";
  output: (chunk: object, about: object) => void;
  error: (error: Error) => void;
  constructor({ output, error }: Pick<Slow, "output" | "error">) {
    super();
    this.output = output;
    this.error = error;
    Slow.all.push(this);
  }
  static bits: number[] = [];
  configure({ bitrate }: { bitrate: number }) {
    Slow.bits.push(bitrate);
  }
  get encodeQueueSize() {
    return this.waiting.length;
  }
  encode({ timestamp }: Picture) {
    now("encode");
    this.given++;
    this.waiting.push(timestamp);
    const ms = Slow.takes();
    if (ms !== undefined) setTimeout(() => this.finishOne(), ms);
  }
  finishOne() {
    if (this.state === "closed" || this.waiting.length === 0) return;
    const { timestamp, avcC } = Slow.make(this.waiting.shift() ?? 0);
    const chunk = { timestamp, type: "key", byteLength: 1, copyTo: () => {} };
    const description = Uint8Array.from([1, 0x64, 0, 31, 255, 225, 0, 20, ...avcC]);
    this.output(chunk, { decoderConfig: { description } });
    this.dispatchEvent(new Event("dequeue"));
  }
  async flush() {
    if (this.given > 1) now("flush");
    if (Slow.takes() === undefined) while (this.waiting.length > 0) this.finishOne();
    while (this.waiting.length > 0) await new Promise((done) => setTimeout(done));
    if (this.state === "closed") throw new Error("aborted");
  }
  close() {
    if (this.state === "closed") throw new Error("it was closed already");
    this.state = "closed";
    this.waiting = [];
  }
}

const { make: MAKE, isConfigSupported: ASK, takes: TAKES } = Slow;
const { flush: FLUSH } = Slow.prototype;
/** What was done last, and who waits until so many things were. */
let phase = "";
let until = { count: 0, go: () => {} };
function now(what: string) {
  phase = what;
  if (--until.count === 0) until.go();
}
/** How often a second went by, and how long that takes here. */
let seconds = 0;
beforeEach(() => {
  held.clear();
  seconds = 0;
  Object.assign(Slow, { all: [], make: MAKE, isConfigSupported: ASK, takes: TAKES });
  Slow.prototype.flush = FLUSH;
  vi.stubGlobal("VideoEncoder", Slow);
  const frame = function (this: object, _: unknown, { timestamp }: Picture) {
    const { free: close } = hold({});
    Object.assign(this, { timestamp, close });
  };
  vi.stubGlobal("VideoFrame", frame);
  const real = setTimeout;
  vi.stubGlobal("setTimeout", (does: () => void, ms = 0) => {
    if (ms !== 1000) return real(does, ms);
    return real(() => {
      seconds++;
      does();
    }, 2);
  });
});
afterEach(() => vi.unstubAllGlobals());

const { sizes: SIZES, ...FILES } = APP.files;
const sized = (name: string) => SIZES[name] as FileSize;
const NORMAL: How = { ...sized("normal"), codec: "any" };
const FILM: Film = { frames: 12, rate: [24, 1], cuts: [0], parts: [0, 12], size: [64, 36] };
const settle = (ms = 20) => new Promise((done) => setTimeout(done, ms));

test("a picture is called after its frame in the whole film", () => {
  const parts = [3, 5, 5, 5, 9, 12];
  expect([0, 1, 2, 3, 4].map((n) => numberIn(parts, n))).toEqual([3, 4, 9, 10, 11]);
});

/** Which graphics card there is. */
const card = { n: 1 };

const KIND = { open: false, deep: false };
/** Of a film with 64 by 36 points, in four parts. Each point says which frame and part it is of. */
function photos(
  draws: () => Promise<unknown>,
  ready = async () => true,
  notShown: string[] = [],
  { free } = hold({}),
): Photos {
  return {
    parts: async () => ((await ready()) ? [2, 2] : undefined),
    part: async (n, which): Promise<Piece> => {
      now("draw");
      await draws();
      const size = [which % 2 ? 24 : 40, which > 1 ? 15 : 21] as const;
      const points = new Uint8Array(4 * size[0] * size[1]);
      return [...size, points.fill(10 * n + which)];
    },
    notShown: () => notShown,
    free,
  };
}
/** Writes the points as they are, and a 255 at the end. */
const writer = async () => {
  now("file");
  const writes = hold({
    rows: (points: Uint8Array) => {
      now("rows");
      return new Uint8Array(points);
    },
    finish: () => {
      writes.free();
      return Uint8Array.of(255);
    },
  });
  return writes;
};

/** A row of jobs, and films to put into it. */
function row(
  draws: () => Promise<unknown> = async () => {},
  frames = 12,
  ready = async () => true,
  opens: () => Promise<unknown> = async () => {},
  notShown: string[] = [],
  mix?: () => Mixing,
  how = NORMAL,
) {
  const [drawn, pieces]: [number[], number[]] = [[], []];
  /** What came into the file, one after the other: pictures, and pieces of what is heard. */
  const stored: (number | string)[] = [];
  let told: Job[] = [];
  const made: string[] = [];
  const jobs = new Jobs({
    tell: (jobs) => {
      told = structuredClone(jobs);
    },
    made: (id) => made.push(id),
    broke: () => false,
    pace: () => hold({ took: () => {}, left: () => undefined }),
  });
  const add = (id: string, as: "video" | "pictures" = "video") => {
    const draw = async (n: number) => {
      now("draw");
      drawn.push(n);
      const one = hold({ turn: () => --rows < 0, take: () => new Uint8Array(4) });
      let rows = 3;
      await draws();
      return one;
    };
    const wasLost = async (n: number) => n !== card.n;
    const source: Source = hold({
      ready,
      draw: async (n: number) => {
        const [{ n: before }, one] = [{ ...card }, await draw(n)];
        if (before === card.n) return one;
        one.free();
        return undefined;
      },
      card: () => card.n,
      wasLost,
      notShown: () => notShown,
    });
    const mp4 = async (): Promise<Mp4> => {
      await opens();
      let heard = 0;
      return hold({
        // Each piece is for five pictures.
        needsSound: (n: number) => heard * 5 <= n,
        sound: (packets: Uint8Array) => {
          heard++;
          stored.push(new TextDecoder().decode(packets));
        },
        piece: (n: number) => {
          pieces.push(n);
          stored.push(n);
        },
        finish: () => [new Uint8Array(), new Uint8Array(), 12, 0.5] as ReturnType<Mp4["finish"]>,
      });
    };
    const about = { id, kind: "export", title: id, total: frames } as const;
    const film = { ...FILM, frames };
    jobs.add(about, (says) =>
      as === "video"
        ? new VideoWork(film, source, says, how, mp4, mix)
        : new PicturesWork(film, photos(draws, ready, notShown, source), says, [
            writer,
            KIND,
            "zip",
          ]),
    );
  };
  const end = async (state: Job["state"]) => {
    await vi.waitFor(() => expect(told[0]?.state).toBe(state), 5000);
    return told[0];
  };
  return { jobs, add, end, drawn, pieces, stored, made, told: () => told };
}
const ALL = Array.from({ length: 12 }, (_, n) => n);

test("pictures are only drawn as fast as the encoder takes them", async () => {
  const { add, end, drawn, pieces, made } = row();
  add("a");
  await settle();
  expect(drawn).toEqual([0, 1, 2, 3, 4]);
  const encoder = Slow.all[1];
  for (const count of [6, 7]) {
    encoder?.finishOne();
    await settle();
    expect(drawn).toHaveLength(count);
  }
  const timer = setInterval(() => encoder?.finishOne(), 1);
  expect(await end("done")).toMatchObject({ made: "12 frames, 0.500 s, H.264", canCancel: false });
  clearInterval(timer);
  expect([pieces, made]).toEqual([ALL, ["a"]]);
  expect([encoder?.state, held.size]).toEqual(["closed", 0]);
});

test("a film says which pictures are not in it", async () => {
  Slow.takes = () => 0;
  const all = ["a.png: gone", "b.png: gone", "c.png: cut off", "d.png: gone"];
  for (const [count, says] of [
    [0, ""],
    [1, ". Not shown: a.png: gone"],
    [3, ". Not shown: a.png: gone; b.png: gone; c.png: cut off"],
    [4, ". Not shown: a.png: gone; b.png: gone; c.png: cut off; and 1 more"],
  ] as const) {
    for (const [as, made] of [
      ["video", "12 frames, 0.500 s, H.264"],
      ["pictures", "12 frames, 0.500 s, PNG"],
    ] as const) {
      const { add, end } = row(undefined, 12, undefined, undefined, all.slice(0, count));
      add("a", as);
      expect(await end("done")).toMatchObject({ made: made + says });
    }
  }
});

/** Mixes this many pieces, "a", "b" and so on, for whoever begins. */
function mixes(count: number) {
  const all = { open: 0, begun: 0 };
  const mix = () => {
    [all.open, all.begun] = [all.open + 1, all.begun + 1];
    let left = count;
    const ask = async (): Promise<Mixed> => {
      const piece = new TextEncoder().encode("abcd"[count - left]) as Uint8Array<ArrayBuffer>;
      left--;
      return { piece, needed: [], left, said: left ? "" : "2 sounds" };
    };
    const reader = { ask, close: () => void all.open-- } as never;
    return new Mixing({ list: new Uint8Array(), files: new Map() }, reader, "1");
  };
  return { all, mix };
}

test("what is heard is in the file before the pictures that it is heard with", async () => {
  Slow.takes = () => 0;
  const { all, mix } = mixes(4);
  const { add, end, stored } = row(undefined, 12, undefined, undefined, ["a.png: gone"], mix);
  add("a");
  const made = "12 frames, 0.500 s, H.264 and AAC, 2 sounds. Not shown: a.png: gone";
  expect(await end("done")).toMatchObject({ made });
  // What is left when the pictures are over comes behind them.
  const [first, second, third] = [ALL.slice(0, 5), ALL.slice(5, 10), ALL.slice(10)];
  const at = ["a", "b", "c"].map((piece) => stored.indexOf(piece));
  expect(stored.filter((is) => typeof is === "string").join("")).toBe("abcd");
  expect(stored.filter((is) => typeof is === "number")).toEqual(ALL);
  for (const [piece, frames] of [first, second, third].entries())
    for (const n of frames) expect(stored.indexOf(n)).toBeGreaterThan(at[piece] ?? 99);
  expect([all, held.size]).toEqual([{ open: 0, begun: 1 }, 0]);
});

test("what is heard begins once more with the film, and nothing is left of it", async () => {
  const { all, mix } = mixes(3);
  const { jobs, add, end, stored } = row(undefined, 12, undefined, undefined, [], mix);
  add("a");
  await settle();
  jobs.do({ name: "job.pause", args: { job: "a" } });
  const encoder = Slow.all[1];
  encoder?.close();
  encoder?.error(Object.assign(new Error("taken"), { name: "QuotaExceededError" }));
  await settle();
  Slow.takes = () => 0;
  stored.length = 0;
  jobs.do({ name: "job.resume", args: { job: "a" } });
  await end("done");
  expect(stored.filter((is) => typeof is === "string").join("")).toBe("abc");
  expect([all, held.size]).toEqual([{ open: 0, begun: 2 }, 0]);
  Slow.takes = () => undefined;
  add("b");
  await vi.waitFor(() => expect(all.open).toBe(1));
  jobs.do({ name: "job.cancel", args: { job: "b" } });
  await settle();
  expect([all.open, held.size]).toEqual([0, 0]);
});

test("a film goes on with another graphics card", async () => {
  Slow.takes = () => 0;
  let count = 0;
  const { add, end, drawn, stored } = row(async () => {
    if (++count === 6) card.n++;
  });
  add("a");
  await end("done");
  expect(drawn).toEqual([0, 1, 2, 3, 4, 5, 5, 6, 7, 8, 9, 10, 11]);
  expect([stored, held.size]).toEqual([ALL, 0]);
});

test("a film whose encoder went away with the graphics card begins once more", async () => {
  const { add, end, stored } = row();
  add("a");
  await settle();
  const encoder = Slow.all[1];
  for (const loses of [true, false]) {
    if (loses) card.n++;
    const now = loses ? encoder : Slow.all.at(-1);
    now?.close();
    now?.error(new Error("the GPU process is gone"));
    if (!loses) break;
    await vi.waitFor(() => expect(Slow.all[3]?.given).toBeGreaterThan(3));
  }
  // The second one had no such reason.
  expect(await end("failed")).toMatchObject({ why: "the GPU process is gone" });
  stored.length = 0;
  Slow.takes = () => 0;
  add("b");
  await vi.waitFor(() => expect(stored).toEqual(ALL), 5000);
  expect(held.size).toBe(0);
});

test("no picture of a film is drawn before all surfaces are ready", async () => {
  const waits: (() => void)[] = [];
  // The first time a picture on a surface is missing.
  const ready = () => new Promise<boolean>((done) => waits.push(() => done(waits.length > 1)));
  const { jobs, add, drawn } = row(undefined, 2, ready);
  add("a");
  for (const [n, before] of [[], [], [0]].entries()) {
    await vi.waitFor(() => expect(waits).toHaveLength(n + 1));
    await settle();
    expect(drawn).toEqual(before);
    // The second one is cancelled while it waits.
    if (before.length === 1) jobs.do({ name: "job.cancel", args: { job: "a" } });
    waits.at(-1)?.();
  }
  await settle();
  expect([drawn, held.size]).toEqual([[0], 0]);
});

test("whoever cancels a film does not wait for what writes it", async () => {
  Slow.takes = () => 0;
  const { promise, resolve } = Promise.withResolvers<void>();
  const opens = vi.fn(() => promise);
  const { jobs, add } = row(undefined, 12, undefined, opens);
  add("a");
  await vi.waitFor(() => expect(opens).toHaveBeenCalledOnce());
  jobs.do({ name: "job.cancel", args: { job: "a" } });
  const step = vi.fn(async () => "done" as const);
  const next = { id: "b", kind: "export", title: "b", total: 0 } as const;
  jobs.add(next, () => ({ step, free: () => {} }));
  await vi.waitFor(() => expect(step).toHaveBeenCalledOnce());
  // It comes all the same, and is let go of.
  resolve();
  await settle();
  expect(held.size).toBe(0);
  const refuses = row(undefined, 12, undefined, () => Promise.reject(new Error("no connection")));
  refuses.add("c");
  expect(await refuses.end("failed")).toMatchObject({ why: "no connection" });
  expect(held.size).toBe(0);
});

test("nothing is left of a job that is cancelled", { timeout: 30_000 }, async () => {
  let seed = 7;
  const dice = (sides: number) => {
    seed = (seed * 48_271) % 0x7fffffff;
    return seed % sides;
  };
  Slow.takes = () => dice(3);
  const { jobs, add, told, made } = row(() => settle(dice(2)));
  const [phases, late] = [new Set<string>(), new Set<string>()];
  let whole = 0;
  for (let n = 0; n < 200; n++) {
    const id = `${n}`;
    // A video is chosen a codec for, and has a grey picture and an end besides its own. Its
    // first and its last thing come by chance too seldom.
    const there = new Promise<void>((go) => {
      until = { count: [0, 1, 0, 27][n % 10] || 1 + dice(n % 2 ? 27 : 24), go };
    });
    add(id, n % 2 ? "video" : "pictures");
    // Some end before that.
    await Promise.race([there, settle(100)]);
    if (dice(2)) await settle(1);
    if (dice(4) === 0) {
      jobs.do({ name: "job.pause", args: { job: id } });
      await settle(dice(5));
    }
    if (jobs.do({ name: "job.cancel", args: { job: id } })) whole++;
    else {
      phases.add(phase);
      late.add(id);
      expect(told()).toEqual([]);
    }
  }
  await settle(50);
  expect([...phases].sort()).toEqual(["choose", "draw", "encode", "file", "flush", "rows"]);
  expect(late.size).toBeGreaterThan(100);
  expect(made).toHaveLength(whole);
  expect(made.filter((id) => late.has(id))).toEqual([]);
  expect(held.size).toBe(0);
  expect(Slow.all.filter(({ state }) => state !== "closed")).toEqual([]);
  expect(told().filter(({ canCancel }) => canCancel)).toEqual([]);
});

test("the parts of a picture lie side by side in its file", async () => {
  /** All that the work says and makes. */
  const does = async (into: Into, frames: number) => {
    const [done, made]: [number[][], [string, Blob | undefined, boolean][]] = [[], []];
    const says = {
      done: (...how: number[]) => void done.push(how),
      made: (...is: [string, Blob | undefined, boolean]) => void made.push(is),
      found: () => {},
    };
    const film = { ...FILM, frames, parts: [7, 7 + frames] };
    const all = photos(async () => {}, undefined, ["a.png: gone"]);
    const work = new PicturesWork(film, all, says, [writer, KIND, into]);
    // It has no time at all, so it writes as little as it can at once.
    while ((await work.step(0)) === "more");
    work.free();
    expect(held.size).toBe(0);
    return { done, made: made[0] };
  };
  const wanted = (n: number) => {
    const point = (x: number, y: number) => 10 * n + (x < 40 ? 0 : 1) + (y < 21 ? 0 : 2);
    const all = Array.from({ length: 64 * 36 * 4 }, (_, at) => point((at >> 2) % 64, at >> 8));
    return [...all, 255];
  };
  const one = await does("one", 1);
  expect(one.done).toEqual([1, 2, 3, 4].map((n) => [n, 4]));
  const [says, file, lacks] = one.made ?? [];
  expect([says, lacks]).toEqual(["Frame 7, 64 × 36. Not shown: a.png: gone", true]);
  expect([...new Uint8Array((await file?.arrayBuffer()) ?? [])]).toEqual(wanted(0));

  // In a folder nothing that is there is written over.
  const files = new Map<string, Blob>();
  const folder = (name: string) => ({
    name,
    getDirectoryHandle: async (name: string, how?: { create: boolean }) => {
      if (name === "a") throw new DOMException("it is a file", "TypeMismatchError");
      if (name !== "a 2" && !how?.create) throw new DOMException("", "NotFoundError");
      return folder(name);
    },
    getFileHandle: async (path: string) => ({
      createWritable: async () => {
        let bytes = new Blob();
        return {
          write: async (is: Blob) => {
            bytes = is;
          },
          close: async () => void files.set(`${name}/${path}`, bytes),
        };
      },
    }),
  });
  const into = folder("all") as unknown as FileSystemDirectoryHandle;
  const many = await does({ folder: into, name: "a" }, 2);
  expect(many.done).toEqual([
    [1, 2],
    [2, 2],
  ]);
  const said = '2 frames, 0.083 s, PNG, in the folder "a 3". Not shown: a.png: gone';
  expect(many.made).toEqual([said, undefined, true]);
  expect([...files.keys()]).toEqual(["a 3/film-000007.png", "a 3/film-000008.png"]);
  const second = await files.get("a 3/film-000008.png")?.arrayBuffer();
  expect([...new Uint8Array(second ?? [])]).toEqual(wanted(1));
});

test("an encoder that never answers is not waited for", async () => {
  const tries = /^this browser cannot make a video: it has none of .* No answer came for (.*)$/;
  for (const [silent, on] of [
    ["flush", Slow.prototype],
    ["isConfigSupported", Slow],
  ] as const) {
    Object.assign(on, { [silent]: () => new Promise(() => {}) });
    const { add, end } = row();
    seconds = 0;
    add("a");
    const [, all] = (await end("failed"))?.why?.match(tries) ?? [];
    expect(all?.split(", ")).toHaveLength(4);
    expect([seconds, held.size]).toEqual([40, 0]);
    Object.assign(Slow, { isConfigSupported: ASK });
    Slow.prototype.flush = FLUSH;
  }
  expect(Slow.all.every(({ state }) => state === "closed")).toBe(true);

  const { jobs, add, end, drawn } = row(undefined, 24);
  add("a");
  await vi.waitFor(() => expect(drawn).toHaveLength(5));
  const encoder = Slow.all.at(-1);
  // It makes ten. Then it only says something now and then, and after that nothing any more.
  for (let n = 0; n < 14; n++) {
    if (n < 10) encoder?.finishOne();
    else encoder?.dispatchEvent(new Event("dequeue"));
    seconds = 0;
    await vi.waitFor(() => expect(seconds).toBeGreaterThan(9), { interval: 1 });
  }
  jobs.do({ name: "job.pause", args: { job: "a" } });
  await settle(100);
  expect(seconds).toBeLessThan(30);
  jobs.do({ name: "job.resume", args: { job: "a" } });
  seconds = 0;
  expect(await end("failed")).toMatchObject({
    why: "the encoder has not answered for 30 seconds",
  });
  expect([seconds, drawn.length]).toEqual([30, 15]);
  expect([encoder?.state, held.size]).toEqual(["closed", 0]);
});

test("a film begins once more when the browser took the encoder away", async () => {
  const { jobs, add, end, drawn, pieces, told } = row(async () => {
    // The card goes on with a picture that it has begun, so this one is there after the rest.
    if (Slow.takes() === undefined && drawn.length === 4) rest();
  });
  const rest = () => jobs.do({ name: "job.pause", args: { job: "a" } });
  add("a");
  await settle();
  expect([told()[0]?.state, pieces]).toEqual(["paused", []]);
  const take = (encoder: Slow | undefined) => {
    encoder?.close();
    encoder?.error(Object.assign(new Error("taken"), { name: "QuotaExceededError" }));
  };
  take(Slow.all[1]);
  await settle();
  expect(told()[0]?.state).toBe("paused");
  Slow.takes = () => 0;
  [drawn.length, pieces.length] = [0, 0];
  jobs.do({ name: "job.resume", args: { job: "a" } });
  await end("done");
  expect([drawn, pieces, held.size]).toEqual([ALL, ALL, 0]);
  // Without a rest it is as wrong as anything else.
  Slow.takes = () => undefined;
  add("b");
  await settle();
  take(Slow.all.at(-1));
  expect(await end("failed")).toMatchObject({ why: "taken" });
});

test("times never drift and always grow", () => {
  for (const [a, b] of [
    [24, 1],
    [30_000, 1001],
    [24_000, 1001],
  ] as Rate[]) {
    let before = -1;
    let wrong = 0;
    for (let n = 0; n <= 1_000_000; n++) {
      const is = timestampOf(n, [a, b]);
      // Both sides are whole numbers that a number holds exactly.
      if (Math.abs(is * a - n * b * 1e6) * 2 > a || is <= before) wrong++;
      before = is;
    }
    expect(wrong).toBe(0);
  }
  expect(timestampOf(1, [24, 1])).toBe(41_667);
  expect(timestampOf(1_000_000, [30_000, 1001])).toBe(33_366_666_667);
});

test("a player can begin at every shot and every two seconds", () => {
  expect([...keyFrames(60, [0, 7, 57], [24, 1])]).toEqual([0, 7, 55, 57]);
  expect([...keyFrames(120, [0, 60], [24, 1])]).toEqual([0, 48, 60, 108]);
  expect([...keyFrames(120, [0], [30_000, 1001])]).toEqual([0, 60]);
  expect([...keyFrames(3, [0, 1], [1, 2])]).toEqual([0, 1, 2]);
});

test("sizes are even, and levels are the lowest that are enough", () => {
  for (const [size, short, most, is] of [
    [[1920, 1080], 720, 8192, [1280, 720]],
    [[1080, 1920], 720, 8192, [720, 1280]],
    [[2048, 858], 720, 8192, [1718, 720]],
    [[4000, 100], 720, 8192, [8192, 204]],
    [[4000, 100], 1080, 8192, [8192, 204]],
    [[100, 4000], 720, 8192, [204, 8192]],
    [[90_000, 1], 720, 4095, [4094, 2]],
  ] as [[number, number], number, number, [number, number]][]) {
    expect(sizeFor(size, short, most)).toEqual(is);
  }
  const levels = (size: [number, number], fps: number) =>
    codecsFor(size, [fps, 1], NORMAL).map(({ config }) => config.codec);
  expect(levels([1920, 1080], 24)).toEqual([
    "avc1.640028",
    "avc1.42E028",
    "vp09.00.40.08.01.01.13.01.00",
    "av01.0.08M.08",
  ]);
  expect(levels([1280, 720], 24)[0]).toBe("avc1.64001f");
  expect(levels([1080, 1920], 24)[3]).toBe("av01.0.08M.08");
  // Because of the bits in a second.
  expect(levels([1920, 1080], 30)[3]).toBe("av01.0.09M.08");
  expect(levels([16_000, 9000], 60)).toEqual([
    "avc1.640034",
    "avc1.42E034",
    "vp09.00.51.08.01.01.13.01.00",
    "av01.0.13M.08",
  ]);
  expect(codecsFor([1920, 1080], [24, 1], NORMAL)[0]?.config.bitrate).toBe(9_953_280);
});

test("a film has its own size, and what comes nearest where that cannot be done", () => {
  const [card, odd, encoder] = [/8192 points/, /even/, /cannot make a video/];
  const upTo = (most: number) => (size: [number, number]) => Math.min(...size) <= most;
  for (const [film, works, why, near] of [
    [[1920, 804], upTo(9000), /^$/, undefined],
    [[1921, 1081], undefined, /^$/, undefined],
    [[1921, 1081], upTo(9000), odd, "1920,1080"],
    [[1923, 1], upTo(9000), odd, "1924,2"],
    [[1921, 1081], upTo(1079), odd, "1280,720"],
    [[9000, 100], undefined, card, "8192,92"],
    [[9000, 100], upTo(9000), card, "8192,92"],
    [[3840, 2160], upTo(1440), encoder, "2560,1440"],
    [[3840, 2160], upTo(1000), encoder, "1280,720"],
    // Then whoever makes it says why.
    [[3840, 2160], upTo(0), /^$/, undefined],
  ] as [[number, number], ((size: [number, number]) => boolean) | undefined, RegExp, string?][]) {
    const [own, ...others] = sizesFor(film, 8192, FILES, works);
    expect([own?.short, own?.size]).toEqual(["film", film]);
    expect(own?.why).toMatch(why);
    expect(others.find(({ short }) => short === "near")?.size.join()).toBe(near);
  }
});

test("a codec that makes broken films is not used, whatever the browser says", async () => {
  Slow.takes = () => 0;
  const chosen = async () => {
    const { add, end } = row();
    add("a");
    return (await end("done"))?.made?.split(", ").at(-1);
  };
  expect(await chosen()).toBe("H.264");
  Slow.make = (timestamp) => ({ timestamp, avcC: [0x67, 0x67] });
  expect(await chosen()).toBe("VP9");
  // Every time is late by one picture.
  Slow.make = (timestamp) => ({ ...MAKE(timestamp), timestamp: timestamp + 41_667 });
  const { add, end } = row();
  add("a");
  expect((await end("failed"))?.why).toContain("cannot make a video: it has none of avc1");
  // All that were tried are closed again.
  expect(Slow.all.every(({ state }) => state === "closed")).toBe(true);
});

test("a level is enough for the points, the pictures and the bits of a film", () => {
  // What the standard allows: blocks in a picture, blocks in a second, and million bits in one.
  const most: Record<string, [number, number, number]> = {
    "1f": [3600, 108_000, 14],
    "20": [5120, 216_000, 20],
    "28": [8192, 245_760, 20],
    "2a": [8704, 522_240, 50],
    "32": [22_080, 589_824, 135],
    "33": [36_864, 983_040, 240],
    "34": [36_864, 2_073_600, 240],
  };
  for (const size of [
    [1280, 720],
    [1920, 1080],
    [3840, 2160],
  ] as [number, number][]) {
    for (const fps of [24, 30, 60]) {
      const bits = (["small", "normal", "large"] as const).map((quality) => {
        const all = codecsFor(size, [fps, 1], { ...sized(quality), codec: "any" });
        const { codec, bitrate = 0 } = all[0]?.config ?? { codec: "" };
        const [blocks, rate, million] = most[codec.slice(-2)] ?? [0, 0, 0];
        const [wide, high] = size;
        const is = Math.ceil(wide / 16) * Math.ceil(high / 16);
        expect([is <= blocks, is * fps <= rate, bitrate <= million * 1e6]).toEqual([
          true,
          true,
          true,
        ]);
        return bitrate;
      });
      expect(bits).toEqual([...bits].sort((a, b) => a - b));
      expect(new Set(bits).size).toBe(3);
    }
  }
  // More than there can be is not asked for.
  const huge = codecsFor([7680, 4320], [60, 1], { ...sized("large"), codec: "any" });
  expect(huge.map(({ config }) => (config.bitrate ?? 0) / 1e6)).toEqual([240, 240, 120, 40]);
});

test("everybody sees which codecs a browser has, and why not the others", async () => {
  const starts = { "H.264": "avc1", VP9: "vp09", AV1: "av01" };
  const all = [...NAMES];
  let n = 0;
  for (const [has, broken] of [
    [all, false],
    [["H.264"], false],
    [["VP9"], false],
    [["VP9", "AV1"], false],
    [[], false],
    // It says that it has all of them, and what it makes of H.264 cannot be played.
    [["VP9", "AV1"], true],
  ] as [(typeof all)[number][], boolean][]) {
    Slow.takes = () => 0;
    Slow.isConfigSupported = async ({ codec }) => {
      return { supported: broken || has.some((name) => codec.startsWith(starts[name])) };
    };
    if (broken) Slow.make = (timestamp) => ({ timestamp, avcC: [0x67, 0x67] });
    // What is known about a size and a rate stays known.
    const [size, rate]: [[number, number], Rate] = [
      [640, 360],
      [++n, 1],
    ];
    await askCodecs(size, rate, NORMAL);
    const why = all.map((codec) => whyNot(size, rate, { ...NORMAL, codec }));
    const no = "this browser cannot make it with 640 × 360 points";
    expect(why).toEqual(all.map((name) => (has.includes(name) ? "" : no)));
  }
  // A codec can do less than another one. Then there are other sizes with it.
  Slow.isConfigSupported = async ({ codec, width }) => {
    return { supported: !codec.startsWith("vp09") || width < 1500 };
  };
  Slow.make = MAKE;
  for (const [codec, near] of [
    ["H.264", undefined],
    ["VP9", "1280,720"],
    ["any", undefined],
  ] as const) {
    const how: How = { ...sized("large"), codec };
    await askEncoder([1920, 1080], [24, 1], 8192, FILES, how);
    const sizes = videoSizes([1920, 1080], [24, 1], 8192, FILES, how);
    expect(sizes.find(({ short }) => short === "near")?.size.join()).toBe(near);
  }
  vi.stubGlobal("VideoEncoder", undefined);
  await askCodecs([640, 360], [99, 1], NORMAL);
  const none = whyNot([640, 360], [99, 1], { ...NORMAL, codec: "AV1" });
  expect(none).toBe("this browser has no encoder");
});

test("a video has the codec that was asked for, or none", async () => {
  Slow.takes = () => 0;
  const film = async (how: How, state: Job["state"]) => {
    const { add, end } = row(undefined, 12, undefined, undefined, [], undefined, how);
    add("a");
    return end(state);
  };
  for (const codec of NAMES) {
    const { made } = (await film({ ...sized("small"), codec }, "done")) ?? {};
    expect(made?.split(", ").at(-1)).toBe(codec);
  }
  // Each time it is tried first, and then the film is made.
  const bits = [];
  for (const quality of ["small", "normal", "large"] as const) {
    Slow.bits = [];
    await film({ ...sized(quality), codec: "H.264" }, "done");
    expect(new Set(Slow.bits).size).toBe(1);
    bits.push(Slow.bits[0]);
  }
  expect(bits).toEqual([3871, 11_059, 27_648]);
  Slow.isConfigSupported = async ({ codec }) => ({ supported: !codec.startsWith("vp09") });
  const { why } = (await film({ ...sized("small"), codec: "VP9" }, "failed")) ?? {};
  expect(why).toContain("cannot make a video: it has none of vp09");
  expect(why).not.toContain("avc1");
});

test("some frames from all over a film say how long all of them take", async () => {
  expect(some(1)).toMatchObject({ count: 1 });
  for (const frames of [1, 2, 5, 11, 12, 120, 5000]) {
    const { count, at } = some(frames);
    const all = Array.from({ length: count }, (_, n) => at(n));
    expect(count).toBe(Math.min(frames, 11));
    expect(all.every((n) => Number.isInteger(n) && n >= 0 && n < frames)).toBe(true);
    expect(all).toEqual([...all].sort((a, b) => a - b));
    // The last ones are as far from the end as the others are from each other.
    if (frames > 50) expect(frames - (all.at(-1) ?? 0)).toBeLessThan(frames / 10);
  }

  let clock = 0;
  vi.spyOn(performance, "now").mockImplementation(() => clock);
  const found: Found[] = [];
  const [done, free] = [vi.fn(), vi.fn()];
  /** The first one takes ten seconds, and every other one `ms` in two steps. */
  const measure = async (frames: number, count: number, ms: number, first = 10_000) => {
    let [n, half] = [0, false];
    const says = { done, made: () => {}, found: (is: Found) => found.push(is) };
    const make = (says: Says) => ({
      step: async () => {
        clock += (n === 0 ? first : ms) / 2;
        half = !half;
        if (!half) says.done(++n, count);
        return n === count ? "done" : "more";
      },
      free,
    });
    const work = new MeasureWork([frames, count], says, make, () => (half ? 0.5 : 0));
    while ((await work.step(0, false)) === "more") clock += 777;
    work.free();
    return found.pop();
  };
  expect(await measure(100, 11, 300)).toEqual({ seconds: 30, frames: 100, measured: 10 });
  expect(done).toHaveBeenLastCalledWith(11, 11);
  // Nobody waits for minutes to hear that it takes hours.
  expect(await measure(1000, 11, 9000)).toEqual({ seconds: 9000, frames: 1000, measured: 2 });
  expect(await measure(1, 1, 0)).toEqual({ seconds: 10, frames: 1, measured: 1 });
  // And nobody waits for whole frames when a single one takes minutes.
  expect(await measure(100, 11, 40_000)).toEqual({ seconds: 4000, frames: 100, measured: 0 });
  expect(await measure(100, 11, 9000, 80_000)).toEqual({
    ...{ seconds: 8000, frames: 100, measured: 0 },
  });
  expect(free).toHaveBeenCalledTimes(5);
  vi.restoreAllMocks();
});
