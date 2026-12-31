import { TABLE, type When } from "@kopfkino/api/table";
import { expect, test } from "vitest";
import type { Outline } from "../src/bridge/messages.ts";
import { type Facts, type Given, goesAlone, type Here, WHY, why } from "../src/does.ts";
import { stepsOf, wayOf } from "../src/find/asks.ts";

const row = (id: string, more: object) => [{ id, name: id, ...more }] as never[];
const scene = {
  outline: {
    ...{ name: "One", films: row("fi", { size: [16, 9], fps: [24, 1] }), locations: row("lo", {}) },
    entities: row("en", { kind: "shape", parts: [{ kind: "shape" }] }),
    scenes: row("sc", { location: "lo" }),
    shots: row("sh", { film: "fi", scene: "sc", camera: "pl" }),
    placements: row("pl", { entity: "en", scene: "sc" }),
  } as unknown as Outline,
  ...{ scene: "sc", film: row("fi", { size: [16, 9], fps: [24, 1] })[0], shot: undefined },
  ...{ chosen: "", paths: {}, on: undefined, layers: [], layer: undefined, jobs: [], projects: [] },
  ...{ sounds: undefined, sound: "", markers: undefined, marker: "" },
  now: {},
} satisfies Here;
const { outline } = scene;
const without = (words: string) =>
  Object.fromEntries(
    (Object.keys(WHY) as When[]).map((is) => [is, !words.split(" ").includes(is)]),
  );
/** What can be chosen or seen when somebody presses something, and what is not so then. */
const all: [string, Here, unknown][] = [
  ["nothing", { ...scene, shot: outline.shots[0] }, without("entity placement shot chosen")],
  ["a thing", { ...scene, chosen: "en", layer: "ly" }, without("shot filmSeen")],
  ["a shot", { ...scene, chosen: "sh", shot: outline.shots[0] }, without("entity placement")],
  [
    "a point",
    { ...scene, chosen: "en", layer: "ly", on: { placement: "pl", points: ["pt"] } },
    without("shot filmSeen"),
  ],
  [
    "no scene",
    {
      ...scene,
      ...{ scene: undefined, film: undefined },
      outline: { ...outline, films: [], scenes: [], shots: [], placements: [] },
    },
    without("entity placement shot chosen scene film anyScene filmSeen camera"),
  ],
];

test("nothing waits for the panels that nobody has to be asked about", () => {
  const PANELS = /^(all|defaults|export|find|help)\.|^(jobs\.show|project\.list|scene\.applySet)$/;
  const waits: string[] = [];
  let alone = 0;
  for (const { name, args } of TABLE.filter(({ name }) => !PANELS.test(name))) {
    // Each argument that a button, a key or a hand can give is there or not.
    const gives = args.map((arg): Given => ({ [arg.name]: "given" }));
    for (const [what, here, facts] of all) {
      for (const given of [{}, ...gives, Object.assign({}, ...gives)] as Given[]) {
        if (why(name, facts as Facts, given)) continue;
        const asks = stepsOf(wayOf(name, given), here, given)?.length;
        const goes = goesAlone(name, given, here);
        if (asks === 0 && !goes) waits.push(`${name} with ${Object.keys(given)}, ${what}`);
        if (goes) alone++;
      }
    }
  }
  expect(waits).toEqual([]);
  expect(alone).toBeGreaterThan(500);
});

test("a camera that is cut to is not asked about when it is given, and otherwise is", () => {
  expect(goesAlone("shot.cutTo", { camera: "pl" }, scene)).toBe(true);
  expect(goesAlone("shot.cutTo", {}, scene)).toBe(false);
});
