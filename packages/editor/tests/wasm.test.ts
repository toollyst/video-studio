import { createHash } from "node:crypto";
import { readdirSync, readFileSync } from "node:fs";
import { beforeAll, expect, test } from "vitest";
import { FLICKS_PER_SECOND } from "../src/bridge/time.ts";
import { initSync as initMedia, Levels, pictureSum } from "../wasm/media.js";
import { Files, flicksPerSecond, initSync, sameEverywhere } from "../wasm-checks/kino.js";

const read = (path: string) => readFileSync(new URL(path, import.meta.url));

beforeAll(() => {
  initSync({ module: read("../wasm-checks/kino_bg.wasm") });
  initMedia({ module: read("../wasm/media_bg.wasm") });
});

// It draws nothing, but calculates for seconds.
test("the browser engine calculates like every other", { timeout: 30_000 }, () => {
  const folder = "../../../tests/projects/two-shots/";
  const files = new Files();
  const names = readdirSync(new URL(folder, import.meta.url), { recursive: true }).map(String);
  for (const name of names.map((name) => name.replaceAll("\\", "/"))) {
    if (/\.jsonl?$/.test(name)) files.add(name, read(folder + name));
  }
  const expected = read("../../../tests/same-everywhere.txt").toString().trim();
  const text = (name: string) => read(`../../../tests/commands/${name}.txt`).toString();
  const made = ["two-shots", "keys", "rig", "follow", "axes", "sounds"];
  const commands = made.map(text).join("");
  const [pictures, sounds] = ["pictures/small", "sounds"].map((folder) => {
    const [all, from] = [new Files(), `../../../tests/${folder}/`];
    for (const name of readdirSync(new URL(from, import.meta.url)))
      all.add(name, read(from + name));
    return all;
  });
  if (!pictures || !sounds) throw new Error();
  expect(sameEverywhere(files, commands, pictures, sounds)).toBe(expected);
});

test("the part that reads pictures makes the same of them as every other", () => {
  const all = read("../../../tests/values/prepared-pictures.txt").toString().trim().split("\n");
  expect(all).toHaveLength(20);
  for (const line of all) {
    const [name = "", wanted = "", expected] = line.split(" ");
    const file = read(`../../../tests/pictures/small/${name}`);
    const levels = new Levels(file, wanted);
    const sum = createHash("sha256").update(levels.line());
    for (let level = levels.next(); level; level = levels.next()) sum.update(level);
    levels.free();
    expect(sum.digest("hex"), `${name} ${wanted}`).toBe(expected);
    expect(pictureSum(file)).toBe(createHash("sha256").update(file).digest("hex"));
  }
});

test("the editor and the engine count time the same way", () => {
  expect(flicksPerSecond()).toBe(FLICKS_PER_SECOND);
});
