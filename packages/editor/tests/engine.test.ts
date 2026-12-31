import { expect, test, vi } from "vitest";
import { Engine, NoCard } from "../src/bridge/engine.ts";
import type { Store } from "../src/bridge/keep/store.ts";
import type { PlayState, Views } from "../src/bridge/messages.ts";
import { startOf } from "../src/bridge/time.ts";
import { line } from "./line.ts";

const TAKEN = {
  new: {},
  marks: {},
  worlds: {},
  work: { quiet: -60 },
  quality: { film: "a", films: { a: {} } },
};

test("times that come too fast are left out, the newest is always shown", async () => {
  const { asks, line: worker, answer } = line();
  const engine = new Engine(worker);
  const shown = engine.show(1);
  for (let flicks = 2; flicks <= 49; flicks++) engine.show(flicks);
  engine.showSample(50);
  await answer({ ok: true, value: "" });
  await answer({ ok: true, value: "" });
  await shown;
  expect(asks).toEqual([
    { do: "show", flicks: 1 },
    { do: "showSample", flicks: 50 },
  ]);
});

test("whoever drags the time gets the numbers of the last one", async () => {
  const { asks, line: worker, answer } = line();
  const engine = new Engine(worker);
  const view = { scene: "sc_1", camera: undefined, placements: ["pl_1"] };
  const looks = [1, 2, 3, 4, 5].map((flicks) => engine.look({ ...view, flicks }));
  const said = (speed: number) => ({ leftOut: [], where: { pl_1: { p: [0, 0, 0], speed } } });
  await answer({ ok: true, value: JSON.stringify(said(1)) });
  await answer({ ok: true, value: JSON.stringify(said(5)) });
  expect(await Promise.all(looks)).toEqual([said(1), undefined, undefined, undefined, said(5)]);
  expect(asks).toEqual([1, 5].map((flicks) => ({ do: "look", ...view, flicks })));
});

test("whoever drags through a film gets the first and the last frame", async () => {
  const { asks, line: worker, answer } = line();
  const engine = new Engine(worker);
  const view = { film: "fi_1", placements: [] };
  const looks = [1, 2, 3, 4, 5].map((n) => engine.lookFilm({ ...view, n }));
  await answer({ ok: true, value: '{"shot":"sh_1"}' });
  await answer({ ok: true, value: "null" });
  expect(await Promise.all(looks)).toEqual([{ shot: "sh_1" }, ...Array(4).fill(undefined)]);
  expect(asks).toEqual([1, 5].map((n) => ({ do: "lookFilm", ...view, n })));
});

test("a failed picture does not block the next one", async () => {
  const { asks, line: worker, answer } = line();
  const engine = new Engine(worker);
  const first = expect(engine.show(1)).rejects.toThrow("no luck");
  await answer({ ok: false, why: "no luck" });
  await first;
  engine.show(2);
  expect(asks).toHaveLength(2);
});

test("a message that could not be sent does not take the answer of the next one", async () => {
  const { asks, line: worker, answer } = line();
  const send = worker.postMessage;
  worker.postMessage = () => {
    throw new Error("out of memory");
  };
  const engine = new Engine(worker);
  await expect(engine.open([])).rejects.toThrow("out of memory");
  worker.postMessage = send;
  const opened = engine.open([]);
  expect(asks).toHaveLength(1);
  await answer({ ok: true, value: '{"name":"n"}' });
  expect(await opened).toEqual({ name: "n" });
});

test("an engine that broke down is told to everyone", async () => {
  const { line: worker } = line();
  const engine = new Engine(worker);
  const said: string[] = [];
  engine.onlost = (why) => said.push(why);
  const open = expect(engine.open([])).rejects.toThrow("out of reach");
  worker.onmessage?.({ data: { broken: "out of reach" } } as MessageEvent);
  await open;
  expect(said).toEqual(["the engine stopped: out of reach"]);
});

