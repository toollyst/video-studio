import { expect, test } from "vitest";
import { newId } from "../src/bridge/id.ts";
import type { Outline } from "../src/bridge/messages.ts";
import { flicks, nearestFrame, startOf } from "../src/bridge/time.ts";
import { quietCamera, untitled } from "../src/names.ts";
import { isEmpty, putIn } from "../src/scene/SetPicker.tsx";
import { aspectOf, RATES } from "../src/timeline/FilmSettings.tsx";

test("a new project gets the next number", () => {
  expect(untitled([])).toBe("Untitled 1");
  expect(untitled(["Untitled 1", "Untitled 2"])).toBe("Untitled 3");
  expect(untitled(["Untitled 1", "Untitled 5"])).toBe("Untitled 6");
  expect(untitled(["Untitled", "Untitled x", "My film", "An Untitled 7"])).toBe("Untitled 1");
});

test("an id is what the engine makes of the same time and chance", () => {
  // The example of RFC 9562, as in the tests of the engine.
  const chance = Uint8Array.of(0x03, 0x30, 0xd8, 0xc4, 0xdc, 0x0c, 0x0c, 0x07, 0x39, 0x8f);
  expect(newId("en", 0x017f22e279b0, chance)).toBe("en_01fwhe4ydgfk1shh6w1g60eecf");
  const many = new Set(Array.from({ length: 1000 }, () => newId("sd")));
  expect(many.size).toBe(1000);
});

test("a moment has another frame at another rate, and keeps the one it had", () => {
  expect(nearestFrame(startOf(230, [24, 1]), [60, 1])).toBe(575);
  expect(nearestFrame(flicks(5), [60, 1])).toBe(300);
  // Half way between two frames.
  expect(nearestFrame(startOf(230, [24, 1]), [30, 1])).toBe(288);
  for (const rate of [...RATES, [7, 3] as [number, number]]) {
    // Ten hours at the highest rate.
    for (const n of [0, 1, 230, 575, 86_399, 2_160_000]) {
      const moment = startOf(n, rate);
      expect(nearestFrame(moment, rate)).toBe(n);
      const [frames, seconds] = rate;
      expect(Math.abs(nearestFrame(moment, [24, 1]) - (24 * n * seconds) / frames)).toBeLessThan(
        0.51,
      );
    }
  }
});

test("a size says which ratio it has, also when a side was rounded", () => {
  const sizes = [
    [1920, 1080],
    [1920, 1038],
    [1920, 804],
    [3840, 1606],
    [1440, 1080],
  ];
  const names = sizes.map(([width = 0, height = 0]) => aspectOf([width, height]));
  expect(names).toEqual(["16:9", "1.85", "2.39", "2.39", "4:3"]);
  expect([aspectOf([1080, 1080]), aspectOf([1080, 1920])]).toEqual(["1:1", "9:16"]);
  expect(aspectOf([2000, 1000])).toBe("2.00");
});

function newProject(sky: "day" | "color"): Outline {
  const entity = (id: string, kind: string, category = kind) => {
    return { id, order: id, name: id, kind, category };
  };
  const placed = (id: string) => {
    const at = { scene: "sc", label: null, p: null, q: null, s: null, moves: false, pinned: false };
    return { id: `pl_${id}`, order: id, entity: id, ...at };
  };
  const words = { name: "", note: "", off: false };
  const shot = { order: "a0", number: "1", kind: "live", scene: "sc", length: 1, ...words };
  return {
    name: "",
    shotNumbers: "tens",
    entities: [
      entity("floor", "shape", "background"),
      entity("sun", "light"),
      entity("cam", "camera"),
    ],
    locations: [],
    scenes: [{ id: "sc", order: "a0", name: "", number: "001", sky }],
    films: [
      { id: "fi", order: "a0", name: "", size: [2, 2], fps: [24, 1], startTimecode: "00:00:00:00" },
    ],
    shots: [{ ...shot, id: "sh", film: "fi", camera: "pl_cam" }],
    placements: [placed("floor"), placed("sun"), placed("cam")],
    notices: [],
  };
}

test("a set takes the place of what came with the new project, and of nothing else", () => {
  const project = newProject("day");
  const made = ["pl_floor", "pl_sun"];
  expect(isEmpty(project, "sc", made)).toBe(true);
  expect(isEmpty(project, "sc", [])).toBe(false);
  const sun = { entities: [{ category: "light" }] };
  const apply = (camera?: string) => {
    return { name: "scene.applySet", args: { scene: "sc", set: sun, seed: "sd_1", camera } };
  };
  const gone = { name: "placement.delete", args: { placement: "pl_sun" } };
  const put = (placed = made) => putIn(project, "sc", placed, sun, "sd_1").args;
  expect(put()).toEqual({ name: "Put in a set", commands: [gone, apply("pl_cam")] });
  expect(put([])).toEqual({ name: "Put in a set", commands: [apply("pl_cam")] });

  // A camera that is pinned or moves stays where it is.
  for (const why of ["pinned", "moves"] as const) {
    const camera = project.placements[2];
    if (camera) camera[why] = true;
    expect(put([])).toEqual({ name: "Put in a set", commands: [apply()] });
    if (camera) camera[why] = false;
  }
});

test("only the one camera of a single color is not spoken of", () => {
  const flat = newProject("color");
  expect(quietCamera(flat, "sc")?.entity).toBe("cam");
  expect(quietCamera(flat, "sc_2")).toBeUndefined();
  expect(quietCamera(newProject("day"), "sc")).toBeUndefined();
  flat.placements.push({ ...flat.placements[2], id: "pl_2" } as Outline["placements"][number]);
  expect(quietCamera(flat, "sc")).toBeUndefined();
});
