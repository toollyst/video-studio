import { expect, test } from "vitest";
import {
  changedQuality,
  FOR_FILES,
  NAMES,
  type Quality,
  usualQuality,
  wrongIn,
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

test("numbers that no card can do are refused", () => {
  for (const name of NAMES) expect(wrongIn(qualityOf(name).level)).toBeUndefined();
  expect(wrongIn(FOR_FILES)).toBeUndefined();
  const wrong = [{ points: 0 }, { samples: 2 }, { samples: 1.5 }, { ways: -1 }, { pictures: 0.5 }];
  for (const one of wrong) expect(wrongIn(one)).toBeTypeOf("string");
});
