import { readFileSync } from "node:fs";
import { entered } from "@kopfkino/ui";
import { expect, test } from "vitest";
import { anglesOf, forwardOf, turnOf } from "../src/angles.ts";
import { pack, zip } from "../src/bridge/keep/zip.ts";
import type { Assets, Body, Eye, Outline, Packed, Point, Turn } from "../src/bridge/messages.ts";
import { cameraNames, nextName } from "../src/names.ts";
import { placeOf } from "../src/place.ts";
import { around, beginning, nearer, turned } from "../src/view/around.ts";

/** Numbers that jump around and are the same every time. */
function dice(seed: number) {
  let state = seed;
  return () => {
    state = (Math.imul(state, 1664525) + 1013904223) >>> 0;
    return state / 2 ** 32;
  };
}

test("three angles make a turn and come back out of it", () => {
  const next = dice(1);
  for (let n = 0; n < 10_000; n++) {
    const x = n % 10 === 0 ? (n % 20 ? 90 : -90) : next() * 180 - 90;
    const q = turnOf([x, next() * 360 - 180, next() * 360 - 180]);
    // Neither its sign nor its length makes it another one.
    const other = q.map((part) => part * (n % 2 ? -3 : 3)) as Turn;
    const again = turnOf(anglesOf(other));
    const same = q.reduce((sum, part, i) => sum + part * (again[i] ?? 0), 0);
    const difference = Math.hypot(...q.map((part, i) => part - Math.sign(same) * (again[i] ?? 0)));
    expect(difference).toBeLessThan(1e-9);
  }
  expect(anglesOf([0, 0, 0, 1])).toEqual([0, 0, 0].map((x) => expect.closeTo(x)));
  // A camera that looks up, and one that looks to its left.
  expect(forwardOf(turnOf([90, 0, 0]))[1]).toBeCloseTo(1);
  expect(forwardOf(turnOf([0, 90, 0]))[0]).toBeCloseTo(-1);
});

test("going around keeps what is in the middle and how far it is", () => {
  const next = dice(2);
  let at = around(beginning());
  expect(at.far).toBeCloseTo(8, 5);
  const { middle, far } = at;
  for (let n = 0; n < 1000; n++) {
    at = turned(at, next() * 400 - 200, next() * 400 - 200);
    expect([at.middle, at.far]).toEqual([middle, far]);
    const { p, q } = at.eye;
    // Every number is kept in whole micrometers.
    const away = p.map((x, i) => x - (middle[i] ?? 0));
    expect(Math.abs(Math.hypot(...away) - far)).toBeLessThan(1e-6);
    expect(Math.hypot(...q)).toBeCloseTo(1, 12);
    expect(Math.abs(anglesOf(q)[0])).toBeLessThan(89.001);
    const middleAgain = forwardOf(q).map((x, i) => x * far + (away[i] ?? 0));
    expect(Math.hypot(...middleAgain)).toBeLessThan(1e-5);
  }
  expect(nearer(at, 100).far).toBeCloseTo(far * 1.001 ** 100);
  // What is nearer than that cannot be seen.
  expect(nearer(at, -100_000).far).toBe(0.12);
  // Nothing is in the middle of the sky, so it goes around a point in front of it.
  const up = around({ ...beginning(), p: [1, 2, 3], q: [0, 0, 0, 1] });
  expect(up).toMatchObject({ middle: [1, 2, -2], far: 5 });
});

type Without<T> = T extends { origin: string } ? Omit<T, "origin"> : never;
type Shape = Without<Body>;

