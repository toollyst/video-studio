import { expect, test } from "vitest";
import type { Outline } from "../src/bridge/messages.ts";
import { closedOf, foldedOf, GROUPS, type Group, groupsOf, listed } from "../src/scene/groups.ts";

/** What it is and its category, what it goes along with, whether it moves and is pinned. */
type One = [id: string, is: string, more?: { on?: string; moves?: boolean; pinned?: boolean }];

function outlineOf(all: One[]): Outline {
  const entities = all.map(([id, is]) => {
    const [kind, category] = is.split(" ");
    const camera = kind === "camera" ? "main" : null;
    return { id: `en ${id}`, name: id, kind, category, camera, parts: [{ kind }] };
  });
  const placements = all.map(([id, , { on, moves = false, pinned = false } = {}]) => ({
    ...{ id, scene: "sc", entity: `en ${id}`, label: null, moves, pinned, shown: true },
    parent: on === undefined ? null : { placement: on, inheritScale: true },
  }));
  return { entities, placements } as unknown as Outline;
}
const groups = (all: One[]) => {
  const outline = outlineOf(all);
  return Object.fromEntries(groupsOf(outline, outline.placements));
};

const KINDS = ["person", "vehicle", "prop", "background", "light", "camera", "sound", "title"];
test("what somebody plays with, what looks, what lights and all others are apart", () => {
  const wanted = (is: string, moves: boolean, pinned: boolean): Group => {
    if (pinned) return "set";
    if (is === "light" || is === "camera") return is === "light" ? "lights" : "cameras";
    if (is === "sound") return "sounds";
    return moves || is === "person" || is === "vehicle" ? "cast" : "rest";
  };
  let count = 0;
  for (const is of [...KINDS, "point"]) {
    for (const moves of [false, true]) {
      for (const pinned of [false, true]) {
        const kind = is === "light" || is === "camera" ? is : "shape";
        const all = groups([["a", `${kind} ${is}`, { moves, pinned }]]);
        expect(all, `${is} ${moves} ${pinned}`).toEqual({ a: wanted(is, moves, pinned) });
        count++;
      }
    }
  }
  expect(count).toBe(36);
  // A chair that goes somewhere plays along, until it does not any more.
  expect(groups([["chair", "shape prop", { moves: true }]])).toEqual({ chair: "cast" });
  expect(groups([["chair", "shape prop"]])).toEqual({ chair: "rest" });
});

test("what goes along with something stays with it, unless it is more than that", () => {
  const all: One[] = [
    ["feather", "shape prop", { on: "hat" }],
    ["hat", "shape prop", { on: "ann" }],
    ["ann", "model person"],
    ["eye", "camera camera", { on: "ann" }],
    ["house", "shape background"],
    ["door", "shape prop", { on: "house", moves: true }],
    ["knob", "shape prop", { on: "door" }],
    ["lamp", "light light", { on: "house" }],
    ["stone", "shape prop", { pinned: true }],
    ["moss", "shape prop", { on: "stone" }],
    ["nail", "shape prop", { on: "house", pinned: true }],
    // Nobody can make these, but a file can say it.
    ["one", "shape prop", { on: "other" }],
    ["other", "shape prop", { on: "one" }],
  ];
  expect(groups(all)).toEqual({
    ...{ feather: "cast", hat: "cast", ann: "cast", door: "cast", knob: "cast" },
    ...{ eye: "cameras", lamp: "lights", house: "rest", moss: "rest" },
    ...{ stone: "set", nail: "set", one: "rest", other: "rest" },
  });
  const rows = listed(outlineOf(all), "sc", undefined);
  const lines = rows.map(({ depth, text }) => `${"-".repeat(depth)}${text}`);
  expect(lines).toEqual([
    ...["Cast 5", "-ann", "--hat", "---feather", "-door", "--knob"],
    ...["Cameras 1", "-eye (camera)", "Lights 1", "-lamp"],
    ...["Background and props 4", "-house", "-moss", "-one", "--other"],
    ...["Set 2", "-stone", "-nail"],
  ]);
  expect(Object.values(GROUPS)).toHaveLength(6);
});

test("only what the shot shows is listed, with what it is on, its camera and all light", () => {
  const all: One[] = [
    ["ann", "model person"],
    ["hat", "shape prop", { on: "ann" }],
    ["bob", "model person"],
    ["a", "camera camera"],
    ["b", "camera camera"],
    ["lamp", "light light"],
    ["tree", "shape background", { pinned: true }],
    ["wall", "shape background"],
  ];
  const inShot = { seen: new Set(["hat", "tree"]), camera: "b" };
  const rows = listed(outlineOf(all), "sc", undefined, inShot);
  expect(rows.map(({ text }) => text)).toEqual([
    ...["Cast 2", "ann", "hat", "Cameras 1", "b (camera)", "Lights 1", "lamp", "Set 1", "tree"],
  ]);
});

test("the set and very many props are folded until somebody opens them", () => {
  const props = (many: number): One[] =>
    Array.from({ length: many }, (_, n) => [`p${n}`, "shape prop"]);
  const rowsOf = (all: One[]) => listed(outlineOf(all), "sc", undefined);
  const few = rowsOf([...props(20), ["stone", "shape prop", { pinned: true }]]);
  const many = rowsOf(props(21));
  const none = new Set<string>();
  expect([...foldedOf(few, none)]).toEqual(["group set"]);
  expect([...foldedOf(many, none)]).toEqual(["group rest"]);
  // Whoever folded or opened one finds it like that, whatever comes to it.
  const shut = closedOf(few, foldedOf(few, none), new Set(["group rest", "p3"]));
  expect(foldedOf(few, shut)).toEqual(new Set([...shut, "group rest"]));
  expect(foldedOf(many, shut).has("group rest")).toBe(true);
  const open = closedOf(many, foldedOf(many, shut), new Set(["p3"]));
  expect(foldedOf(many, open)).toEqual(open);
  expect(open.has("p3")).toBe(true);
});

test("ten thousand things are listed at once", () => {
  const all = Array.from({ length: 10_000 }, (_, n): One => {
    const is = ["model person", "shape prop", "shape background", "light light"][n % 4] ?? "";
    return [`${n}`, is, { ...(n % 10 > 0 && { on: `${n - (n % 10)}` }), pinned: n % 7 === 0 }];
  });
  const outline = outlineOf(all);
  const times = Array.from({ length: 10 }, () => {
    const begin = performance.now();
    const rows = listed(outline, "sc", undefined);
    foldedOf(rows, new Set());
    expect(rows.length).toBeGreaterThan(10_000);
    return performance.now() - begin;
  });
  // The machine can be busy with something else. In a free one it is a tenth of this.
  expect(Math.min(...times)).toBeLessThan(30);
});
