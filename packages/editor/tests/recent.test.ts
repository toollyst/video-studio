import { afterEach, beforeEach, expect, test, vi } from "vitest";

const KEY = "kopfkino.recent";
let kept: Map<string, string>;
let writes = 0;
let page: EventTarget;
/** Nobody has done anything on this page yet. */
let { did, recent }: typeof import("../src/find/recent.ts") = {} as never;

beforeEach(async () => {
  [kept, writes, page] = [new Map([[KEY, '["old","b"]']]), 0, new EventTarget()];
  vi.stubGlobal("localStorage", {
    getItem: (key: string) => kept.get(key) ?? null,
    setItem: (key: string, text: string) => {
      writes++;
      kept.set(key, text);
    },
  });
  vi.stubGlobal("addEventListener", page.addEventListener.bind(page));
  vi.useFakeTimers();
  vi.resetModules();
  ({ did, recent } = await import("../src/find/recent.ts"));
  for (const id of ["a", "b", "c", "a", "d"]) did(id);
  expect(writes).toBe(0);
});
afterEach(() => {
  vi.useRealTimers();
  vi.unstubAllGlobals();
});

const ALL = ["d", "a", "c", "b", "old"];

test("whoever asks what was done last gets all of it, written once", () => {
  expect(recent()).toEqual(ALL);
  expect(recent()).toEqual(ALL);
  vi.runAllTimers();
  expect(writes).toBe(1);
});

test("what was done is written once, half a second after the first", () => {
  vi.advanceTimersByTime(499);
  expect(writes).toBe(0);
  // Another tab does something meanwhile.
  kept.set(KEY, '["there","old","b"]');
  vi.advanceTimersByTime(1);
  expect(writes).toBe(1);
  expect(JSON.parse(kept.get(KEY) ?? "")).toEqual(["d", "a", "c", "b", "there", "old"]);
  did("e");
  vi.advanceTimersByTime(500);
  expect([writes, recent()[0]]).toEqual([2, "e"]);
});

test("a page that goes away writes before it does", () => {
  page.dispatchEvent(new Event("pagehide"));
  expect([writes, JSON.parse(kept.get(KEY) ?? "")]).toEqual([1, ALL]);
  vi.runAllTimers();
  expect(writes).toBe(1);
});