test("without a graphics card all goes on, and with the next one every view is new", async () => {
  const { asks, line: worker, answer } = line();
  const engine = new Engine(worker);
  engine.onlost = () => expect.unreachable();
  const tell = (cardIs: object) => worker.onmessage?.({ data: { cardIs } } as MessageEvent);
  expect([engine.card.value, engine.cards.value]).toEqual([undefined, 0]);
  tell({ gone: "unplugged", wait: 1000 });
  expect([engine.card.value, engine.cards.value]).toEqual([{ gone: "unplugged", wait: 1000 }, 0]);
  const said = engine.run({ name: "history.undo" });
  expect(asks).toHaveLength(1);
  await answer({ ok: true, value: '{"refused":{"code":"badValue","say":"no"}}' });
  expect(await said).toHaveProperty("refused");
  tell({ back: true, often: false });
  expect([engine.card.value, engine.cards.value]).toEqual([{ back: true, often: false }, 1]);
});

test("closing answers everyone who is still waiting", async () => {
  const engine = new Engine(line().line);
  const all = [engine.open([]), engine.show(1), engine.show(2)];
  const closed = all.map((one) => expect(one).rejects.toThrow("closed"));
  engine.close();
  await Promise.all(closed);
});

test("a command that is refused is an answer and not an error", async () => {
  const { asks, line: worker, answer } = line();
  vi.spyOn(Date, "now").mockReturnValue(5);
  const said = new Engine(worker).run({ name: "history.undo" });
  const command = '{"name":"history.undo","by":"pe_me","when":5}';
  expect(asks).toEqual([{ do: "run", command }]);
  await answer({ ok: true, value: '{"refused":{"code":"badValue","say":"no"}}' });
  expect(await said).toEqual({ refused: { code: "badValue", say: "no" } });
});

const PLAIN = { points: 1, samples: 1, ways: 0, pictures: 1 };
const HALF = { ...PLAIN, points: 0.5 };
const cost = {
  uploaded: 0,
  draws: 0,
  triangles: 0,
  moving: 0,
  still: 0,
  unseen: 0,
  hidden: 0,
  shadows: 0,
};
const card = { shapes: 0, pictures: 0, shadows: 0, views: 0, limit: 0 };
/** What the engine says about views with these names. */
const views = (stamp: number, ids: string[], gone: string[] = []): Views => ({
  stamp,
  card,
  evaluated: stamp,
  shapes: { count: 1, bytes: 9 },
  gone,
  views: ids.map((id) => ({ id, size: [1, 1], cost, stamp, drawn: 1, say: null, plan: null })),
  waiting: 0,
  better: 0,
  wrong: [],
  pictures: 0,
  badPictures: [],
});
const canvas = (width: number, height: number) =>
  ({ width, height, transferControlToOffscreen: () => "canvas" }) as never;

test("what is new about views goes with the next picture, all of it at once", async () => {
  const { asks, line: worker, answer } = line();
  const engine = new Engine(worker);
  const usual = { what: "filmed", from: null, quality: PLAIN, hidden: false, stripes: false };
  const main = engine.addView("main", canvas(100, 50));
  const small = engine.addView("small", canvas(0, 0), { what: "above" });
  engine.setView("small", { size: [20, 10] });
  const add = { do: "addView", canvas: "canvas" };
  expect(asks.splice(0)).toEqual([
    { ...add, view: { ...usual, id: "main", size: [100, 50] } },
    { ...add, view: { ...usual, id: "small", size: [1, 1], what: "above", hidden: true } },
  ]);
  // It is not there yet, so nothing is said about it.
  engine.show(1);
  engine.show(2);
  await answer({ ok: true, value: "" });
  await main;
  const refused = expect(small).rejects.toThrow("no");
  await answer({ ok: false, why: "no" });
  await refused;
  engine.setView("main", { size: [200, 100] });
  engine.setView("main", { size: [300, 150], quality: HALF });
  await answer({ ok: true, value: "", views: views(1, ["main"]) });
  await answer({ ok: true, value: "", views: views(2, ["main"]) });
  expect(engine.views.value?.stamp).toBe(2);
  // Nobody waits for a picture now, so the last one comes again. No size is no change of it.
  engine.setView("main", { size: [0, 150] });
  engine.setView("main", { quality: PLAIN });
  await answer({ ok: true, value: "", views: views(3, ["main"]) });
  expect(asks).toEqual([
    { do: "show", flicks: 1 },
    { do: "show", flicks: 2, views: [{ id: "main", size: [300, 150], quality: HALF }] },
    { do: "show", flicks: 2, views: [{ id: "main", hidden: true, quality: PLAIN }] },
  ]);
});

