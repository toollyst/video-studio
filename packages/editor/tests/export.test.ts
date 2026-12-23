import { afterEach, beforeEach, expect, test, vi } from "vitest";
import { chooseCodec, codecsFor, sizeFor } from "../src/bridge/codec.ts";
import { Engine } from "../src/bridge/engine.ts";
import { type Mp4, makeVideo } from "../src/bridge/export.ts";
import type { Exports } from "../src/bridge/messages.ts";
import { keyFrames, type Rate, timestampOf } from "../src/bridge/time.ts";
import { line } from "./line.ts";

type Picture = { timestamp: number };

/** An encoder that takes everything and is done with a picture when the test says so. */
class Slow extends EventTarget {
  /** What comes out for the picture at a time. */
  static make = (timestamp: number) => ({ timestamp, avcC: [0x67, 0x64] });
  static all: Slow[] = [];
  static isConfigSupported = async () => ({ supported: true });

  waiting: number[] = [];
  state = "configured";
  output: (chunk: object, about: object) => void;
  constructor({ output }: { output: Slow["output"] }) {
    super();
    this.output = output;
    Slow.all.push(this);
  }
  configure() {}
  get encodeQueueSize() {
    return this.waiting.length;
  }
  encode({ timestamp }: Picture) {
    this.waiting.push(timestamp);
  }
  finishOne() {
    const { timestamp, avcC } = Slow.make(this.waiting.shift() ?? 0);
    const chunk = { timestamp, type: "key", byteLength: 1, copyTo: () => {} };
    const description = Uint8Array.from([1, 0x64, 0, 31, 255, 225, 0, 20, ...avcC]);
    this.output(chunk, { decoderConfig: { description } });
    this.dispatchEvent(new Event("dequeue"));
  }
  async flush() {
    while (this.waiting.length > 0) this.finishOne();
  }
  close() {
    this.state = "closed";
  }
}

const MAKE = Slow.make;
beforeEach(() => {
  Slow.all = [];
  Slow.make = MAKE;
  vi.stubGlobal("VideoEncoder", Slow);
  const frame = function (this: Picture, _: unknown, { timestamp }: Picture) {
    Object.assign(this, { timestamp, close: () => {} });
  };
  vi.stubGlobal("VideoFrame", frame);
});
afterEach(() => vi.unstubAllGlobals());

const FILM = { frames: 12, rate: [24, 1] as Rate, cuts: [0], size: [64, 36] as [number, number] };
const [CODEC] = codecsFor(FILM.size, FILM.rate);
if (!CODEC) throw new Error("there is no codec");

test("pictures are only drawn as fast as the encoder takes them", async () => {
  const [drawn, pieces]: [number[], number[]] = [[], []];
  // The row in which everybody stands who wants something of the engine.
  let last: Promise<unknown> = Promise.resolve();
  const inTurn = <T>(does: () => T) => {
    const done = last.then(does);
    last = done;
    return done;
  };
  const draw = (n: number) =>
    inTurn(() => {
      drawn.push(n);
      return new Uint8Array();
    });
  const mp4: Mp4 = {
    piece: (n) => void pieces.push(n),
    finish: () => [new Uint8Array(), new Uint8Array(), 12, 0.5],
  };
  const { signal } = new AbortController();
  const making = makeVideo(FILM, CODEC, mp4, { draw, done: () => {}, signal });
  const settle = () => new Promise((done) => setTimeout(done, 120));
  await settle();
  expect(drawn).toEqual([0, 1, 2, 3, 4]);
  // Nobody stands in the row while it waits.
  expect(await inTurn(() => "an answer")).toBe("an answer");
  for (const count of [6, 7]) {
    Slow.all[0]?.finishOne();
    await settle();
    expect(drawn).toHaveLength(count);
  }
  const timer = setInterval(() => Slow.all[0]?.finishOne(), 1);
  expect(await making).toMatchObject({ frames: 12, seconds: 0.5 });
  clearInterval(timer);
  expect(pieces).toEqual(Array.from({ length: 12 }, (_, n) => n));
  expect(Slow.all[0]?.state).toBe("closed");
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
  expect(sizeFor([1920, 1080], 720)).toEqual([1280, 720]);
  expect(sizeFor([1080, 1920], 720)).toEqual([720, 1280]);
  expect(sizeFor([2048, 858], 720)).toEqual([1718, 720]);
  const levels = (size: [number, number], fps: number) =>
    codecsFor(size, [fps, 1]).map(({ config }) => config.codec);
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
  expect(codecsFor([1920, 1080], [24, 1])[0]?.config.bitrate).toBe(9_953_280);
});

test("a codec that makes broken films is not used, whatever the browser says", async () => {
  const chosen = async () => {
    const codec = await chooseCodec(FILM.size, FILM.rate);
    return "refused" in codec ? codec.refused.say : codec.name;
  };
  expect(await chosen()).toBe("H.264");
  Slow.make = (timestamp) => ({ timestamp, avcC: [0x67, 0x67] });
  expect(await chosen()).toBe("VP9");
  // Every time is late by one picture.
  Slow.make = (timestamp) => ({ ...MAKE(timestamp), timestamp: timestamp + 41_667 });
  expect(await chosen()).toContain("cannot make a video");
  // All that were tried are closed again.
  expect(Slow.all.every(({ state }) => state === "closed")).toBe(true);
});

test("what is on its way when a film is stopped is not wanted any more", async () => {
  const { asks, line: worker, answer } = line();
  const engine = new Engine(worker);
  const heard: (Exports & { done: number })[] = [];
  const ask = { film: "fi_1", width: 64, height: 36, as: "video" } as const;
  const begin = () => engine.export(ask, (now) => heard.push(now));
  const say = (id: number, what: object) =>
    worker.onmessage?.({ data: { exporting: { id, ...what } } } as MessageEvent);
  const file = { file: new Blob(), frames: 2, seconds: 1 };

  const first = begin();
  await answer({ ok: true, value: '{"frames":2,"codec":"VP9"}' });
  say(1, { done: 1 });
  first.stop();
  say(1, { done: 2 });
  say(1, file);
  expect(await first.finished).toBe(null);
  expect(heard).toEqual([0, 1].map((done) => ({ frames: 2, codec: "VP9", done })));
  expect(asks).toEqual([
    { do: "export", id: 1, ...ask },
    { do: "stopExport", id: 1 },
  ]);
  await answer({ ok: true, value: "" });

  const second = begin();
  await answer({ ok: true, value: '{"frames":2,"codec":"VP9"}' });
  say(1, file);
  say(2, file);
  expect(await second.finished).toEqual(file);

  const third = expect(begin().finished).rejects.toThrow("no luck (try again)");
  const refused = { code: "badValue", say: "no luck", fix: "try again" };
  await answer({ ok: true, value: JSON.stringify({ refused }) });
  await third;
  const fourth = expect(begin().finished).rejects.toThrow("unplugged");
  await answer({ ok: true, value: '{"frames":2,"codec":"VP9"}' });
  worker.onmessage?.({ data: { lost: "unplugged" } } as MessageEvent);
  await fourth;
});
