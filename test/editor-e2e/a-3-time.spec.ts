import { expect, onlyIn, picture, same, test, thereAndBack } from "./a-app.ts";
import type { Any, EditorA } from "./a-editor.ts";

onlyIn("new");

/** Every value of a thing that can change over time, and what it is at the second key. */
const OVER_TIME: Record<
  string,
  { kind: string; of: string; values: [box: string, field: string, to: string, shown?: string][] }
> = {
  Red: {
    kind: "Box",
    of: "Red",
    values: [
      ["Size over time", "Size", "2"],
      ["size over time", "size x", "0.4"],
      ["round over time", "round", "0.3"],
      ["Color over time", "Color", "#20a040"],
      ["Metal over time", "Metal", "1"],
      ["Roughness over time", "Roughness", "0.9"],
      ["Coat over time", "Coat", "1"],
      ["Glow over time", "Glow", "3000"],
      ["Opacity over time", "Opacity", "0.2"],
      ["base weight over time", "base weight", "0.1"],
      ["base diffuse roughness over time", "base diffuse roughness", "1"],
      ["specular weight over time", "specular weight", "0"],
      ["specular ior over time", "specular ior", "3"],
      ["coat roughness over time", "coat roughness", "1"],
      ["coat ior over time", "coat ior", "3"],
      ["coat darkening over time", "coat darkening", "0"],
      ["emission color over time", "emission color", "#ff0000"],
    ],
  },
  Lamp: {
    kind: "Lamp",
    of: "Lamp",
    values: [
      ["Power over time", "Power", "8000"],
      ["Temperature over time", "Temperature", "2500"],
      ["Color of the light over time", "Color of the light", "#20ff40"],
      ["size over time", "size", "0.6"],
    ],
  },
  Spot: {
    kind: "Spotlight",
    of: "Spot",
    values: [
      ["Cone over time", "Cone", "15"],
      ["Soft edge over time", "Soft edge", "1"],
    ],
  },
};

for (const [name, { kind, values }] of Object.entries(OVER_TIME))
  test.describe(`${name}: values that change over time`, () => {
    test.beforeEach(async ({ a }) => {
      await a.add(kind, name);
      await a.chooseNamed(name);
      // By day a lamp is too weak to be seen.
      if (kind !== "Box") {
        // It needs something that throws a shadow, too.
        await a.add("Box", "Thing");
        await a.chooseNamed("Thing");
        await a.write("z", "3");
        await a.press("Night of a film");
        await a.chooseNamed(name);
        await a.write("y", "3");
        await a.write("x", "1.5");
      }
      await a.write("z", "3");
    });
    for (const [box, field, to] of values)
      test(`${box}: two keys, and between them what is between`, async ({ a, look }) => {
        // These only show where there is a coat, or something that glows.
        if (box.startsWith("coat")) await a.write("Coat", "1");
        if (box.startsWith("emission")) await a.write("Glow", "3000");
        const before = await a.steps();
        await a.toggle(box);
        await a.toSecond(2);
        const isColor = to.startsWith("#");
        if (isColor) await a.paint(field, to);
        else await a.write(field, to);
        const at: Record<number, string> = {};
        const seen = [];
        for (const second of [0, 1, 2, 4]) {
          await a.toSecond(second);
          // A color between two others is shown as three numbers.
          at[second] = (await a.hasField(field))
            ? await a.read(field)
            : `${await a.read(`${field} red`)} ${await a.read(`${field} green`)}`;
          seen.push(await look(`at ${second} s`));
        }
        const [first, middle, last, after] = [at[0], at[1], at[2], at[4]] as [
          string,
          string,
          string,
          string,
        ];
        expect(after, "it stays as at the last key").toBe(last);
        expect(last).toBe(isColor ? to : String(Number(to)));
        expect(middle).not.toBe(first);
        expect(middle).not.toBe(last);
        if (!isColor) {
          const [low, high] = [Number(first), Number(last)].sort((m, n) => m - n) as [
            number,
            number,
          ];
          expect(Number(middle)).toBeGreaterThan(low);
          expect(Number(middle)).toBeLessThan(high);
        }
        const [start, , end, later] = seen as [Any, Any, Any, Any];
        picture.hasChanged(end, start);
        picture.isAsBefore(later, end);
        while ((await a.steps()).length > before.length) await a.undo();
        await a.toSecond(2);
        picture.isAsBefore(await look("all undone"), start);
      });
  });

