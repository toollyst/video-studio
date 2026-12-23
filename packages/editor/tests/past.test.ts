import { expect, test } from "vitest";
import { Engine } from "../src/bridge/engine.ts";
import type { Ask, Saving } from "../src/bridge/messages.ts";
import { line } from "./line.ts";

const FILES = [{ path: "project.json", bytes: new Uint8Array([1]) }];
const DONE = '{"changed":[],"undo":true,"redo":false}';
const REFUSED = '{"refused":{"code":"badValue","say":"no"}}';

/** An engine that answers at once. A command whose name begins with "bad" is refused. */
function engine(refuse = /"name":"bad/) {
  const { asks, line: worker } = line();
  worker.postMessage = (ask: Ask) => {
    asks.push(ask);
    const value = ask.do !== "run" ? "{}" : refuse.test(ask.command) ? REFUSED : DONE;
    queueMicrotask(() => worker.onmessage?.({ data: { ok: true, value } } as MessageEvent));
  };
  const commands = () => asks.flatMap((ask) => (ask.do === "run" ? [ask.command] : []));
  return { engine: new Engine(worker), commands };
}

test("another engine gets what was done, letter for letter, and of a drag what counts", async () => {
  const { engine: first, commands } = engine();
  await first.open([]);
  await first.run({ name: "lost.with.the.old.project" });
  await first.open(FILES);
  const names = [
    ["a", "drag.begin", "drag.update", "drag.update", "drag.update", "drag.commit"],
    ["bad", "history.undo", "drag.begin", "drag.update", "drag.cancel", "history.redo"],
    // The hand still holds this one.
    ["drag.begin", "drag.update"],
  ];
  for (const [n, name] of names.flat().entries()) await first.run({ name, args: { n } });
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
  for (const name of ["drag.begin", "drag.update", "drag.commit", "a"]) await one.run({ name });
  expect(one.past.changes).toHaveLength(1);
});

test("it stops at the first command that is refused, and says how far it came", async () => {
  const { engine: first } = engine();
  await first.open(FILES);
  for (const name of ["a", "b", "c", "d"]) await first.run({ name });
  const { engine: again, commands } = engine(/"name":"c"/);
  await again.goThrough(first.past);
  expect(again.missed).toBe("could not get past 2 of 4 changes: no");
  expect(commands()).toHaveLength(3);
  expect(again.past.changes).toEqual(first.past.changes.slice(0, 2));
});

test("what is saved in a folder comes from there, and what is not yet is done again", async () => {
  const folder = {} as FileSystemDirectoryHandle;
  for (const state of ["saved", "failed", "later"] as const) {
    const { asks, line: worker } = line();
    const answer = (data: object) => worker.onmessage?.({ data } as MessageEvent);
    const say = (saving: Saving) => answer({ saving });
    worker.postMessage = (ask: Ask) => {
      asks.push(ask);
      if (ask.do === "openToSave")
        say(state === "failed" ? { state, why: "full" } : { state: "saved" });
      const value = ask.do === "run" ? DONE : '{"at":0,"steps":[]}';
      queueMicrotask(() => answer({ ok: true, value }));
    };
    const first = new Engine(worker);
    await first.open(FILES);
    await first.run({ name: "a" });
    await first.openToSave(folder);
    if (state === "later") say({ state: "failed", why: "full" });
    await first.run({ name: "b" });
    asks.length = 0;
    const again = new Engine(worker);
    await again.goThrough(first.past);
    const all = state === "failed" ? ["open", "run", "run"] : [];
    expect(asks.map((ask) => ask.do)).toEqual([...all, "openToSave", "ask"]);
    expect(again.missed).toBe(
      state === "saved" ? "" : "what was done last may not have been saved",
    );
  }
});
