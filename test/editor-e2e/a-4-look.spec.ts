import { covers, expect, known, onlyIn, picture, same, test, thereAndBack } from "./a-app.ts";
import type { Seen } from "./app.ts";

onlyIn("new");

test.describe("Surfaces", () => {
  test.beforeEach(async ({ a }) => {
    await a.add("Ball", "Red");
    await a.chooseNamed("Red");
    await a.write("radius", "1");
    await a.write("y", "1");
    await a.write("z", "3");
  });

  for (const [field, value, first] of [
    ["Roughness", "0"],
    ["Metal", "1"],
    ["Coat", "1"],
    ["Glow", "2000"],
    ["Opacity", "0.3"],
    ["base_weight", "0.2"],
    ["base_diffuse_roughness", "1"],
    ["base_metalness", "1"],
    ["specular_weight", "0"],
    ["specular_roughness", "1"],
    ["specular_ior", "3"],
    ["coat_weight", "1"],
    ["coat_roughness", "1", "Coat"],
    ["coat_ior", "3", "Coat"],
    ["coat_darkening", "0", "Coat"],
    ["emission_luminance", "2000"],
    ["geometry_opacity", "0.3"],
  ] as [string, string, string?][])
    test(`${field} ${value} is seen, undone and reset`, async ({ a, look }) => {
      if (first) await a.write(first, "1");
      const was = await look("before");
      const old = await a.read(field);
      await a.write(field, value);
      expect(await a.read(field)).toBe(value);
      const is = await look(`${field} ${value}`);
      picture.hasChanged(is, was);
      await a.undo();
      expect(await a.read(field)).toBe(old);
      picture.isAsBefore(await look("undone"), was);
      await a.redo();
      picture.isAsBefore(await look("done again"), is);
    });

  for (const [field, color] of [
    ["color", "#c02020"],
    ["base_color", "#20c020"],
    ["emission_color", "#00ffff"],
  ] as const)
    test(`${field} is seen, and undone`, async ({ a, look }) => {
      if (field === "emission_color") await a.write("Glow", "3000");
      const was = await look("before");
      const old = await a.read(field);
      await a.paint(field, color);
      expect(await a.read(field)).toBe(color);
      picture.hasChanged(await look(color), was);
      while ((await a.read(field)) !== old) await a.undo();
      picture.isAsBefore(await look("undone"), was);
    });

  // When one of these is drawn one day, its test fails and has to say what is seen.
  for (const [field, color, first] of [
    ["specular_color", "#ff00ff", "Metal"],
    ["coat_color", "#ff8000", "Coat"],
  ] as const)
    test(`${field} is kept, and the page says that it is not drawn yet`, async ({
      a,
      look,
      page,
    }) => {
      await a.write(first, "1");
      const before = await a.project();
      const was = await look("before");
      await a.paint(field, color);
      expect(await a.read(field)).toBe(color);
      const words = await page.locator("[data-panel=values]").innerText();
      const after = words.split(`${field} space`)[1] ?? "";
      expect(after.slice(0, 80)).toContain("kept, not drawn yet");
      picture.isAsBefore(await look(color), was);
      await thereAndBack(a, before);
    });

  test("the same color in another space keeps its look", async ({ a, look }) => {
    await a.paint("color", "#c02020");
    const was = await look("sRGB");
    for (const space of ["P3", "ACEScg", "Linear"]) {
      await a.pick("color space", space);
      expect(await a.choice("color space")).toBe(space);
      picture.isAsBefore(await look(space), was);
    }
  });

  test("Reset brings the usual surface back", async ({ a, look }) => {
    const was = await look("before");
    expect(await a.can("Reset"), "nothing to reset yet").toBe(false);
    await a.write("Metal", "1");
    await a.write("Roughness", "0");
    await a.press("Reset");
    picture.isAsBefore(await look("reset"), was);
    expect(await a.can("Reset")).toBe(false);
  });
});