test.describe("Keys", () => {
  test.beforeEach(async ({ a }) => {
    await a.add("Box", "Red");
    await a.chooseNamed("Red");
  });

  for (const axis of ["x", "y", "z"] as const)
    test(`Place ${axis} over time moves it along ${axis} and nowhere else`, async ({ a, look }) => {
      const before = await a.project();
      const [x, y, z] = await a.where();
      const start = await look("before");
      await a.press(`Place ${axis} over time`);
      await a.toSecond(2);
      await a.write(`Place ${axis}`, "2");
      const at = async (second: number) => {
        await a.toSecond(second);
        return a.where();
      };
      const i = "xyz".indexOf(axis);
      const was = [x, y, z][i] as number;
      expect((await at(0))[i]).toBeCloseTo(was, 2);
      expect((await at(1))[i]).toBeCloseTo((was + 2) / 2, 1);
      expect((await at(2))[i]).toBeCloseTo(2, 2);
      const last = await at(5);
      expect(last[i]).toBeCloseTo(2, 2);
      for (const other of [0, 1, 2])
        if (other !== i) expect(last[other]).toBeCloseTo([x, y, z][other] as number, 2);
      picture.hasChanged(await look("at 5 s"), start);
      await a.undo();
      await a.undo();
      await same(a, before);
    });
  for (const axis of ["x", "y", "z"] as const)
    test(`Turn ${axis} over time goes around more than once`, async ({ a }) => {
      await a.press(`Turn ${axis} over time`);
      await a.toSecond(2);
      await a.write(`Precise turn ${axis}`, "720");
      await a.toSecond(1);
      expect(Number(await a.read(`Precise turn ${axis}`))).toBeCloseTo(360, 0);
      await a.toSecond(2);
      expect(Number(await a.read(`Precise turn ${axis}`))).toBe(720);
    });
  test("a straight way between two keys is even", async ({ a }) => {
    await a.press("Place x over time");
    await a.toSecond(4);
    await a.write("Place x", "4");
    await a.toSecond(0);
    await a.pick("Place x goes on", "Straight");
    for (const second of [1, 2, 3]) {
      await a.toSecond(second);
      expect((await a.where())[0]).toBeCloseTo(second, 1);
    }
  });
  test("a key is taken away again, and the arrows go from key to key", async ({ a }) => {
    await a.press("Place x over time");
    await a.toSecond(2);
    await a.write("Place x", "4");
    expect(await a.can("Place x: previous key")).toBe(true);
    await a.press("Place x: previous key");
    expect(await a.frame()).toBe(0);
    await a.press("Place x: next key");
    expect(await a.frame()).toBe(48);
  });
  test('"Even speed" of keys along one axis says why not, by its name', async ({ a }) => {
    await a.press("Place x over time");
    await a.toSecond(2);
    await a.write("Place x", "4");
    expect((await a.where())[0]).toBeCloseTo(4, 2);
    await a.press("Even speed");
    await expect.poll(() => a.says()).not.toBe("");
    expect(await a.says()).toContain('"Red"');
  });
  test("Seen over time: gone from the second key on", async ({ a, look }) => {
    await a.write("z", "3");
    const there = await look("there");
    await a.toggle("Seen over time");
    await a.toSecond(2);
    await a.toggle("Seen");
    await a.toSecond(1);
    picture.isAsBefore(await look("before the key"), there);
    await a.toSecond(2);
    const gone = await look("from the key on");
    picture.hasChanged(gone, there);
    await a.toSecond(5);
    picture.isAsBefore(await look("later"), gone);
  });
});

