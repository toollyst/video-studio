import { afterEach, expect, test, vi } from "vitest";
import { Jobs } from "../src/bridge/jobs.ts";
import {
  type Between,
  levelsOf,
  PictureWork,
  Reader,
  type ReaderAsk,
  type ReaderSays,
} from "../src/bridge/pictures.ts";
import { Store } from "../src/bridge/store.ts";
import { Channel } from "./line.ts";

afterEach(() => void vi.unstubAllGlobals());

const LINE = "kino-picture/1 3000 2000 curved8 srgb said\n";
const LEVELS = levelsOf(LINE).map(({ rows, row }, level) => new Uint8Array(rows * row).fill(level));
const [PNG, ORIGINAL] = ["assets/9f/9f.png", "assets/9f/9f.jpg"];
const IS = {
  key: "a",
  asset: "9f",
  wanted: "file",
  files: [PNG, ORIGINAL],
  kept: "k",
};

/** A picture whose files are these, and all that came to the engine. */
function read(files: Record<string, Blob>, says: { why?: string; sum?: string } = {}, is = IS) {
  const told: (string | undefined)[] = [];
  const got = LEVELS.map(({ length }) => new Uint8Array(length));
  const kept: Record<string, Blob> = {};
  const wrong: string[] = [];
  let [next, open, largest] = [0, 0, 0];
  const how: Between = {
    file: async (path) => files[path],
    keep: (path, bytes) => {
      kept[path] = bytes;
    },
    starts: (_, line) => line.startsWith("kino-picture/1"),
    rows: (_, level, first, bytes) => {
      largest = Math.max(largest, bytes.length);
      got[level]?.set(bytes, first * (levelsOf(LINE)[level]?.row ?? 0));
    },
    ends: (_, why) => told.push(why ?? "good"),
    wrong: (_, path, sum) => {
      wrong.push(`${path} is ${sum}`);
      return "it is not what it was";
    },
    read: () => {
      open++;
      const ask = async (ask: ReaderAsk) => {
        if (says.why) throw new Error(says.why);
        // Only the first file is another one.
        if (ask !== "next" && "sum" in ask && ask.sum && says.sum && ask.file === files[PNG]) {
          return { sum: says.sum };
        }
        return ask === "next" ? { level: LEVELS[next++]?.slice() } : { line: LINE };
      };
      return { ask, close: () => open-- } as unknown as ReturnType<Between["read"]>;
    },
  };
  const work = new PictureWork(is, { done: () => {}, made: () => {} }, how);
  const all = async () => {
    while ((await work.step()) === "more");
  };
  return { work, all, told, got, kept, wrong, open: () => open, largest: () => largest };
}

const isWhole = (got: Uint8Array[]) =>
  got.every((level, at) => Buffer.compare(level, LEVELS[at] ?? new Uint8Array()) === 0);

test("a picture comes in pieces, and what was made of it is used the next time", async () => {
  expect(LEVELS).toHaveLength(12);
  const first = read({ [ORIGINAL]: new Blob(["x"]) });
  await first.all();
  expect([first.told, first.open()]).toEqual([["good"], 0]);
  expect(isWhole(first.got)).toBe(true);
  expect(first.largest()).toBeLessThanOrEqual(8 << 20);
  // Its file is not needed any more.
  const { k = new Blob() } = first.kept;
  const again = read({ k });
  await again.all();
  expect([again.told, again.kept]).toEqual([["good"], {}]);
  expect(isWhole(again.got)).toBe(true);
  // One that is not whole does not count.
  const half = read({ k: k.slice(0, k.size - 1), [ORIGINAL]: new Blob(["x"]) });
  await half.all();
  expect([half.told, half.kept.k?.size]).toEqual([["good"], k.size]);
});

test("what was made of a picture can go while it is read", async () => {
  const first = read({ [ORIGINAL]: new Blob(["x"]) });
  await first.all();
  const { k = new Blob() } = first.kept;
  /** One that is there for so many readings. */
  class Going extends Blob {
    constructor(private left: number) {
      super([k]);
    }
    override slice(from?: number, to?: number): Blob {
      if (this.left-- > 0) return k.slice(from, to);
      const gone = async () => Promise.reject(new DOMException("gone", "NotFoundError"));
      return { text: gone, arrayBuffer: gone } as unknown as Blob;
    }
  }
  // It goes before it is there at all, in its first line, and in the third level.
  for (const left of [-1, 0, 3]) {
    const files = (more: Record<string, Blob>) => ({
      get k(): Blob {
        if (left < 0) throw new DOMException("gone", "NotFoundError");
        return new Going(left);
      },
      ...more,
    });
    const it = read(files({ [ORIGINAL]: new Blob(["x"]) }));
    await it.all();
    expect([it.told, it.open(), it.kept.k?.size], `${left}`).toEqual([["good"], 0, k.size]);
    expect(isWhole(it.got), `${left}`).toBe(true);
    const alone = read(files({}));
    await expect(alone.all(), `${left}`).rejects.toThrow("its file is missing");
    expect(alone.told).toEqual(["its file is missing"]);
  }
});

