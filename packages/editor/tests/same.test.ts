import { expect, test } from "vitest";
import { same } from "../src/bridge/same.ts";

const rows = (...names: string[]) => names.map((id) => ({ id, at: { p: [1, 2, 3] }, name: id }));

test("what is not new stays the same object, and what is new is as it came", () => {
  const before = { rows: rows("a", "b", "c"), more: [[1], [2]], none: null };
  const kept = structuredClone(before);
  expect(same(before, structuredClone(before))).toBe(before);

  const now = structuredClone(before);
  Object.assign(now.rows[1] ?? {}, { name: "other" });
  now.more[1] = [3];
  const wanted = structuredClone(now);
  const is = same(before, now);
  expect(is).toEqual(wanted);
  expect(is.rows).not.toBe(before.rows);
  expect([is.rows[0], is.rows[2]]).toEqual([before.rows[0], before.rows[2]]);
  expect(is.rows[0]).toBe(before.rows[0]);
  expect(is.rows[1]).not.toBe(before.rows[1]);
  expect(is.rows[1]?.at).toBe(before.rows[1]?.at);
  expect(is.rows[2]).toBe(before.rows[2]);
  expect(is.more[0]).toBe(before.more[0]);
  expect([before, now]).toEqual([kept, wanted]);
});

test("a row is found by its id, unless two have the same", () => {
  const before = rows("a", "b", "c");
  const [a, b, c] = before;
  const more = same(before, rows("a", "new", "b", "c"));
  expect(more.map((row) => before.indexOf(row))).toEqual([0, -1, 1, 2]);
  const turned = same(before, rows("c", "a", "b"));
  expect(turned).not.toBe(before);
  expect(turned.every((row, at) => row === [c, a, b][at])).toBe(true);
  const twice = rows("a", "a", "b");
  expect(same(twice, rows("a", "a", "b"))).toBe(twice);
  expect(same(twice, rows("a", "b", "a"))).toEqual(rows("a", "b", "a"));
});

test("what means something else is never the same", () => {
  for (const [before, now] of [
    [[1], { 0: 1 }],
    [{ 0: 1 }, [1]],
    [{ a: undefined }, {}],
    [{}, { a: undefined }],
    [{ a: undefined }, { b: undefined }],
    [[], {}],
    [{}, null],
    [[-0], [0]],
    [{ a: 0 }, { a: -0 }],
    [[1, 2], [1]],
    [[1], [1, undefined]],
    [[1], ["1"]],
    [{}, JSON.parse('{"__proto__":{}}')],
    [new Uint8Array([1]), new Uint8Array([1])],
    [new Map([[1, 1]]), new Map([[1, 1]])],
  ]) {
    const is = same(before, now);
    expect(is).not.toBe(before);
    expect(is).toStrictEqual(now);
  }
  const numbers = [Number.NaN, -0];
  expect(same(numbers, [Number.NaN, -0])).toBe(numbers);
});
