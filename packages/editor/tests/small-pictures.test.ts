import { afterEach, expect, test, vi } from "vitest";
import { Engine } from "../src/bridge/engine.ts";
import { SmallPictures } from "../src/bridge/media/small-pictures.ts";
import type { Ask, SmallPicture } from "../src/bridge/messages.ts";
import { Channel, line, named } from "./line.ts";

/** What is wanted, and what is known of it already. */
const wanted = (asks: Ask[]) =>
  asks.map((ask) => {
    if (ask.do !== "wantSmall") return ask.do;
    return ask.all.map(({ of, known }) => `${Object.values(of)[0]}${known ?? ""}`).join();
  });
const done = { ok: true as const, value: '{"changed":[],"undo":true,"redo":false}' };
const nothing = { ok: true as const, value: "" };

test("whatever may be old is asked for at once, and what came too early once more", async () => {
  const { asks, line: worker, answer } = line();
  const engine = new Engine(worker);
  const heard = ["a", "b", "c"].map((id) => engine.smallPicture({ shot: id }));
  engine.smallPicture({ shot: "nobody hears this one" });
  for (const one of heard) one.subscribe(() => {});
  const small = (shot: string, print?: string) => {
    const picture: SmallPicture = {
      print: `${print}`,
      width: 1,
      height: 1,
      points: new Uint8Array(4),
    };
    const data = { small: { of: { shot }, ...(print && { picture }) } };
    worker.onmessage?.({ data } as MessageEvent);
  };
  await vi.waitFor(() => expect(wanted(asks)).toEqual(["a,b,c"]));
  await answer(nothing);
  small("a", "1");
  small("b", "2");
  // While a hand moves something none is asked for, and after that all are.
  const letGo = engine.run(named("drag.commit"));
  await answer(done);
  await letGo;
  // The engine drew these two before it heard of that, and once more it has not to tell of `a`.
  small("c", "old");
  await vi.waitFor(() => expect(wanted(asks)).toEqual(["a,b,c", "run", "a1,b2,c"]));
  small("a", "old");
  await answer(nothing);
  small("a");
  small("b", "new");
  small("c", "3");
  expect(heard.map(({ value }) => [value?.print, value?.drawn])).toEqual([
    ["1", 1],
    ["new", 2],
    ["3", 1],
  ]);
  engine.smallPicture({ entity: "d" }).subscribe(() => {});
  await vi.waitFor(() => expect(wanted(asks).at(-1)).toBe("d"));
});

test("only so many that nobody sees are kept, and those that somebody sees always", async () => {
  const want = vi.fn(async () => {});
  const all = new SmallPictures(want);
  const seen = all.watch({ entity: "seen" });
  seen.subscribe(() => {});
  const ids = Array.from({ length: 500 }, (_, at) => `en_${at}`);
  const first = ids.map((entity) => all.watch({ entity }));
  for (const one of first) one.subscribe(() => {})();
  // The first one is looked at once more.
  first[0]?.subscribe(() => {})();
  await vi.waitFor(() => expect(want).toHaveBeenCalledOnce());
  const kept = ids.filter((entity, at) => all.watch({ entity }) === first[at]);
  expect(kept).toEqual(["en_0", ...ids.slice(301)]);
  expect(all.watch({ entity: "seen" })).toBe(seen);
  // Another project can have it too, and then it goes on.
  all.forget();
  expect(all.watch({ entity: "seen" })).toBe(seen);
  expect(all.watch({ entity: "en_499" })).not.toBe(first[499]);
});

afterEach(() => {
  vi.useRealTimers();
  vi.unstubAllGlobals();
});

test("everything goes on while a small picture is drawn, and none begins while a hand moves", async () => {
  const calls: string[] = [];
  let finish = (_?: unknown[]) => {};
  let settle = () => {};
  class Fake {
    static start = async () => new Fake();
    cardLost = () => new Promise(() => {});
    run = () => "{}";
    addView = () => {};
    play = () => '{"film":"fi_1","at":0,"playing":true,"missed":0}';
    playOn = () => calls.push("plays") && undefined;
    course = () => "null";
    takeWrites = () => [];
    tick = () => calls.push("tick");
    restsAfter = () => 2000;
    ask = () => '{"side":64}';
    setQuality = () => {};
    export = () => ({ frames: 1, rate: [24, 1], cuts: [0], parts: [0, 1], free: () => {} });
    pictureOf = () => {
      calls.push("draws a film");
      throw new Error("no card");
    };
    takeWanted = () => "[]";
    isReady = () => true;
    drawMore = () => true;
    settled = () => {
      calls.push("waits");
      return new Promise<void>((done) => {
        settle = done;
      });
    };
    smallPicture = () =>
      new Promise((resolve) => {
        calls.push("draws");
        finish = resolve;
      });
  }
  class Pace {
    took() {}
    left() {}
    free() {}
  }
  vi.doMock("../wasm/kino.js", () => ({ default: async () => {}, Engine: Fake, Pace }));
  vi.useFakeTimers({ toFake: ["setTimeout", "clearTimeout"] });
  const self = { postMessage: vi.fn(), onmessage: (_: { data: object }) => {} };
  vi.stubGlobal("self", self);
  vi.stubGlobal("MessageChannel", Channel);
  let next = () => {};
  vi.stubGlobal("requestAnimationFrame", (then: () => void) => {
    next = then;
  });
  await import("../src/bridge/worker.ts");
  const start = { do: "start", saver: { postMessage: () => {} }, lock: "engine" };
  const say = async (...asks: object[]) => {
    for (const data of asks) self.onmessage({ data });
    for (let n = 0; n < 5; n++) await new Promise((done) => setImmediate(done));
  };
  const run = (name: string) => ({ do: "run", command: JSON.stringify({ name }) });
  const want = { do: "wantSmall", all: [{ of: { shot: "a" } }, { of: { shot: "b" } }] };
  const film = { do: "addJob", id: "jb_1", title: "Film", film: "fi_1", width: 2, height: 2 };
  await say(start, { ...film, as: "pictures" });
  // Before all surfaces are ready, some of them look simple.
  expect(calls).toEqual(["waits"]);
  settle();
  await say();
  // Whether that was because the card went away is known a little later.
  await vi.advanceTimersByTimeAsync(1000);
  await say();
  expect(calls.splice(0)).toEqual(["waits", "draws a film"]);
  await say(run("drag.begin"), want);
  expect(calls).toEqual(["tick"]);
  await say(run("drag.commit"));
  expect(calls).toEqual(["tick", "tick", "waits"]);
  settle();
  await say();
  expect(calls).toEqual(["tick", "tick", "waits", "draws"]);
  // It is saved after a rest, and a film begins to play, although the picture is not there yet.
  await vi.advanceTimersByTimeAsync(5000);
  await say({ do: "play" });
  next();
  expect(calls.splice(0)).toEqual(["tick", "tick", "waits", "draws", "tick", "plays"]);
  // The next one waits until the film stands.
  finish(["1", 1, 1, new Uint8Array(4)]);
  await say();
  expect(calls).toEqual([]);
  const news = self.postMessage.mock.calls.map(([data]) => data);
  expect(news.find((one) => "small" in one)).toMatchObject({ small: { of: { shot: "a" } } });
});