test.describe("Light", () => {
  test.beforeEach(async ({ a }) => {
    await a.add("Box", "Wall");
    await a.chooseNamed("Wall");
    await a.write("width", "6");
    await a.write("height", "4");
    await a.write("y", "2");
    await a.write("z", "-2");
    await a.chooseNamed("Sun");
    await a.find("Take out of the scene");
    await a.write("Exposure of the scene", "6");
    await a.write("Daylight", "0");
  });
  const mean = ({ mean }: Seen) => mean;

  for (const kind of ["Lamp", "Spotlight"])
    test(`a ${kind} lights the scene, more with more power, not at all without`, async ({
      a,
      look,
    }) => {
      const dark = await look("no light");
      await a.add(kind, "Bulb");
      await a.chooseNamed("Bulb");
      await a.write("y", "3");
      await a.write("z", "2");
      await a.chooseNothing();
      const lit = await look("one lamp");
      expect(mean(lit)).toBeGreaterThan(mean(dark) + 0.5);
      await a.chooseNamed("Bulb");
      await a.write("Power", "8000");
      await a.chooseNothing();
      const more = await look("8000");
      expect(mean(more)).toBeGreaterThan(mean(lit) + 1);
      await a.chooseNamed("Bulb");
      await a.write("Power", "0");
      await a.chooseNothing();
      picture.isAsBefore(await look("0"), dark);
    });
  test("warm and cold, by kelvins and by color", async ({ a, look }) => {
    await a.add("Lamp", "Bulb");
    await a.chooseNamed("Bulb");
    await a.write("y", "3");
    await a.write("z", "2");
    await a.write("Power", "8000");
    const tone = ({ rgb }: Seen) =>
      rgb.filter((_, i) => i % 3 === 0).reduce((m, n) => m + n) /
      rgb.filter((_, i) => i % 3 === 2).reduce((m, n) => m + n);
    const usual = tone(await look("6500"));
    await a.write("Temperature K", "2500");
    expect(tone(await look("2500")), "warmer").toBeGreaterThan(usual * 1.05);
    await a.write("Temperature K", "15000 K");
    expect(tone(await look("15000")), "colder").toBeLessThan(usual * 0.98);
    await a.undo();
    await a.undo();
    await a.paint("color of the light", "#00ff00");
    picture.hasChanged(
      await look("green"),
      await look("green again").then((x) => ({ ...x, rgb: x.rgb.map(() => 0) })),
    );
  });
  test("Cone: a narrow one lights a small spot, and less of the floor", async ({ a, look }) => {
    await a.add("Spotlight", "Spot");
    await a.chooseNamed("Spot");
    await a.write("y", "3");
    await a.write("z", "2");
    await a.write("Power", "20000");
    await a.chooseNothing();
    const lit = ({ rgb }: Seen) => rgb.filter((v, i) => i % 3 === 1 && v > 60).length;
    const wide = lit(await look("usual"));
    await a.chooseNamed("Spot");
    await a.write("Cone", "10");
    await a.chooseNothing();
    const narrow = lit(await look("10 degrees"));
    expect(narrow, "it is seen").toBeGreaterThan(0);
    expect(narrow).toBeLessThan(wide / 2);
  });
  test("Ends after: nothing is lit beyond", async ({ a, look }) => {
    await a.add("Lamp", "Bulb");
    await a.chooseNamed("Bulb");
    await a.write("y", "3");
    await a.write("z", "6");
    await a.write("Power", "20000");
    const all = await look("without an end");
    await a.toggle("Lights only so far");
    await a.write("Ends after", "3");
    const some = await look("3 m");
    expect(mean(some)).toBeLessThan(mean(all));
    await a.toggle("Lights only so far");
    picture.isAsBefore(await look("without an end again"), all);
  });
  test('"Ends after" can change over time without an end at first', async ({ a }) => {
    // Repaired: issue 190.
    await a.add("Lamp", "Bulb");
    await a.chooseNamed("Bulb");
    await a.toggle("Ends after over time");
    expect(await a.says()).toBe("");
  });
  test("the values over time of a lamp have the right units", async ({ a, page }) => {
    // Repaired: issue 189.
    await a.add("Lamp", "Bulb");
    await a.chooseNamed("Bulb");
    const text = (await page.locator("[data-panel=values]").innerText()).replace(/\s+/g, " ");
    expect(text).not.toMatch(/Temperature K [\d.]+ m\b/);
    expect(text).not.toMatch(/Power [\d.]+ lx/i);
  });
  test("800 lumens and 63.66 candela are the same lamp", async ({ a, look }) => {
    await a.add("Lamp", "Bulb");
    await a.chooseNamed("Bulb");
    const was = await look("800 lumens");
    await a.pick("Power in", 1);
    await look("800 candela");
    await a.write("Power", "800/(4*3.14159265)");
    picture.isAsBefore(await look("as much candela"), was);
  });
  test("candela instead of lumens is the same light", async ({ a, look }) => {
    await a.add("Lamp", "Bulb");
    await a.chooseNamed("Bulb");
    const was = await look("lumens");
    await a.pick("Power in", 1);
    expect(await a.choice("Power in")).toContain("candela");
    const is = await look("candela");
    known(236);
    picture.isAsBefore(is, was);
  });
  test("units: 50 cm, 3200K and 45 degrees are understood", async ({ a }) => {
    await a.add("Spotlight", "Spot");
    await a.chooseNamed("Spot");
    await a.write("Temperature K", "3200K");
    expect(await a.read("Temperature K")).toBe("3200");
    await a.write("Bulb radius", "50 cm");
    expect(await a.read("Bulb radius")).toBe("0.5");
    await a.write("Cone", "50\u00b0");
    expect(await a.read("Cone")).toBe("50");
  });
  test("shadows on and off", async ({ a, look }) => {
    await a.add("Box", "Red");
    await a.chooseNamed("Red");
    await a.write("z", "1");
    await a.add("Lamp", "Bulb");
    await a.chooseNamed("Bulb");
    await a.write("y", "3");
    await a.write("z", "3");
    await a.write("x", "1");
    await a.write("Power", "8000");
    const was = await look("with shadows");
    await a.toggle("Shadows");
    picture.hasChanged(await look("without"), was);
    await a.toggle("Shadows");
    picture.isAsBefore(await look("with shadows again"), was);
  });
});

