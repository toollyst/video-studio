import { readFileSync } from "node:fs";
import { beforeAll, expect, test } from "vitest";
import { FLICKS_PER_SECOND } from "../src/bridge/time.ts";
import { flicksPerSecond, initSync, sameEverywhere } from "../wasm/kino.js";

const read = (path: string) => readFileSync(new URL(path, import.meta.url));

beforeAll(() => {
  initSync({ module: read("../wasm/kino_bg.wasm") });
});

test("the browser engine calculates like every other", () => {
  expect(sameEverywhere()).toBe(read("../../../tests/same-everywhere.txt").toString().trim());
});

test("the editor and the engine count time the same way", () => {
  expect(flicksPerSecond()).toBe(FLICKS_PER_SECOND);
});
