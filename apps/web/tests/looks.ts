import { expect } from "@playwright/test";

/**
 * Whether a picture is the one that is expected. A card decides at the edge of a thing whether a
 * point of what a light sees belongs to it, and each does that in its own way. So some spots at
 * the edges of shadows are a little different, and hardly any are very different.
 */
export function looksLike(picture: Buffer, name: string | string[]) {
  expect(picture).toMatchSnapshot(name, { threshold: 0.004, maxDiffPixels: 1500 });
  expect(picture).toMatchSnapshot(name, { threshold: 0.1, maxDiffPixels: 100 });
}