test("a new thing goes where one looks, and stands on the floor", () => {
  const entity = (kind: string, body: Body | null) =>
    ({ kind, parts: [{ kind, body }] }) as Outline["entities"][number];
  const cube: Shape = { shape: "box", size: [1, 3, 1], round: 0, roundSteps: 4 };
  const box = entity("shape", { ...cube, origin: "middle" } as Body);
  const from = (y: number, x: number): Eye => ({
    ...beginning(),
    p: [1.234, y, 0],
    q: turnOf([x, 0, 0]),
  });
  expect(placeOf(box, from(2, -45))).toEqual({ p: [1.23, 1.5, -2] });
  expect(placeOf(box, from(2, 10))).toEqual({ p: [0, 1.5, 0] });
  expect(placeOf(box, from(60, -30))).toEqual({ p: [0, 1.5, 0] });
  const pieces = { around: 64, up: 32 };
  const [round, size] = [{ radius: 0.5, ...pieces }, [2, 1, 3] as Point];
  const shapes: [Shape, number][] = [
    [cube, 1.5],
    [{ shape: "ball", ...round }, 0.5],
    [{ shape: "cylinder", height: 3, ...round }, 1.5],
    [{ shape: "cone", height: null, ...round }, 0],
    [{ shape: "capsule", length: 3, ...round }, 2],
    [{ shape: "stairs", size, steps: 5 }, 0.5],
    [{ shape: "ramp", size }, 0.5],
  ];
  for (const [shape, high] of shapes) {
    const at = (origin: "middle" | "floor") =>
      placeOf(entity("shape", { ...shape, origin } as Body), null).p?.[1];
    expect([at("middle"), at("floor")]).toEqual([high, 0]);
  }
  expect(placeOf(entity("shape", { shape: "plane", size: [1, 1], origin: "floor" }), null)).toEqual(
    { p: [0, 0.01, 0] },
  );
  expect(placeOf(entity("point", { form: "cross", color: null }), null).p).toEqual([0, 0, 0]);
  const eye = from(2, 10);
  expect(placeOf(entity("camera", null), eye)).toEqual({ p: eye.p, q: eye.q });
  const sun = placeOf(entity("light", null), eye);
  expect(sun).toEqual({ p: [0, 0, 0], q: turnOf([-45, 40, 0]) });
});

test("the same files are the same zip", async () => {
  const file = (path: string, text: string) => ({ path, bytes: new TextEncoder().encode(text) });
  const files = [file("b/문.json", "{}"), file("a.json", "123456789")];
  const packed = async (all: Packed[]) => {
    return Buffer.from(await new Blob((await zip(all)).parts).arrayBuffer());
  };
  const bytes = await packed(files);
  expect(bytes).toEqual(await packed(files.toReversed()));
  // Large ones are not in the memory.
  const large = files.map(({ path, bytes }) => ({ path, bytes: new Blob([bytes]) }));
  expect(await packed(large)).toEqual(bytes);
  // The check sum of these nine digits is in every description of CRC-32.
  expect(bytes.subarray(0, 45).toString("hex")).toBe(
    "504b030414000008000000002100" +
      "2639f4cb" +
      "0900000009000000" +
      "06000000" +
      Buffer.from("a.json123456789").toString("hex"),
  );
  expect(bytes.subarray(-22).toString("hex")).toBe("504b050600000000020002006c000000570000000000");
});

test("what cannot be read is not in the zip and is named, and the rest is there", async () => {
  const [good, bad, gone] = ["a", "b", "c"].map((one) => one.repeat(64));
  const map = (asset = "", name = "") => ({ asset, name });
  const maps = { x: map(good, "good.png"), y: map(bad, "bad.png"), z: map(gone, "gone.jpg") };
  const record = new TextEncoder().encode(JSON.stringify({ materials: { main: { maps } } }));
  const files = [{ path: "entities/en.json", bytes: record }];
  const broken = Object.assign(new Blob(["bad"]), {
    stream: () => new ReadableStream({ start: (it) => it.error(new Error("no permission")) }),
  });
  const path = (hash = "") => `assets/${hash.slice(0, 2)}/${hash}.png`;
  const picture = { path: path(good), bytes: new Blob(["a picture"]) };
  const nobody = { path: path("d".repeat(64)), bytes: new Blob(["left over"]) };
  const texts = async (assets: Assets) => {
    const { parts, left } = await pack(files, assets);
    return { text: await new Blob(parts).text(), left };
  };
  const all = [picture, { path: path(bad), bytes: broken }, nobody];
  const { text, left } = await texts({ all, lost: [] });
  expect(left).toEqual(["bad.png: no permission", "gone.jpg: its file is missing"]);
  expect([text.includes("a picture"), text.includes("left over")]).toEqual([true, false]);
  // It can also be known before, or nobody can say anything.
  const why = "it is locked";
  const known = await texts({ all: [picture], lost: [{ path: path(bad), why }] });
  expect(known.left[0]).toBe("bad.png: it is locked");
  const none = await texts({ all: [], lost: [{ path: "assets", why }] });
  expect(none.left).toEqual(["good.png", "bad.png", "gone.jpg"].map((name) => `${name}: ${why}`));
  expect(none.text).toContain("good.png");
});