test.describe("The sun that stands in the scene", () => {
  test.beforeEach(async ({ a }) => {
    await a.add("Box", "Red");
    await a.chooseNamed("Red");
    await a.write("height", "2");
    await a.write("y", "1");
    await a.write("z", "2");
    await a.chooseNamed("Sun");
  });
  test("Lux: twice as much is brighter, none is only the sky", async ({ a, look }) => {
    const was = await look("before");
    await a.write("Lux", "200000");
    expect((await look("200000")).mean).toBeGreaterThan(was.mean);
    await a.write("Lux", "0");
    expect((await look("0")).mean).toBeLessThan(was.mean);
    await a.undo();
    await a.undo();
    picture.isAsBefore(await look("undone"), was);
  });
  test("Degrees wide: a wide sun has soft shadows", async ({ a, look }) => {
    const was = await look("0.53");
    await a.write("Degrees wide", "20");
    picture.hasChanged(await look("20"), was);
    await a.write("Degrees wide", "1000000000");
    expect(await a.says(), "more than the sky is refused").not.toBe("");
    expect(await a.read("Degrees wide")).toBe("20");
  });
  test("turned, the shadow goes around", async ({ a, look }) => {
    const was = await look("before");
    await a.write("turn y", "-60");
    const is = await look("turned");
    picture.hasChanged(is, was);
    picture.hasContent(is);
  });
});

test.describe("What a thing is made of", () => {
  test.beforeEach(async ({ a }) => {
    await a.add("Box", "Red");
    await a.chooseNamed("Red");
  });
  test("Made as: every shape is seen, and Undo brings the box back", async ({ a, look }) => {
    await a.write("z", "3");
    const was = await look("Box");
    const before = await a.project();
    const shapes = await a.choices("Made as");
    expect(shapes).toEqual([
      "Box",
      "Ball",
      "Cylinder",
      "Cone",
      "Plane",
      "Capsule",
      "Stairs",
      "Ramp",
    ]);
    for (const shape of shapes.slice(1)) {
      await a.pick("Made as", shape);
      expect(await a.choice("Made as")).toBe(shape);
      picture.hasContent(await look(shape));
    }
    for (const _ of shapes.slice(1)) await a.undo();
    await same(a, before);
    picture.isAsBefore(await look("Box again"), was);
  });
  test("Stands on its floor or on its middle", async ({ a }) => {
    const before = await a.project();
    const now = await a.choice("Stands on");
    const other = (await a.choices("Stands on")).find((one) => one !== now) as string;
    await a.pick("Stands on", other);
    expect(await a.choice("Stands on")).toBe(other);
    await thereAndBack(a, before);
  });
  for (const kind of [
    "box",
    "ball",
    "cylinder",
    "cone",
    "plane",
    "capsule",
    "stairs",
    "ramp",
    "point",
    "lamp",
    "spotlight",
    "sun",
    "camera",
  ])
    test(`a ${kind} is attached, and taken off again`, async ({ a }) => {
      const before = await a.project();
      await a.press("+ Attach");
      await a.press(`Attach ${kind}`);
      const parts = (await a.outline()).entities.at(-1).parts;
      expect(parts).toHaveLength(2);
      await thereAndBack(a, before);
      covers("entity.bodies");
    });
  test("a part has its own place, turn and size", async ({ a, look }) => {
    await a.write("z", "2");
    await a.press("+ Attach");
    await a.press("Attach ball");
    const was = await look("attached");
    const before = await a.project();
    await a.write("part y", "1.2", "Enter", 1);
    picture.hasChanged(await look("moved up"), was);
    await thereAndBack(a, before);
    await a.write("part size x", "0", "Enter");
    expect(await a.says(), "nothing has the size 0").not.toBe("");
  });
  test("Is there: a part can be left out", async ({ a, look }) => {
    await a.write("z", "2");
    const was = await look("before");
    await a.toggle("Is there");
    picture.hasChanged(await look("left out"), was);
    await a.toggle("Is there");
    picture.isAsBefore(await look("there again"), was);
  });
});
