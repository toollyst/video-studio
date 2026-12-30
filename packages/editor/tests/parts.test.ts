import { afterEach, expect, test, vi } from "vitest";
import { Engine } from "../src/bridge/engine.ts";
import { JobList } from "../src/bridge/job-list.ts";
import type { Ask, Job, News } from "../src/bridge/messages.ts";
import { Parts } from "../src/bridge/parts.ts";
import { line } from "./line.ts";

afterEach(() => {
  vi.unstubAllGlobals();
  vi.useRealTimers();
});

/** The smallest program there is. */
const EMPTY = Uint8Array.from([0, 97, 115, 109, 1, 0, 0, 0]);
const BEGIN = "the part that reads pictures and writes videos could not be fetched: ";

test("a part that is needed is fetched once, and every engine gets it", async () => {
  const get = vi.fn(async () => new Response(EMPTY));
  get.mockImplementationOnce(async () => new Response("", { status: 404 }));
  get.mockImplementationOnce(async () => new Response("<!doctype html>"));
  vi.stubGlobal("fetch", get);
  const parts = new Parts();
  const needs = (worker: ReturnType<typeof line>["line"]) =>
    worker.onmessage?.({ data: { needs: "media" } satisfies News } as MessageEvent);
  const [first, second] = [line(), line()];
  const engine = new Engine(first.line, undefined, undefined, parts);
  const states: string[] = [];
  parts.subscribe(() => states.push(parts.value.state));

  needs(first.line);
  needs(first.line);
  await vi.waitFor(() => expect(parts.value.state).toBe("failed"));
  const gone = `${BEGIN}it is not there any more, reload the page`;
  expect(first.asks).toEqual([{ do: "part", why: gone }]);
  await expect(parts.get()).rejects.toThrow(BEGIN);
  const all = await Promise.all([parts.get(), parts.get()]);
  expect(all[0]).toBe(all[1]);
  expect(states).toEqual(["getting", "failed", "getting", "failed", "getting", "here"]);
  expect(first.asks.at(-1)).toEqual({ do: "part", module: all[0] });
  expect(get).toHaveBeenCalledTimes(3);

  engine.close();
  new Engine(second.line, undefined, undefined, parts);
  needs(second.line);
  expect(second.asks).toEqual([{ do: "part", module: all[0] }]);
  expect([get.mock.calls.length, first.asks.length]).toEqual([3, 3]);
});

test("nobody reads of a part that did not come when it is there and used", async () => {
  vi.stubGlobal("fetch", async () => new Response(EMPTY));
  const [{ asks, line: worker, answer }, list, parts] = [line(), new JobList(), new Parts()];
  new Engine(worker, undefined, list, parts);
  const hears = (data: News) => worker.onmessage?.({ data } as MessageEvent);
  const adding = list.add(
    { film: "fi", width: 16, height: 9, as: "video", draws: { samples: 1, ways: 0 } },
    "Film",
  );
  await answer({ ok: true, value: "", sent: 0 });
  expect(await adding).toBeUndefined();
  const job = { title: "", total: 0, done: 0, state: "failed", canCancel: false } as const;
  const why = `${BEGIN}no luck`;
  const { id: film } = asks[0] as Extract<Ask, { do: "addJob" }>;
  hears({
    jobs: [
      { ...job, id: "jb_1", kind: "import", why },
      { ...job, id: "jb_2", kind: "import", why: "its file is missing" },
      { ...job, id: film, kind: "export", why },
    ] satisfies Job[],
  });
  hears({ again: "pictures" });
  expect(list.value.map(({ id }) => id)).toEqual(["jb_1", "jb_2", film]);
  await parts.get();
  // The film waits for somebody who wants it once more.
  expect(list.value.map(({ id }) => id)).toEqual(["jb_2", film]);
  // One that had no turn until then says it late.
  hears({ jobs: [{ ...job, id: "jb_3", kind: "import", why }] satisfies Job[] });
  hears({ again: "pictures" });
  expect(list.value.map(({ id }) => id)).toEqual(["jb_2", film]);
});

test("a part that comes slowly is waited for, but not one that stopped", async () => {
  vi.useFakeTimers();
  const get = async (_: string, { signal }: RequestInit) => {
    const start = (body: ReadableStreamDefaultController) => {
      signal?.addEventListener("abort", () => body.error(signal.reason));
      setTimeout(() => body.enqueue(EMPTY.slice(0, 4)), 25_000);
      setTimeout(() => body.enqueue(EMPTY.slice(4)), 50_000);
    };
    return new Response(new ReadableStream({ start }));
  };
  vi.stubGlobal("fetch", get);
  const parts = new Parts();
  const failed = expect(parts.get()).rejects.toThrow(`${BEGIN}nothing came for 30 seconds`);
  await vi.advanceTimersByTimeAsync(79_000);
  expect(parts.value.state).toBe("getting");
  await vi.advanceTimersByTimeAsync(2000);
  await failed;
});
