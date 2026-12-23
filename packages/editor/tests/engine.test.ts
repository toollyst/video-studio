import { expect, test, vi } from "vitest";
import { Engine, type Line } from "../src/bridge/engine.ts";
import type { Ask } from "../src/bridge/messages.ts";

function line() {
  const asks: Ask[] = [];
  const line: Line = {
    postMessage: (ask: Ask) => asks.push(ask),
    terminate: () => {},
    onmessage: null,
    onerror: null,
  };
  const answer = async (data: { ok: true; value: string } | { ok: false; why: string }) => {
    line.onmessage?.({ data } as MessageEvent);
    await new Promise((done) => setTimeout(done));
  };
  return { asks, line, answer };
}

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

test("a lost graphics card is told to everyone", async () => {
  const { line: worker } = line();
  const engine = new Engine(worker);
  const said: string[] = [];
  engine.onlost = (why) => said.push(why);
  const open = expect(engine.open([])).rejects.toThrow("unplugged");
  worker.onmessage?.({ data: { lost: "unplugged" } } as MessageEvent);
  await open;
  expect(said).toEqual(["the graphics card stopped: unplugged"]);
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