test("what is on screen gets better until somebody does something", async () => {
  vi.useFakeTimers({ toFake: ["setTimeout", "clearTimeout"] });
  const { asks, line: worker, answer } = line();
  const engine = new Engine(worker);
  const shown = (stamp: number, better: number) =>
    answer({ ok: true, value: "", views: { ...views(stamp, ["main"]), better } });
  engine.show(1);
  await shown(1, 3);
  vi.advanceTimersByTime(150);
  // Whoever is busy sees only the usual ones.
  engine.show(2);
  await shown(2, 3);
  vi.advanceTimersByTime(150);
  expect(asks.splice(0)).toEqual([
    { do: "show", flicks: 1 },
    { do: "show", flicks: 2 },
  ]);
  vi.advanceTimersByTime(60);
  const better = { do: "show", flicks: 2, better: true };
  expect(asks.splice(0)).toEqual([better]);
  // From then on they come without a pause.
  await shown(3, 2);
  vi.advanceTimersByTime(1);
  expect(asks.splice(0)).toEqual([better]);
  await shown(4, 0);
  vi.advanceTimersByTime(1000);
  expect(asks).toEqual([]);
  // Not while a film plays.
  engine.show(3);
  await shown(5, 3);
  const at = { playing: true, at: 0 };
  worker.onmessage?.({ data: at } as MessageEvent);
  vi.advanceTimersByTime(1000);
  expect(asks.splice(0)).toEqual([{ do: "show", flicks: 3 }]);
  vi.useRealTimers();
});

test("one view that is gone leaves the others alone", async () => {
  const { asks, line: worker, answer } = line();
  const engine = new Engine(worker);
  const said: string[] = [];
  engine.onlost = (why) => said.push(why);
  engine.show(1);
  for (const id of ["main", "second", "third"]) engine.addView(id, canvas(9, 9));
  // Before it was even there.
  engine.dropView("third");
  await answer({ ok: true, value: "", views: views(1, []) });
  for (const _ of ["main", "second", "third", "dropped"]) await answer({ ok: true, value: "" });
  await answer({ ok: true, value: "", views: views(2, ["main"], ["second"]) });
  asks.length = 0;
  for (const id of ["main", "second", "third"]) engine.setView(id, { quality: HALF });
  await answer({ ok: true, value: "", views: views(3, ["main"]) });
  expect(asks).toEqual([{ do: "show", flicks: 1, views: [{ id: "main", quality: HALF }] }]);
  expect(said).toEqual([]);
});

test("a question goes by its name", async () => {
  const { asks, line: worker, answer } = line();
  const card = new Engine(worker).ask("engine.card");
  await answer({ ok: true, value: '{"name":"n","side":8192}' });
  expect(await card).toEqual({ name: "n", side: 8192 });
  expect(asks).toEqual([{ do: "ask", question: '{"name":"engine.card"}' }]);
});

