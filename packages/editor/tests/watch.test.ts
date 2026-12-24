import { expect, test } from "vitest";
import { Engine } from "../src/bridge/engine.ts";
import { line, named } from "./line.ts";

const FILM = { do: "ask", question: '{"name":"film.frames","args":{"film":"fi_1"}}' };
const row = (name: string) => ({ id: "fi_1", order: "a0", name, size: [16, 9] });
const outline = (name: string) => JSON.stringify({ name: "n", films: [row(name)] });
const done = (changed: object[]) => JSON.stringify({ changed, undo: true, redo: false });
const renamed = (name: string) => done([{ list: "films", id: "fi_1", row: row(name) }]);

/** An open project, and how often its film was asked about. */
async function opened() {
  const { asks, line: worker, answer: send } = line();
  const engine = new Engine(worker);
  const answer = (value: string) => send({ ok: true, value });
  engine.open([]);
  await answer(outline("one"));
  const asked = () => asks.filter((ask) => JSON.stringify(ask) === JSON.stringify(FILM)).length;
  const watched = engine.watch("film.frames", { film: "fi_1" });
  return { engine, asks, answer, asked, watched };
}

test("the same question is asked once for all, and once more after many changes", async () => {
  const { engine, answer, asked, watched } = await opened();
  expect(engine.watch("film.frames", { film: "fi_1" })).toBe(watched);
  const heard: [number, number] = [0, 0];
  const stops = [watched.subscribe(() => heard[0]++), watched.subscribe(() => heard[1]++)];
  expect(asked()).toBe(1);
  expect(watched.value).toBeUndefined();
  for (let n = 0; n < 5; n++) engine.run(named("film.rename"));
  // The first answer comes only after all five were sent, and the five before the second.
  await answer('{"frames":1}');
  for (let n = 0; n < 5; n++) await answer(renamed(`${n}`));
  expect(watched.value).toEqual({ frames: 1 });
  expect(heard).toEqual([1, 1]);
  expect(asked()).toBe(2);
  await answer('{"frames":2}');
  expect([asked(), ...heard]).toEqual([3, 2, 2]);
  const before = watched.value;
  await answer('{"frames":2}');
  expect(watched.value).toBe(before);
  expect([asked(), ...heard]).toEqual([3, 2, 2]);

  // Nothing in a list changed, then nobody hears it, then somebody does again.
  engine.run(named("history.undo"));
  await answer(done([]));
  expect(asked()).toBe(4);
  await answer('{"frames":2}');
  expect(watched.value).toBe(before);
  stops[0]?.();
  stops[0]?.();
  engine.run(named("film.rename"));
  await answer(renamed("x"));
  expect(asked()).toBe(5);
  await answer('{"frames":3}');
  expect(heard).toEqual([2, 3]);
  stops[1]?.();
  engine.run(named("film.rename"));
  await answer(renamed("y"));
  expect(asked()).toBe(5);
  watched.subscribe(() => {});
  expect(asked()).toBe(6);
});

test("whoever starts, stops and starts again at once asks once", async () => {
  const { answer, asked, watched } = await opened();
  watched.subscribe(() => {})();
  watched.subscribe(() => {});
  await answer('{"frames":1}');
  expect([asked(), watched.value]).toEqual([1, { frames: 1 }]);
});

test("while a hand moves only the outline follows, and the rest when it lets go", async () => {
  const { engine, asks, answer, asked, watched } = await opened();
  const names: (string | undefined)[] = [];
  const outline = engine.watch("project.outline");
  outline.subscribe(() => names.push(outline.value?.films[0]?.name));
  watched.subscribe(() => {});
  await answer('{"frames":1}');
  const run = async (name: string, answered: string) => {
    let known: string | undefined;
    const ran = engine.run(named(name)).then(() => {
      known = outline.value?.films[0]?.name;
    });
    await answer(answered);
    await ran;
    return known;
  };
  await run("drag.begin", done([]));
  // What it changed is there before anybody hears that it was done.
  for (let n = 0; n < 10; n++) expect(await run("drag.update", renamed(`${n}`))).toBe(`${n}`);
  expect(asked()).toBe(1);
  await run("drag.commit", done([]));
  expect(asked()).toBe(2);
  expect(names).toEqual([..."0123456789"]);
  expect(engine.history.value).toEqual({ undo: true, redo: false });
  expect(asks.filter((ask) => ask.do === "ask")).toHaveLength(2);
});
