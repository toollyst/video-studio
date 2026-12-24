import { afterEach, expect, test, vi } from "vitest";
import { Engine } from "../src/bridge/engine.ts";
import type { Answer, Ask } from "../src/bridge/messages.ts";
import { line, named } from "./line.ts";

const kinds = (asks: Ask[]) =>
  asks.flatMap((ask) =>
    ask.do === "smallPicture"
      ? "shot" in ask.of
        ? ask.of.shot
        : []
      : ask.do === "ask"
        ? []
        : ask.do,
  );
const small = (print: string): Answer => {
  return { ok: true, value: "", small: { print, width: 1, height: 1, points: new Uint8Array(4) } };
};
const done = { ok: true as const, value: '{"changed":[],"undo":true,"redo":false}' };

test("small pictures wait for the big one, for a hand and for nobody else", async () => {
  const { asks, line: worker, answer } = line();
  const engine = new Engine(worker);
  const heard = ["a", "b", "c", "d"].map((id) => engine.shotPicture(id));
  engine.shotPicture("nobody hears this one");
  for (const one of heard) one.subscribe(() => {});
  await vi.waitFor(() => expect(kinds(asks)).toEqual(["a"]));
  // The big one comes right after the small one that is on its way.
  const look = engine.lookFilm({ film: "fi_1", n: 1, placements: [] });
  await answer(small("1"));
  expect(kinds(asks)).toEqual(["a", "lookFilm"]);
  await answer({ ok: true, value: "null" });
  await look;
  expect(kinds(asks)).toEqual(["a", "lookFilm", "b"]);

  // While a hand moves something none begins. After that all are asked for once more.
  const begin = engine.run(named("drag.begin"));
  await answer(small("2"));
  await answer(done);
  await begin;
  await answer(small("3"));
  expect(kinds(asks).slice(3)).toEqual(["run", "c"]);
  const commit = engine.run(named("drag.commit"));
  await answer(done);
  await commit;
  await vi.waitFor(() => expect(asks.at(-1)).toMatchObject({ of: { shot: "a" }, known: "1" }));
  await answer({ ok: true, value: "" });
  expect(heard[0]?.value).toMatchObject({ print: "1", drawn: 1 });
  await answer(small("new"));
  expect(heard[1]?.value).toMatchObject({ print: "new", drawn: 2 });

  await answer(small("3"));
  await answer(small("4"));

  // The same goes for a film that plays, from when that is asked for until it stops by itself.
  const now = { film: "fi_1", at: 0, playing: true, missed: 0 };
  const toggled = engine.play("play.toggle", { film: "fi_1" });
  const waits = asks.length;
  engine.shotPicture("e").subscribe(() => {});
  await new Promise((resolve) => setTimeout(resolve, 20));
  expect(asks).toHaveLength(waits);
  await answer({ ok: true, value: JSON.stringify(now) });
  await toggled;
  const before = asks.length;
  const renamed = engine.run(named("shot.rename"));
  await answer({
    ok: true,
    value: done.value.replace("[]", '[{"list":"shots","id":"a","row":null}]'),
  });
  await renamed;
  await new Promise((resolve) => setTimeout(resolve, 20));
  expect(kinds(asks.slice(before))).toEqual(["run"]);
  worker.onmessage?.({ data: { ...now, playing: false, look: null } } as MessageEvent);
  expect(kinds(asks.slice(before))).toEqual(["run", "a"]);
});

afterEach(() => {
  vi.useRealTimers();
  vi.unstubAllGlobals();
});

test("nothing is saved or played while a small picture is drawn, and both go on after it", async () => {
  const calls: string[] = [];
  let finish = () => {};
  class Fake {
    static start = async () => new Fake();
    cardLost = () => new Promise(() => {});
    run = () => "{}";
    play = () => '{"film":"fi_1","at":0,"playing":true,"missed":0}';
    playOn = () => calls.push("plays") && undefined;
    takeWrites = () => [];
    tick = () => calls.push("tick");
    smallPicture = () =>
      new Promise<void>((resolve) => {
        calls.push("draws");
        finish = () => {
          calls.push("drawn");
          resolve();
        };
      });
  }
  vi.doMock("../wasm/kino.js", () => ({ default: async () => {}, Engine: Fake }));
  vi.useFakeTimers();
  const self = { postMessage: vi.fn(), onmessage: (_: { data: object }) => {} };
  vi.stubGlobal("self", self);
  let next = () => {};
  vi.stubGlobal("requestAnimationFrame", (then: () => void) => {
    next = then;
  });
  await import("../src/bridge/worker.ts");
  const start = { do: "start", saver: { postMessage: () => {} }, lock: "engine" };
  for (const ask of [start, { do: "run" }, { do: "play" }, { do: "smallPicture" }]) {
    self.onmessage({ data: ask });
  }
  await vi.advanceTimersByTimeAsync(5000);
  next();
  expect(calls).toEqual(["tick", "draws"]);
  finish();
  await vi.advanceTimersByTimeAsync(0);
  expect(calls).toEqual(["tick", "draws", "drawn", "tick", "plays"]);
  expect(self.postMessage).toHaveBeenCalledTimes(4);
});