test("an engine that broke down is gone, and one that says no is not", async () => {
  const { line: worker, answer } = line();
  const engine = new Engine(worker);
  const said: string[] = [];
  engine.onlost = (why) => said.push(why);
  const refused = expect(engine.open([])).rejects.toThrow("line 3");
  await answer({ ok: false, why: "line 3" });
  await refused;
  expect(said).toEqual([]);
  const open = expect(engine.open([])).rejects.toThrow("unreachable");
  worker.onmessage?.({ data: { broken: "unreachable" } } as MessageEvent);
  await open;
  expect(said).toEqual(["the engine stopped: unreachable"]);
  await expect(engine.show(1)).rejects.toThrow("unreachable");
});

test("what a film that plays says is nobody's answer", async () => {
  const { asks, line: worker, answer } = line();
  const engine = new Engine(worker);
  const heard: PlayState[] = [];
  engine.onplay = (now) => heard.push(now);
  const toggled = engine.play("play.toggle", { film: "fi_1" });
  const card = engine.ask("engine.card");
  expect(asks).toEqual([
    { do: "play", command: '{"name":"play.toggle","args":{"film":"fi_1"}}' },
    { do: "ask", question: '{"name":"engine.card"}' },
  ]);
  const at = (at: number) => ({ film: "fi_1", at, playing: true, missed: 0 });
  await answer({ ok: true, value: JSON.stringify(at(0)) });
  const played = { ...at(1), look: null };
  worker.onmessage?.({ data: played } as MessageEvent);
  await answer({ ok: true, value: '{"name":"n","side":8192}' });
  expect(await toggled).toEqual(at(0));
  expect(await card).toEqual({ name: "n", side: 8192 });
  expect(heard).toEqual([at(0), played]);

  // One that is refused changes nothing, so there is nothing to hear.
  const refused = { refused: { code: "unknownId", say: "no" } };
  const no = engine.play("play.stop");
  await answer({ ok: true, value: JSON.stringify(refused) });
  expect(await no).toEqual(refused);
  expect(heard).toHaveLength(2);
});

test("a frame starts where the engine says it does", () => {
  // The same numbers are in crates/kino_math/src/time.rs.
  const starts = (rate: [number, number]) => [0, 1, 13_001, 1_000_000].map((n) => startOf(n, rate));
  expect(starts([24, 1])).toEqual([0, 29_400_000, 382_229_400_000, 29_400_000_000_000]);
  expect(starts([30_000, 1001])).toEqual([0, 23_543_520, 306_089_303_520, 23_543_520_000_000]);
  expect(starts([11, 1])).toEqual([0, 64_145_455, 833_955_054_546, 64_145_454_545_455]);
});

test("an engine starts where locks are refused, and says why when it cannot", async () => {
  let said: object = { ok: true };
  class Fake {
    onmessage = (_: object) => {};
    postMessage = () => queueMicrotask(() => this.onmessage({ data: said }));
    terminate() {}
  }
  const request = vi.fn(() => Promise.reject(new Error("denied")));
  vi.stubGlobal("Worker", Fake);
  vi.stubGlobal("navigator", { locks: { request } });
  const store = { connect: () => ({ port: {}, lock: "one" }) } as unknown as Store;
  const lost = vi.fn();
  for (const [value, asked] of [
    ["", 0],
    ["held", 1],
  ]) {
    said = { ok: true, value };
    (await Engine.start(store, TAKEN)).onlost = lost;
    await new Promise((done) => setTimeout(done));
    expect(request).toHaveBeenCalledTimes(Number(asked));
  }
  expect(lost).not.toHaveBeenCalled();
  said = { ok: false, why: "there is no card" };
  await expect(Engine.start(store, TAKEN)).rejects.not.toBeInstanceOf(NoCard);
  said = { ok: false, why: "there is no card", card: true };
  await expect(Engine.start(store, TAKEN)).rejects.toThrow(new NoCard("there is no card"));
  await expect(Engine.start(store, TAKEN)).rejects.toBeInstanceOf(NoCard);
  vi.unstubAllGlobals();
});
