import { expect, test } from "vitest";
import { APP } from "../src/defaults/defaults.ts";
import { wrongIn } from "../src/view/levels.ts";
import {
  asNow,
  changedLook,
  changedQuality,
  namesOfSets,
  type Quality,
  usualLook,
  usualQuality,
} from "../src/view/quality.ts";

const best = usualQuality(true);
const qualityOf = (quality: string) => changedQuality(best, { quality }) as Quality;

test("a quality is a set of numbers, and each of them can be another one", () => {
  expect(changedQuality(best, { quality: "fast" })).toEqual(qualityOf("fast"));
  const own = { name: "own", level: { ...best.level, ways: 5 } };
  expect(changedQuality(best, { ways: 5 })).toEqual(own);
  // One's own begins as the last one was.
  expect(changedQuality(best, { quality: "own" })).toEqual({ ...best, name: "own" });
  const both = changedQuality(best, { quality: "fast", pictures: 9 });
  expect(both).toEqual({ name: "own", level: { ...qualityOf("fast").level, pictures: 9 } });
  expect(changedQuality(best, { ways: 17 })).toBe('"ways" goes from 0 to 16');
  expect(changedQuality(best, { quality: "great" })).toContain("best, normal, fast, own");
});

test("the frames of files have names for their numbers too", () => {
  const { films } = APP.quality;
  const usual = usualLook(true);
  expect(usual).toEqual({ name: "good", level: films.good });
  expect(usualLook(false)).toEqual({ name: "draft", level: films.draft });
  // Each of them is the mean of more pictures than the one before.
  const many = ["draft", "fast", "good", "best"].map((name) => films[name]?.pictures ?? 0);
  expect(many).toEqual([...many].sort((a, b) => a - b));
  expect(changedLook(usual, "best")).toEqual({ name: "best", level: films.best });
  expect(changedLook(usual, null)).toEqual(usual);
  const own = { name: "own", level: { ...films.fast, pictures: 5 } };
  expect(changedLook(usual, "fast", { pictures: 5, ways: null })).toEqual(own);
  expect(changedLook(usual, "normal")).toContain("draft, fast, good, best, own");
  expect(changedLook(usual, "fast", { pictures: 2000 })).toBe('"pictures" goes from 1 to 1024');
});

test("numbers that no card can do are refused", () => {
  for (const name of namesOfSets()) expect(wrongIn(qualityOf(name).level)).toBeUndefined();
  for (const film of Object.values(APP.quality.films)) expect(wrongIn(film)).toBeUndefined();
  const wrong = [{ points: 0 }, { samples: 2 }, { samples: 1.5 }, { ways: -1 }, { pictures: 0.5 }];
  for (const one of wrong) expect(wrongIn(one)).toBeTypeOf("string");
});

test("one with a name is what it stands for now", () => {
  const { sets } = APP.quality;
  expect(asNow({ name: "best", level: qualityOf("fast").level })).toEqual({
    name: "best",
    level: sets.best,
  });
  const own = { name: "own", level: best.level };
  expect(asNow(own)).toBe(own);
  expect(asNow({ name: "gone", level: best.level })).toBeUndefined();
  expect(asNow(undefined)).toBeUndefined();
});
