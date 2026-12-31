import { expect, test } from "vitest";
import { assetsOf, readFolder } from "../src/bridge/keep/folder.ts";

test("only the project itself is read from a folder", async () => {
  const read: string[] = [];
  const file = (webkitRelativePath: string) =>
    ({
      webkitRelativePath,
      arrayBuffer: async () => {
        read.push(webkitRelativePath);
        return new ArrayBuffer(1);
      },
    }) as File;
  const many = Array.from({ length: 100 }, (_, i) => `film/entities/${i}.json`);
  const kept = ["film/project.json", "film/scenes/a/placements.jsonl", ...many];
  const left = [
    "film/assets/a.json",
    "film/.git/a.json",
    "film/scenes/.a.json",
    "film/reference.mp4",
    "film/scenes/notes.md",
  ];
  const files = await readFolder([...kept, ...left].map(file));
  expect(files.map(({ path }) => `film/${path}`)).toEqual(kept);
  expect(read.sort()).toEqual(kept.sort());
  // These are only looked for, and called by what is in them.
  const asset = `assets/9f/${"9f".repeat(32)}.png`;
  const all = ["film/assets/a.json", "film/assets/9f/a.png", `film/${asset}`].map(file);
  expect(assetsOf(all).map(({ path }) => path)).toEqual([asset]);
});
