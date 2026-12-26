import type { Letter } from "@kopfkino/ui";
import { expect, test } from "vitest";
import { typedAt } from "../src/hangul.ts";

/** Keys the way they come: what is written, and where that is. */
const keys = (written: string, places = written): Letter[] =>
  [...written].map((key, at) => {
    const place = places[at] ?? "";
    const code = /[a-z]/i.test(place) ? `Key${place.toUpperCase()}` : `Digit${place}`;
    return { key, code, shiftKey: place !== place.toLowerCase() };
  });

test("letters lead to the first name that begins with them, whichever keyboard is on", () => {
  const names = ["Floor", "Big box", "상자", "값", "Ball 2", "과일", "쌍둥이", "뷁"];
  const at = (written: string, places?: string) => typedAt(names, keys(written, places));
  expect([at("f"), at("ball2"), at("BIGB"), at("x")]).toEqual([0, 4, 1, -1]);
  // In the middle of a syllable, and with two keys for one vowel or one final.
  expect([at("ㅅㅏ", "tk"), at("ㅅㅏㅇㅈ", "tkdw")]).toEqual([2, 2]);
  expect([at("ㄱㅏㅂㅅ", "rkqt"), at("ㄱㅗㅏㅇ", "rhkd"), at("ㅂㅜㅔㄹㄱ", "qnpfr")]).toEqual([
    3, 5, 7,
  ]);
  // With the other keyboard on.
  expect([at("tk", "tk"), at("ㄹㅣ", "fl"), at("Tk", "Tk")]).toEqual([2, 0, 6]);
  expect(typedAt([], keys("a"))).toBe(-1);
});
