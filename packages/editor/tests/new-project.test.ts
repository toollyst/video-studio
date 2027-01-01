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

/** The ids that the engine gives a new project, all from one seed. */
const SCENE = "sc_01kdvdna01e008000000000003";
const PLACED: Record<string, string> = {
  floor: "pl_01kdvdna01e008000000000006",
  sun: "pl_01kdvdna01e008000000000008",
  cam: "pl_01kdvdna01e00800000000000a",
};

function newProject(sky: "day" | "color"): Outline {
  const entity = (id: string, kind: string, category = kind): Outline["entities"][number] => {
    return {
      id,
      order: id,
      name: id,
      kind,
      category,
      cruise: null,
      speed: 1,
      color: null,
      camera: kind === "camera" ? "main" : null,
      parts: [
        {
          part: "main",
          name: "",
          kind,
          on: true,
          parent: null,
          p: [0, 0, 0],
          q: [0, 0, 0, 1],
          turn: { e: [0, 0, 0], order: "YXZ" },
          s: [1, 1, 1],
          material: "main",
          body: null,
          color: null,
        },
      ],
    } satisfies Outline["entities"][number];
  };
  const placed = (id: string) => {
    const at = {
      scene: SCENE,
      label: null,
      p: null,
      q: null,
      turn: null,
      turns: false,
      s: null,
      k: [0, 0, 0] as [number, number, number],
      parent: null,
      moves: false,
      follows: false,
      rig: false,
      pinned: false,
      only: null,
      shown: true,
    };
    return { id: PLACED[id] ?? `pl_${id}`, order: id, entity: id, ...at };
  };
  const words = { name: "", note: "", off: false };
  const shot = {
    order: "a0",
    number: "1",
    kind: "live",
    scene: SCENE,
    length: 1,
    rate: [1, 1] as [number, number],
    ...words,
  };
  return {
    name: "",
    shotNumbers: "tens",
    entities: [
      entity("floor", "shape", "background"),
      entity("sun", "light"),
      entity("cam", "camera"),
    ],
    locations: [],
    scenes: [
      {
        id: SCENE,
        order: "a0",
        name: "",
        number: "001",
        location: "lo_1",
        sky,
        skyColor: null,
        skyPhoto: null,
        skyPlain: {
          lux: 100_000,
          toward: [0.5, 0.8, 0.6],
          size: 0.53,
          color: [1, 1, 1],
          around: 15_000,
          aroundColor: [0.8, 0.9, 1],
          behind: [0.25, 0.4, 0.6],
        },
        exposure: 15,
        exposureAuto: false,
        daylight: 1,
        sunShadows: true,
      },
    ],
    films: [
      {
        id: "fi",
        order: "a0",
        name: "",
        size: [2, 2],
        fps: [24, 1],
        startTimecode: "00:00:00:00",
        output: { transform: "plain", version: 1 },
        grade: {
          bright: 0,
          contrast: 1,
          temperature: 6500,
          tint: 0,
          middle: 0.18,
          compress: false,
        },
      },
    ],
    shots: [{ ...shot, id: "sh", film: "fi", camera: PLACED.cam ?? null }],
    placements: [placed("floor"), placed("sun"), placed("cam")],
    notices: [],
    problems: 0,
    raised: [],
    raisedHere: false,
    readOnly: null,
  };
}

test("a set takes the place of what came with the new project, and of nothing else", () => {
  const project = newProject("day");
  const [, sun] = project.placements;
  if (!sun) throw new Error();
  expect(isEmpty(project, SCENE)).toBe(true);
  const set = { entities: [{ category: "light" }, { category: "camera" }] };
  const apply = (camera?: string) => {
    return { name: "scene.applySet", args: { scene: SCENE, set, seed: "sd_1", camera } };
  };
  const gone = { name: "placement.delete", args: { placement: PLACED.sun } };
  const put = () => putIn(project, SCENE, set, "sd_1").args;
  expect(put()).toEqual({ name: "Put in a set", commands: [gone, apply(PLACED.cam)] });
  // One that somebody put there stays, and one that is pinned.
  sun.pinned = true;
  expect(put()).toEqual({ name: "Put in a set", commands: [apply(PLACED.cam)] });
  sun.pinned = false;
  sun.id = newId("pl");
  expect(isEmpty(project, SCENE)).toBe(false);
  expect(put()).toEqual({ name: "Put in a set", commands: [apply(PLACED.cam)] });

  // A camera that is pinned, moves or stands on something stays where it is.
  for (const why of ["pinned", "moves", "rig"] as const) {
    const camera = project.placements[2];
    if (camera) camera[why] = true;
    expect(put()).toEqual({ name: "Put in a set", commands: [apply()] });
    if (camera) camera[why] = false;
  }
});

test("only the one camera of a single color is not spoken of", () => {
  const only = (sky: "day" | "color", ...ids: string[]) => {
    const project = newProject(sky);
    project.placements = project.placements.filter(({ entity }) => ids.includes(entity));
    return project;
  };
  const flat = only("color", "cam");
  expect(quietCamera(flat, SCENE)?.entity).toBe("cam");
  expect(quietCamera(flat, "sc_2")).toBeUndefined();
  expect(quietCamera(only("day", "cam"), SCENE)).toBeUndefined();
  // Something to walk around, and another color behind it.
  expect(quietCamera(only("color", "cam", "floor"), SCENE)).toBeUndefined();
  expect(quietCamera(only("color", "cam", "sun"), SCENE)).toBeUndefined();
  const [camera] = flat.placements as [Outline["placements"][number]];
  // An outline in which something is new is another one.
  const two = { ...flat, placements: [camera, { ...camera, id: "pl_2" }] };
  expect(quietCamera(two, SCENE)).toBeUndefined();
  // One that somebody put there.
  const own = { ...flat, placements: [{ ...camera, id: newId("pl") }] };
  expect(quietCamera(own, SCENE)).toBeUndefined();
});