test.describe("Layers", () => {
  test.beforeEach(async ({ a }) => {
    await a.add("Box", "Red");
    await a.chooseNamed("Red");
  });

  test("New layer, named, and deleted", async ({ a }) => {
    const before = await a.steps();
    await a.press("New layer");
    expect(await a.read("Layer 1: what it is called")).toBe("Layer 1");
    await a.write("Layer 1: what it is called", "Wind");
    expect(await a.hasField("Wind %")).toBe(true);
    await a.press("Delete layer");
    expect(await a.hasField("Wind %")).toBe(false);
    expect(await a.steps()).toHaveLength(before.length + 3);
    await a.undo();
    expect(await a.hasField("Wind %")).toBe(true);
  });

  test("a number for x says where it stands, below all layers, and the page says so", async ({
    a,
  }) => {
    // Issue 191: it is meant to be so.
    await a.press("New layer");
    await expect.poll(() => a.words("chosen")).toContain("below all layers");
    await a.write("x", "2");
    await a.write("Layer 1 %", "0");
    expect((await a.where())[0]).toBeCloseTo(2, 2);
  });

  test.describe("with one that moves it by 2 m", () => {
    test.beforeEach(async ({ a }) => {
      await a.press("New layer");
      await a.press("Place x over time");
      await a.write("Place x", "2");
      await expect.poll(async () => (await a.where())[0]).toBeCloseTo(2, 2);
    });
    for (const [percent, x] of [
      ["0", 0],
      ["25", 0.5],
      ["50%", 1],
      ["100", 2],
      ["300", 6],
      ["-100", -2],
    ] as const)
      test(`${percent} of it`, async ({ a }) => {
        await a.write("Layer 1 %", percent);
        expect(await a.read("Layer 1 %")).toBe(percent.replace("%", ""));
        expect((await a.where())[0]).toBeCloseTo(x, 2);
      });
    test("abc of it is refused, and says why", async ({ a }) => {
      await a.write("Layer 1 %", "abc");
      expect(await a.says()).not.toBe("");
      expect((await a.where())[0]).toBeCloseTo(2, 2);
    });
    test("Off, and only this one", async ({ a }) => {
      await a.toggle("Layer 1: On");
      expect((await a.where())[0]).toBeCloseTo(0, 2);
      await a.toggle("Layer 1: On");
      await a.toggle("Layer 1: Only this");
      expect((await a.where())[0]).toBeCloseTo(2, 2);
    });
    test("Locked: nothing goes into it", async ({ a }) => {
      await a.toggle("Layer 1: Locked");
      await a.write("Place x", "5");
      expect((await a.where())[0]).toBeCloseTo(2, 2);
    });
    test("Merge with the one below changes nothing that is seen", async ({ a }) => {
      await a.press("New layer");
      await a.press("Place y over time");
      await a.write("Place y", "1");
      const [x, y, z] = await a.where();
      await a.press("Merge with the one below");
      const now = await a.where();
      expect(now[0]).toBeCloseTo(x, 2);
      expect(now[1]).toBeCloseTo(y, 2);
      expect(now[2]).toBeCloseTo(z, 2);
      expect(await a.hasField("Layer 2 %")).toBe(false);
    });
    test("No effect from here, and none until here", async ({ a }) => {
      await a.toSecond(2);
      await a.press("No effect from here");
      await a.toSecond(4);
      expect((await a.where())[0], "after it").toBeCloseTo(0, 2);
      await a.toSecond(0);
      expect((await a.where())[0], "before it").toBeCloseTo(2, 2);
      await a.undo();
      await a.toSecond(2);
      await a.press("No effect until here");
      await a.toSecond(0);
      expect((await a.where())[0], "before it").toBeCloseTo(0, 2);
      await a.toSecond(4);
      expect((await a.where())[0], "after it").toBeCloseTo(2, 2);
    });
  });
});

