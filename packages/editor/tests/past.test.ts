import { expect, test } from "vitest";
import { Engine } from "../src/bridge/engine.ts";
import type { Ask } from "../src/bridge/messages.ts";
import { line, named } from "./line.ts";

const FILES = [{ path: "project.json", bytes: new Uint8Array([1]) }];
const DONE = '{"changed":[],"undo":true,"redo":false}';
const REFUSED = '{"refused":{"code":"badValue","say":"no"}}';

/** An engine that answers at once. A command whose name begins with "bad" is refused. */
function engine(refuse = /"name":"bad/) {
  const { asks, line: worker } = line();
  worker.postMessage = (ask: Ask) => {
    asks.push(ask);
    const nothing = ask.do === "ask" ? '{"at":0,"steps":[]}' : "{}";
    const value = ask.do !== "run" ? nothing : refuse.test(ask.command) ? REFUSED : DONE;
    queueMicrotask(() => worker.onmessage?.({ data: { ok: true, value } } as MessageEvent));
  };
  const commands = () => asks.flatMap((ask) => (ask.do === "run" ? [ask.command] : []));
  return { engine: new Engine(worker), commands };
}

test("another engine gets what was done, letter for letter, and of a drag what counts", async () => {
  const { engine: first, commands } = engine();
  await first.open([]);
  await first.run(named("lost.with.the.old.project"));
  await first.open(FILES);
  const names = [
    ["a", "drag.begin", "drag.update", "drag.update", "drag.update", "drag.commit"],
    ["bad", "history.undo", "drag.begin", "drag.update", "drag.cancel", "history.redo"],
    // The hand still holds this one.
    ["drag.begin", "drag.update"],
  ];
  for (const [n, name] of names.flat().entries()) await first.run(named(name, { n }));
  const sent = commands().slice(1);
  const again = engine();
  await again.engine.goThrough(first.past);
  expect(again.commands()).toEqual([0, 1, 4, 5, 7, 11].map((n) => sent[n]));
  expect(again.engine.past.files).toBe(FILES);
  expect(again.engine.past.changes.flat()).toEqual(again.commands());
  expect(again.engine.missed).toBe("");
});

test("a commit that is refused leaves nothing of its drag", async () => {
  const { engine: one } = engine(/"name":"drag.commit"/);
  await one.open(FILES);
  for (const name of ["drag.begin", "drag.update", "drag.commit", "a"]) await one.run(named(name));
  expect(one.past.changes).toHaveLength(1);
});

test("it stops at the first command that is refused, and says how far it came", async () => {
  const { engine: first } = engine();
  await first.open(FILES);
  for (const name of ["a", "b", "c", "d"]) await first.run(named(name));
  const { engine: again, commands } = engine(/"name":"c"/);
  await again.goThrough(first.past);
  expect(again.missed).toBe("could not get past 2 of 4 changes: no");
  expect(commands()).toHaveLength(3);
  expect(again.past.changes).toEqual(first.past.changes.slice(0, 2));
});

test("what is saved somewhere is not kept here", async () => {
  const { engine: one, commands } = engine();
  await one.open(FILES);
  await one.run(named("a"));
  // The engine says what is in the folder, and then what was done to it.
  await one.openToSave({} as FileSystemDirectoryHandle);
  await one.run(named("b"));
  expect(commands()).toHaveLength(2);
  expect(one.past.isOpen).toBe(false);
  expect(one.past.changes).toEqual([]);
});
