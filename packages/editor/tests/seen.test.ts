import { expect, test } from "vitest";
import type { FilmFrames, Outline } from "../src/bridge/messages.ts";
import { seen } from "../src/seen.ts";

test("a film without a frame is never another film", () => {
  const films = ["fi_a", "fi_b"].map((id) => ({ id, fps: [24, 1] }));
  const outline = { films, scenes: [] } as unknown as Outline;
  const some = { frames: 5, fps: [24, 1], shots: [] } as unknown as FilmFrames;
  const of = (show: string, b?: FilmFrames) => {
    const { film, waiting } = seen(outline, [some, b], { show, camera: "" }, 0);
    return [film?.id, waiting];
  };
  expect(of("fi_a")).toEqual(["fi_a", false]);
  expect(of("fi_b")).toEqual([undefined, true]);
  expect(of("fi_b", { ...some, frames: 0 })).toEqual([undefined, false]);
});
