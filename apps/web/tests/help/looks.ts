import { cpSync, readFileSync, writeFileSync } from "node:fs";
import { join } from "node:path";
import { type BrowserContext, expect, type TestInfo } from "@playwright/test";

/** The two shots with the shadows of all things. Nothing has one there, which is a lot quicker. */
export function shaded(info: TestInfo): string {
  const folder = info.outputPath("shaded");
  cpSync("tests/projects/two-shots", folder, { recursive: true });
  const file = join(folder, "scenes/sc_01kdvdna02e008000000000002/placements.jsonl");
  const [text, none] = [readFileSync(file, "utf8"), ',"show":{"shadow":false}'];
  expect(text).toContain(none);
  writeFileSync(file, text.replaceAll(none, ""));
  return folder;
}

/** Lets pages begin with all points, also where there is no graphics card. */
export const inFull = (context: BrowserContext) =>
  context.addInitScript(() => localStorage.setItem("kopfkino.quality", '{"name":"normal"}'));

/** The same without anything more than that, as the engine draws when nobody says how. */
export const plainly = (context: BrowserContext) =>
  context.addInitScript(() => {
    const level = { points: 1, samples: 1, ways: 0, pictures: 1 };
    localStorage.setItem("kopfkino.quality", JSON.stringify({ name: "own", level }));
  });

/**
 * Whether a picture is the one that is expected. A card decides at the edge of a thing whether a
 * point of what a light sees belongs to it, and each does that in its own way. So some spots at
 * the edges of shadows are a little different, and hardly any are very different.
 */
export function looksLike(picture: Buffer, name: string | string[]) {
  expect(picture).toMatchSnapshot(name, { threshold: 0.004, maxDiffPixels: 1500 });
  expect(picture).toMatchSnapshot(name, { threshold: 0.1, maxDiffPixels: 100 });
}