test.describe("Going somewhere", () => {
  test.beforeEach(async ({ a }) => {
    await a.add("Box", "Red");
    await a.chooseNamed("Red");
  });
  const walk = async (a: EditorA) => {
    await a.press("Go there");
    await a.choose([0.65, 0.75]);
    await a.choose([0.35, 0.75]);
    await a.key("Enter");
    await expect.poll(async () => (await a.steps()).at(-1)).toBe("motion.drawPath");
  };

  test("two presses on the floor: it walks there on the ground", async ({ a, look }) => {
    const before = await a.project();
    const was = await look("before");
    await walk(a);
    await a.press("Last frame");
    const [x, y] = await a.where();
    expect(x, "left at the end").toBeLessThan(-0.3);
    expect(y, "on the ground").toBeCloseTo(0.5, 1);
    picture.isAsBright(await look("at the end"), was);
    for (const second of [1, 2, 4]) {
      await a.toSecond(second);
      expect((await a.where())[1], `on the ground at ${second} s`).toBeCloseTo(0.5, 1);
    }
    await a.undo();
    await same(a, before);
  });
  test("Escape gives the way up", async ({ a }) => {
    const before = await a.project();
    await a.press("Go there");
    await a.choose([0.65, 0.75]);
    await a.choose([0.35, 0.75]);
    await a.key("Escape");
    await same(a, before);
    await a.key("Enter");
    await same(a, before, "nothing is left of it for Enter");
    await a.chooseNamed("Red");
    // The same presses with Enter do make a way.
    await walk(a);
  });
  test("a press on a wall: it goes to its foot and not up through the air", async ({ a }) => {
    await a.add("Box", "Wall");
    await a.chooseNamed("Wall");
    await a.write("height", "4");
    await a.write("width", "4");
    await a.write("y", "2");
    await a.write("z", "-4");
    await a.chooseNamed("Red");
    await a.write("x", "-3");
    await a.press("Go there");
    await a.choose([0.5, 0.42]);
    await a.key("Enter");
    await a.press("Last frame");
    expect((await a.where())[1]).toBeCloseTo(0.5, 1);
  });
  test("Usual speed: twice as fast takes half as long", async ({ a }) => {
    await walk(a);
    const arrives = async () => {
      const text = await a.read("Arrives", 1);
      expect(text).toMatch(/^[\d:]+$/);
      const [, minutes, seconds, frames] = text.split(":").map(Number) as [
        number,
        number,
        number,
        number,
      ];
      return minutes * 60 + seconds + frames / 24;
    };
    const was = await arrives();
    await a.write("Speed", String(Number(await a.read("Speed")) * 2));
    // It sets off at 0, so the moment it arrives is how long it takes.
    await expect.poll(arrives).toBeCloseTo(was / 2, 1);
  });
  test("Reverse, Mirror, Longer and Later", async ({ a }) => {
    await walk(a);
    await a.press("Last frame");
    const end = (await a.where())[0];
    await a.press("Reverse");
    await a.toSecond(0);
    expect((await a.where())[0], "it begins where it ended").toBeCloseTo(end, 1);
    await a.undo();
    const before = await a.steps();
    await a.write("Length %", "50%");
    await a.write("Motion later by", "1s");
    expect((await a.steps()).length).toBe(before.length + 2);
    await a.toSecond(0.5);
    expect((await a.where())[0], "not yet begun").toBeCloseTo(0, 2);
  });
  test("Clear: it stays here, or goes back to the start", async ({ a }) => {
    await walk(a);
    const before = await a.steps();
    await a.press("Last frame");
    const [x] = await a.where();
    await a.press("Clear: stay here");
    await a.toSecond(0);
    expect((await a.where())[0]).toBeCloseTo(x, 2);
    await a.undo();
    await a.press("Clear: back to the start");
    await a.press("Last frame");
    expect((await a.where())[0]).toBeCloseTo(0, 2);
    await a.undo();
    expect(await a.steps()).toEqual(before);
  });
});

test.describe("Its own time", () => {
  test.beforeEach(async ({ a }) => {
    await a.add("Box", "Red");
    await a.chooseNamed("Red");
    await a.press("Place x over time");
    await a.toSecond(4);
    await a.write("Place x", "4");
    await a.toSecond(0);
    await a.pick("Place x goes on", "Straight");
  });
  const at = async (a: EditorA, second: number) => {
    await a.toSecond(second);
    return (await a.where())[0];
  };
  test("Later by", async ({ a }) => {
    await a.write("Later by", "1s");
    expect(await at(a, 1)).toBeCloseTo(0, 1);
    expect(await at(a, 3)).toBeCloseTo(2, 1);
  });
  test("Speed of time", async ({ a }) => {
    await a.write("Speed of time", "2");
    expect(await at(a, 1)).toBeCloseTo(2, 1);
    expect(await at(a, 2)).toBeCloseTo(4, 1);
  });
  test("Hold here", async ({ a }) => {
    await a.toSecond(2);
    await a.write("Frames", "24");
    await a.press("Hold here");
    expect(await at(a, 2.5)).toBeCloseTo(2, 1);
    expect(await at(a, 4)).toBeCloseTo(3, 1);
  });
  test("Moves every 4 frames", async ({ a }) => {
    await a.pick("Moves every", "4 frames");
    expect(await at(a, 1 + 1 / 24)).toBeCloseTo(await at(a, 1 + 3 / 24), 3);
    expect(await at(a, 1 + 4 / 24)).toBeGreaterThan(await at(a, 1 + 3 / 24));
  });
  test("undone, it goes as before", async ({ a }) => {
    const before = await a.project();
    await a.write("Speed of time", "3");
    await a.undo();
    await same(a, before);
    expect(await at(a, 2)).toBeCloseTo(2, 1);
    void thereAndBack;
  });
});