test("pieces of data that are not in the zip are named with whose they are", async () => {
  const root = new URL("../../../tests/projects/every-field/", import.meta.url);
  const read = (path: string) => ({
    path,
    bytes: new Uint8Array(readFileSync(new URL(path, root))),
  });
  const data = read("data/da_00000000000000000000000d01.json");
  const { parts } = JSON.parse(new TextDecoder().decode(data.bytes)) as {
    parts: { hash: string }[];
  };
  const [first, second] = parts.map(({ hash }) => read(`assets/${hash.slice(0, 2)}/${hash}.part`));
  if (!first || !second || parts.length !== 2) throw new Error("it should have two pieces");
  const left = async (assets: Assets, files = [data]) => (await pack(files, assets)).left;
  expect(await left({ all: [first, second], lost: [] })).toEqual([]);
  expect(await left({ all: [first], lost: [] })).toEqual([
    "Points: its file is missing (1 of its 2 pieces)",
  ]);
  const why = "no permission";
  expect(await left({ all: [], lost: [{ path: first.path, why }] })).toEqual([
    "Points: no permission (1 of its 2 pieces), its file is missing (1 of its 2 pieces)",
  ]);
  // It can also be found out only when it is put in.
  const broken = Object.assign(new Blob(["bad"]), {
    stream: () => new ReadableStream({ start: (it) => it.error(new Error(why)) }),
  });
  expect(await left({ all: [first, { path: second.path, bytes: broken }], lost: [] })).toEqual([
    "Points: no permission (1 of its 2 pieces)",
  ]);
  // However many there are, it is said once, next to the pictures.
  const many = Array.from({ length: 5000 }, (_, n) => ({ hash: n.toString(16).padStart(64, "0") }));
  const text = JSON.stringify({ id: "da_x", name: "", parts: many }, null, 1);
  const record = JSON.stringify({ main: { asset: "f".repeat(64), name: "brick.jpg" } });
  const files = [text, record].map((is, n) => ({
    path: `data/${n}.json`,
    bytes: new TextEncoder().encode(is),
  }));
  expect(await left({ all: [], lost: [] }, files)).toEqual([
    "da_x: its file is missing (5000 of its 5000 pieces)",
    "brick.jpg: its file is missing",
  ]);
});

test("only the Enter that ends a name counts", () => {
  const press = { key: "Enter", isComposing: false, keyCode: 13 };
  expect(entered(press)).toBe(true);
  expect(entered({ ...press, isComposing: true })).toBe(false);
  expect(entered({ ...press, keyCode: 229 })).toBe(false);
  expect(entered({ ...press, key: "a" })).toBe(false);
});

test("a new thing gets the first free number, and cameras can be told apart", () => {
  expect(nextName("Box", [])).toBe("Box 1");
  expect(nextName("Box", ["Box 1", "Box 3", "Ball 2"])).toBe("Box 2");
  const placements = ["a", "b", "c"].map((id) => ({
    id,
    entity: "en",
    label: id === "b" ? "B" : null,
  }));
  const outline = { entities: [{ id: "en", name: "A" }], placements } as Outline;
  const names = cameraNames(outline, outline.placements).map(([, name]) => name);
  expect(names).toEqual(["A (1)", "B", "A (2)"]);
});

test("new cameras are called as on a set, and no two the same", () => {
  const names = ["Camera B"];
  for (let n = 0; n < 30; n++) names.push(nextName("Camera", names));
  expect(new Set(names).size).toBe(31);
  expect(names.slice(1, 4)).toEqual(["Camera A", "Camera C", "Camera D"]);
  expect(names.slice(-6)).toEqual(
    ["Z", "AA", "AB", "AC", "AD", "AE"].map((one) => `Camera ${one}`),
  );
});
