import { expect, test } from "vitest";
import { familyOf, HIGH, made, placeAt, type Row, type Side, unfolded } from "../src/rows.ts";

const rows = (...depths: number[]): Row[] =>
  depths.map((depth, at) => ({ id: `${at}`, depth, text: `${at}` }));

test("every line knows what it is in, and which one it is in there", () => {
  // 0, in it 1 with 2 and 3, and 4. Then 5, and 6 with 7.
  const { parentOf, nthOf, kidsOf } = familyOf(rows(0, 1, 2, 2, 1, 0, 0, 1));
  const all = [0, 1, 2, 3, 4, 5, 6, 7];
  expect(all.map(parentOf)).toEqual([-1, 0, 1, 1, 0, -1, -1, 6]);
  expect(all.map(nthOf)).toEqual([1, 1, 1, 2, 2, 2, 3, 1]);
  expect([-1, ...all].map(kidsOf)).toEqual([3, 2, 2, 0, 0, 0, 0, 1, 0]);
});

test("what is in a folded line is not seen, however deep it is", () => {
  const all = rows(0, 1, 2, 2, 1, 0, 0, 1);
  const seen = (...ids: string[]) => unfolded(all, new Set(ids));
  expect(seen()).toEqual([0, 1, 2, 3, 4, 5, 6, 7]);
  expect(seen("1")).toEqual([0, 1, 4, 5, 6, 7]);
  // One that is folded inside of another stays so.
  expect(seen("0", "1", "6")).toEqual([0, 5, 6]);
  expect(seen("5", "gone")).toEqual([0, 1, 2, 3, 4, 5, 6, 7]);
});

test("only the lines that can be seen are made, and those that somebody needs", () => {
  expect(made(5, 0, 1000, [])).toEqual([0, 1, 2, 3, 4]);
  expect(made(0, 0, 1000, [-1])).toEqual([]);
  const some = made(1_000_000, 500 * HIGH, 20 * HIGH, [3, 505, 999_999, -1, 1_000_000]);
  expect(some.slice(0, 2)).toEqual([3, 490]);
  expect(some.slice(-2)).toEqual([529, 999_999]);
  expect(some).toHaveLength(42);
});

test("between two lines it goes into what these are in, but only under the same head", () => {
  const all: Row[] = [
    { id: "Cast", depth: 0, text: "", isHead: true },
    ...[..."ab"].map((id) => ({ id, depth: 1, text: id })),
    ...[..."cd"].map((id) => ({ id, depth: 2, text: id })),
    { id: "e", depth: 1, text: "" },
    { id: "Set", depth: 0, text: "", isHead: true },
    { id: "f", depth: 1, text: "" },
  ];
  const family = familyOf(all);
  const at = (id: string) => all.findIndex((row) => row.id === id);
  const put = (one: string, side: Side, to: string) => placeAt(all, family, at(one), at(to), side);
  expect(put("e", "before", "a")).toEqual({ parent: null, after: null });
  expect(put("e", "before", "b")).toEqual({ parent: null, after: "a" });
  expect(put("e", "before", "c")).toEqual({ parent: "b", after: null });
  expect(put("e", "after", "c")).toEqual({ parent: "b", after: "c" });
  // After one with others in it is after all of these, too.
  expect(put("a", "after", "b")).toEqual({ parent: null, after: "b" });
  expect(put("a", "before", "e")).toEqual({ parent: null, after: "b" });
  // Where it is already it does not come after itself.
  expect(put("b", "before", "e")).toEqual({ parent: null, after: "a" });
  expect(put("c", "before", "d")).toEqual({ parent: "b", after: null });
  for (const to of ["f", "Set", "Cast", "gone"]) expect(put("a", "after", to)).toBeUndefined();
});
