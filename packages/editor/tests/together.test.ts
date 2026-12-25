import { expect, test, vi } from "vitest";
import { Engine } from "../src/bridge/engine.ts";
import { Answered, Together } from "../src/bridge/watch.ts";
import { line, named } from "./line.ts";

const DONE = JSON.stringify({ changed: [], undo: true, redo: false });

test("the answers to what was asked at once are heard at once", async () => {
  const { asks, line: worker, answer: send } = line();
  const engine = new Engine(worker);
  const answer = (value: string) => send({ ok: true, value });
  engine.open([]);
  await answer(JSON.stringify({ name: "n", films: [] }));
  const about = ["fi_1", "fi_2", "fi_3"].map((film) => engine.watch("film.frames", { film }));
  const all = () => about.map(({ value }) => (value as { n?: number } | undefined)?.n);
  /** What all three were whenever one of them was heard, and when that was. */
  const heard: [turn: number, all: unknown[]][] = [];
  let turn = 0;
  for (const one of about) one.subscribe(() => heard.push([turn, all()]));
  const next = async (value: string) => {
    turn++;
    // Only when the page is drawn in between, this is another turn.
    queueMicrotask(() => turn++);
    await answer(value);
  };
  const asked = () => asks.filter((ask) => ask.do === "ask").length;
  await next('{"n":1}');
  await next('{"n":2}');
  expect(heard).toEqual([]);
  await next('{"n":3}');
  expect(heard.map(([, all]) => all)).toEqual(Array(3).fill([1, 2, 3]));
  expect(new Set(heard.map(([turn]) => turn)).size).toBe(1);

  // One of them gets no answer, and while they wait something changes twice more.
  heard.length = 0;
  for (const name of ["a", "b", "c"]) engine.run(named(name));
  for (let n = 0; n < 3; n++) await answer(DONE);
  expect(asked()).toBe(6);
  await answer('{"n":4}');
  await send({ ok: false, why: "no", card: false });
  expect(heard).toEqual([]);
  await answer('{"n":6}');
  expect(heard.map(([, all]) => all)).toEqual(Array(2).fill([4, 2, 6]));
  expect(asked()).toBe(9);
  for (const n of [7, 8, 9]) await answer(`{"n":${n}}`);
  expect(all()).toEqual([7, 8, 9]);
  expect(asked()).toBe(9);
});

test("what is not new in an answer stays the same object", async () => {
  const say = ['{"a":{"n":1},"b":[2]}', '{"a":{"n":1},"b":[3]}'];
  const one = new Answered(async () => say.shift() ?? "");
  const heard: unknown[] = [];
  one.subscribe(() => heard.push(one.value));
  await new Promise((done) => setTimeout(done));
  one.askAgain();
  await new Promise((done) => setTimeout(done));
  const [first, next] = heard as { a: object; b: number[] }[];
  expect([first?.b, next?.b]).toEqual([[2], [3]]);
  expect(next?.a).toBe(first?.a);
});

test("a question that comes later waits for no other, and nobody keeps the others from hearing", async () => {
  const said: ((text: string) => void)[] = [];
  const together = new Together();
  const make = () => new Answered(() => new Promise((go) => said.push(go)), together);
  const [first, later] = [make(), make()];
  const late: (() => void)[] = [];
  const heard: string[] = [];
  first.subscribe(() => {
    throw new Error("no luck");
  });
  first.subscribe(() => heard.push("first"));
  await Promise.resolve();
  later.subscribe(() => heard.push("later"));
  said[1]?.("[1]");
  await new Promise((done) => setTimeout(done));
  expect(heard).toEqual(["later"]);
  // What went wrong is still said, only after all have heard.
  vi.stubGlobal("queueMicrotask", (does: () => void) => late.push(does));
  said[0]?.("[2]");
  await new Promise((done) => setTimeout(done));
  vi.unstubAllGlobals();
  expect(heard).toEqual(["later", "first"]);
  expect(late).toHaveLength(1);
  expect(late[0]).toThrow("no luck");
});
