import { expect, test } from "vitest";
import type { Outline } from "../src/bridge/messages.ts";
import { apply } from "../src/bridge/outline.ts";

const film = (id: string, order: string, name = ""): Outline["films"][number] => {
  return {
    id,
    order,
    name,
    size: [1920, 1080],
    fps: [24, 1],
    startTimecode: "00:00:00:00",
    output: { transform: "plain", version: 1 },
    grade: { bright: 0, contrast: 1, temperature: 6500, tint: 0, middle: 0.18, compress: false },
  };
};
const empty: Omit<Outline, "films"> = {
  name: "Old",
  shotNumbers: "tens",
  entities: [],
  locations: [],
  scenes: [],
  shots: [],
  placements: [],
  notices: [],
  problems: 0,
  raised: [],
  raisedHere: false,
  readOnly: null,
};

test("what changed is put into a copy, in the order of the engine", () => {
  const old: Outline = { ...empty, films: [film("b", "a0"), film("c", "a0"), film("a", "a1")] };
  const before = structuredClone(old);
  const next = apply(old, [
    { list: "project", id: "", row: { name: "New", shotNumbers: "letters" } },
    { list: "films", id: "a", row: film("a", "a1", "changed") },
    { list: "films", id: "c", row: null },
    // "Zz" is before "a0", and "a_" before "aa", whatever a dictionary says.
    { list: "films", id: "d", row: film("d", "Zz") },
    { list: "films", id: "e", row: film("e", "aa") },
    { list: "films", id: "f", row: film("f", "a_") },
    { list: "films", id: "a0", row: film("a0", "a0") },
    { list: "films", id: "gone already", row: null },
  ]);
  expect(next).toEqual({
    ...empty,
    name: "New",
    shotNumbers: "letters",
    films: [
      film("d", "Zz"),
      film("a0", "a0"),
      film("b", "a0"),
      film("a", "a1", "changed"),
      film("f", "a_"),
      film("e", "aa"),
    ],
  });
  expect(old).toEqual(before);
});
