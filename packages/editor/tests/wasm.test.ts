import { readdirSync, readFileSync } from "node:fs";
import { beforeAll, expect, test } from "vitest";
import { FLICKS_PER_SECOND } from "../src/bridge/time.ts";
import { Files, flicksPerSecond, initSync, sameEverywhere } from "../wasm-checks/kino.js";

const read = (path: string) => readFileSync(new URL(path, import.meta.url));

beforeAll(() => {
  initSync({ module: read("../wasm-checks/kino_bg.wasm") });
});

test("the browser engine calculates like every other", () => {
  const folder = "../../../tests/projects/two-shots/";
  const files = new Files();
  const names = readdirSync(new URL(folder, import.meta.url), { recursive: true }).map(String);
  for (const name of names.map((name) => name.replaceAll("\\", "/"))) {
    if (/\.jsonl?$/.test(name)) files.add(name, read(folder + name));
  }
  const expected = read("../../../tests/same-everywhere.txt").toString().trim();
  const commands = read("../../../tests/commands/two-shots.txt").toString();
  const pictures = new Files();
  const small = "../../../tests/pictures/small/";
  for (const name of readdirSync(new URL(small, import.meta.url))) {
    pictures.add(name, read(small + name));
  }
  expect(sameEverywhere(files, commands, pictures)).toBe(expected);
});

test("the editor and the engine count time the same way", () => {
  expect(flicksPerSecond()).toBe(FLICKS_PER_SECOND);
});