test("a picture that is not there, is damaged or is cancelled says so once", async () => {
  const none = read({});
  await expect(none.all()).rejects.toThrow("its file is missing");
  const bad = read({ [ORIGINAL]: new Blob(["x"]) }, { why: "it ends too early" });
  await expect(bad.all()).rejects.toThrow("too early");
  bad.work.free();
  expect([none.told, bad.told, bad.open()]).toEqual([
    ["its file is missing"],
    ["it ends too early"],
    0,
  ]);
  const gone = read({ [ORIGINAL]: new Blob(["x"]) });
  for (let n = 0; n < 4; n++) await gone.work.step();
  gone.work.free();
  await gone.all();
  expect([gone.told, gone.open(), gone.kept]).toEqual([["it was cancelled"], 0, {}]);
});

test("a file that is not what it was is only used when no other is right", async () => {
  const [other, right] = [new Blob(["y"]), new Blob(["x"])];
  const is = { ...IS, asset: "9f".repeat(32) };
  const both = read({ [PNG]: other, [ORIGINAL]: right }, { sum: "77" }, is);
  await both.all();
  expect([both.told, both.wrong, both.open()]).toEqual([["good"], [], 0]);
  const alone = read({ [PNG]: other }, { sum: "77" }, is);
  await expect(alone.all()).rejects.toThrow("it is not what it was");
  expect([alone.told, alone.wrong]).toEqual([["it is not what it was"], [`${PNG} is 77`]]);
  expect([alone.open(), alone.kept]).toEqual([0, {}]);
  // What is not called by a SHA-256 is taken as it is.
  const named = read({ [PNG]: other }, { sum: "77" });
  await named.all();
  expect(named.told).toEqual(["good"]);
});

test("one that is cancelled in the middle of a reading lets the next job begin", async () => {
  vi.stubGlobal("MessageChannel", Channel);
  // How often the worker answers before it is busy for a long time. Before that the code that
  // reads can be on its way for as long.
  for (const answers of [-1, 0, 1, 3]) {
    let [asked, begun, gone] = [0, false, false];
    const code = new Promise<WebAssembly.Module>((come) => {
      if (answers >= 0) come({} as WebAssembly.Module);
    });
    class Slow {
      constructor() {
        begun = true;
      }
      onmessage = (_: { data: ReaderSays }) => {};
      postMessage(ask: ReaderAsk) {
        if (asked++ >= answers) return;
        const data = ask === "next" ? { level: LEVELS[asked - 2]?.slice() } : { line: LINE };
        setImmediate(() => !gone && this.onmessage({ data }));
      }
      terminate() {
        gone = true;
      }
    }
    vi.stubGlobal("Worker", Slow);
    const jobs = new Jobs({
      tell: () => {},
      made: () => {},
      broke: () => false,
      pace: () => ({ took: () => {}, left: () => undefined, free: () => {} }),
    });
    const ends: (string | undefined)[] = [];
    const how: Between = {
      file: async (path) => (path === ORIGINAL ? new Blob(["x"]) : undefined),
      keep: () => {},
      starts: () => true,
      rows: () => {},
      ends: (_, why) => ends.push(why),
      wrong: () => undefined,
      read: () => new Reader(code),
    };
    const about = (id: string) => ({ id, kind: "import", title: id, total: 0 }) as const;
    jobs.add(about("a"), (says) => new PictureWork(IS, says, how));
    await vi.waitFor(() => expect([asked, begun]).toEqual([answers + 1, true]));
    const next = vi.fn(async () => "done" as const);
    jobs.add(about("b"), () => ({ step: next, free: () => {} }));
    expect(next).not.toHaveBeenCalled();
    jobs.drop("a");
    await vi.waitFor(() => expect(next).toHaveBeenCalledOnce());
    expect([ends, gone]).toEqual([["it was cancelled"], true]);
  }
});

test("when the one who saves is gone, nobody waits for files", async () => {
  let gone = () => {};
  class Gone {
    postMessage() {}
    set onerror(tell: () => void) {
      gone = tell;
    }
  }
  vi.stubGlobal("Worker", Gone);
  const store = new Store();
  const asked = store.assets();
  gone();
  const none = { all: [], lost: [{ path: "assets", why: "the part that saves stopped" }] };
  expect([await asked, await store.assets()]).toEqual([none, none]);
});
