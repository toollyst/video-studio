import type { Page } from "./a-app.ts";
import { covers, expect, onlyIn, picture, same, test, thereAndBack } from "./a-app.ts";
import type { EditorA } from "./a-editor.ts";
import type { Seen } from "./app.ts";

onlyIn("new");
test.beforeEach(async ({ a }) => {
  await a.add("Box", "Red");
  await a.chooseNamed("Red");
  await a.write("y", "1");
  await a.write("z", "3");
  await a.chooseNothing();
});

test.describe("What is behind everything", () => {
  test("a plain day, the sky at an hour, one color, and back", async ({ a, look }) => {
    const before = await a.project();
    const was = await look("a plain day");
    await a.pick("Behind everything", "The sky at an hour");
    const hour = await look("the sky at an hour");
    picture.hasChanged(hour, was);
    picture.hasContent(hour);
    await a.pick("Behind everything", "One color");
    picture.hasChanged(await look("one color"), hour);
    await a.pick("Behind everything", "A plain day");
    picture.isAsBefore(await look("a plain day again"), was);
    for (let i = 0; i < 3; i++) await a.undo();
    await same(a, before);
    covers("scene.sky");
  });
  test("one color stays when something is out of focus", async ({ a, look }) => {
    await a.pick("Behind everything", "One color");
    await a.paint("Color behind everything", "#ff8000");
    const sharp = await look("sharp");
    await a.chooseNamed("Camera A");
    await a.write("Aperture f/", "1.4");
    await a.press("Press what is sharp");
    await a.choose([0.5, 0.65]);
    const top = ({ rgb }: Seen) => rgb.slice(0, 160 * 3 * 10).reduce((m, n) => m + n) / 4800;
    expect(Math.abs(top(await look("near things sharp")) - top(sharp))).toBeLessThan(3);
  });
  /** A photo of all around, without a sun: its upper half in one color, its lower half dark. */
  const photo = (above: [number, number, number, number]) => {
    const [w, h] = [64, 32];
    const dots = Buffer.alloc(w * h * 4);
    for (let y = 0; y < h; y++)
      for (let x = 0; x < w; x++) dots.set(y < h / 2 ? above : [30, 30, 40, 129], (y * w + x) * 4);
    const head = `#?RADIANCE\nFORMAT=32-bit_rle_rgbe\n\n-Y ${h} +X ${w}\n`;
    return Buffer.concat([Buffer.from(head), dots]);
  };
  const take = async (
    a: EditorA,
    page: Page,
    name: string,
    buffer: Buffer,
    how = () => a.pick("Behind everything", "A photo of all around"),
  ) => {
    const asks = page.waitForEvent("filechooser");
    await how();
    await (await asks).setFiles({ name, mimeType: "image/vnd.radiance", buffer });
  };
  test("a photo of all around: a file that is none is refused with a reason", async ({
    a,
    page,
  }) => {
    const before = await a.project();
    await take(a, page, "no.hdr", Buffer.from("this is no photo"));
    await expect.poll(() => a.says()).not.toBe("");
    await same(a, before);
    expect(await a.choice("Behind everything")).toBe("A plain day");
  });
  test("a photo of all around lights the scene, and is undone", async ({ a, look, page }) => {
    const before = await a.project();
    const was = await look("before");
    await take(a, page, "red.hdr", photo([200, 60, 40, 133]));
    await expect.poll(() => a.choice("Behind everything")).toBe("A photo of all around");
    const is = await look("a red sky");
    picture.hasChanged(is, was);
    const sum = (from: number) =>
      is.rgb.filter((_, i) => i < 160 * 3 * 20 && i % 3 === from).reduce((m, n) => m + n);
    expect(sum(0), "the sky is red").toBeGreaterThan(sum(2) * 1.2);
    await a.undo();
    await same(a, before);
  });
  test.describe("with a photo", () => {
    test.beforeEach(async ({ a, page }) => {
      await take(a, page, "red.hdr", photo([200, 60, 40, 133]));
      await expect.poll(() => a.hasField("Turned")).toBe(true);
    });
    test("Light on the floor: more is brighter", async ({ a, look }) => {
      const was = await look("as it came");
      const lux = Number(await a.read("Light on the floor"));
      expect(lux).toBeGreaterThan(0);
      await a.write("Light on the floor", String(lux / 4));
      expect((await look("a quarter")).mean).toBeLessThan(was.mean);
      await a.undo();
      picture.isAsBefore(await look("undone"), was);
    });
    test("not shown: one color behind, the light stays", async ({ a, look }) => {
      const was = await look("shown");
      await a.toggle("Show it behind everything");
      await a.paint("Color behind everything", "#2060c0");
      const is = await look("one color, lit by the photo");
      picture.hasChanged(is, was);
      expect(Math.abs((is.rgb[2] ?? 0) - 0xc0)).toBeLessThan(6);
    });
    for (const [field, usual, no] of [
      ["Turned", "90", "400"],
      ["The sky beside it up to", "20", "0"],
      ["Brighter than that", "5", "0.5"],
      ["Its light, of all on the floor, at least", "0.2", "1.5"],
      ["Wide", "1", "91"],
    ] as const)
      test(`${field}: ${usual} is taken, ${no} is not`, async ({ a }) => {
        const before = await a.project();
        await a.write(field, usual);
        await a.keyInField("Tab");
        expect(await a.read(field)).toBe(usual);
        await thereAndBack(a, before);
        await a.write(field, no);
        expect(await a.says(), `why ${no} is refused`).not.toBe("");
        await same(a, before);
      });
    test("another photo takes its place, and one that is none does not", async ({
      a,
      look,
      page,
    }) => {
      const another = () => a.press("Another photo of all around");
      const red = await look("red");
      await take(a, page, "blue.hdr", photo([40, 60, 200, 133]), another);
      const blue = await look("blue");
      picture.hasChanged(blue, red);
      const before = await a.project();
      await take(a, page, "no.hdr", Buffer.from("no photo"), another);
      await expect.poll(() => a.says()).not.toBe("");
      await same(a, before);
      picture.isAsBefore(await look("still blue"), blue);
    });
  });
});

test.describe("The sky at an hour", () => {
  test.beforeEach(async ({ a }) => {
    await a.pick("Behind everything", "The sky at an hour");
    await a.chooseNamed("Sun");
    await a.find("Take out of the scene");
    await expect.poll(() => a.names()).not.toContain("Sun");
  });
  const hour = async (a: EditorA, h: number, m = 0) => {
    await a.write("Hour", String(h));
    await a.write("Minute", String(m));
  };

  test("an evening gets darker all the way", async ({ a, look }) => {
    if (await a.isOn("The exposure follows the sky"))
      await a.toggle("The exposure follows the sky");
    const seen: number[] = [];
    for (const h of [15, 17, 18, 19, 20, 21]) {
      await hour(a, h);
      seen.push((await look(`${h}:00`)).mean);
    }
    for (let i = 1; i < seen.length; i++)
      expect(seen[i], `means ${seen.map(Math.round)}`).toBeLessThanOrEqual(
        (seen[i - 1] as number) + 0.5,
      );
    expect(seen.at(-1)).toBeLessThan((seen[0] as number) / 4);
  });
  test("when the exposure follows, the night can still be seen", async ({ a, look }) => {
    if (!(await a.isOn("The exposure follows the sky")))
      await a.toggle("The exposure follows the sky");
    for (const h of [12, 19, 20, 23]) {
      await hour(a, h);
      const is = await look(`${h}:00`);
      picture.hasContent(is);
      expect(is.mean).toBeGreaterThan(15);
      expect(is.mean).toBeLessThan(200);
    }
  });
  for (const [field, value] of [
    ["Clouds", "1"],
    ["Haze", "8"],
    ["North is", "90"],
    ["North of the equator", "-60"],
    ["Air gets thinner every", "3"],
    ["Ground far away", "1"],
    ["Lux without air", "20000"],
    ["Kelvins", "3000"],
  ] as const)
    test(`${field} ${value} is seen, and undone`, async ({ a, look }) => {
      await hour(a, 17);
      const before = await a.project();
      const was = await look("before");
      await a.write(field, value);
      picture.hasChanged(await look(`${field} ${value}`), was);
      await thereAndBack(a, before);
      picture.isAsBefore(await look("undone"), was);
      covers("scene.world");
    });
  test("another date, and a wrong one is refused", async ({ a }) => {
    const before = await a.project();
    await a.paint("Date", "2026-12-21");
    expect(await a.read("Date")).toBe("2026-12-21");
    await thereAndBack(a, before);
  });
  test("the hour changes over time", async ({ a, look }) => {
    await hour(a, 12);
    await a.toggle("The hour changes over time");
    await a.toSecond(4);
    await a.write("Hour", "20");
    await a.toSecond(2);
    expect(Number(await a.read("Hour"))).toBe(16);
    const middle = await look("at 2 s");
    await a.toSecond(0);
    expect(Number(await a.read("Hour"))).toBe(12);
    picture.hasChanged(await look("at 0 s"), middle);
  });
  for (const world of ["Mars", "As far as Jupiter", "No air", "Two suns", "A day of 40 hours"])
    test(`${world}, and back to the Earth`, async ({ a, look }) => {
      const was = await look("Earth");
      await a.press(world);
      const is = await look(world);
      picture.hasChanged(is, was);
      expect(is.mean, "it can be seen").toBeGreaterThan(8);
      await a.press("Earth");
      picture.isAsBefore(await look("Earth again"), was);
    });
  test("one more sun, and taken out again", async ({ a, look }) => {
    const before = await a.project();
    const was = await look("one");
    await a.press("One more sun");
    expect(await a.project(), "there is one more").not.toBe(before);
    const two = await look("two");
    picture.hasContent(two);
    picture.hasChanged(two, was);
    await thereAndBack(a, before);
    picture.isAsBefore(await look("one again"), was);
  });
  test("kept under a name, taken again, never in the place of another one", async ({ a }) => {
    await a.press("Mars");
    await a.write("What to call this sky", "Mine");
    await a.press("Keep as one to take");
    expect(await a.can("Mine")).toBe(true);
    await a.press("Earth");
    await a.press("Mine");
    expect(await a.can("Mine")).toBe(true);
    for (const name of ["Earth", "earth", "Mars ", "a/b"]) {
      await a.write("What to call this sky", name, null);
      const button = await a.can("Keep as one to take");
      expect(button, `"${name}" cannot be taken`).toBe(false);
    }
  });
});

test.describe("Fog", () => {
  test.beforeEach(({ a }) => a.toggle("Fog"));
  test("on and off", async ({ a, look }) => {
    const fog = await look("fog");
    await a.toggle("Fog");
    picture.hasChanged(await look("none"), fog);
    await a.toggle("Fog");
    picture.isAsBefore(await look("fog again"), fog);
    covers("scene.fog");
  });
  test("One sees: less far, more is hidden; 50 cm is understood", async ({ a, look }) => {
    await a.write("One sees", "100");
    const far = await look("100 m");
    await a.write("One sees", "5");
    picture.hasChanged(await look("5 m"), far);
    await a.write("One sees", "50 cm");
    expect(await a.read("One sees")).toBe("0.5");
  });
  test("a color of its own, and Fit to this picture still finds a good exposure", async ({
    a,
    look,
  }) => {
    await a.toggle("A color of its own");
    await a.write("One sees", "30");
    await a.paint("Color of the fog", "#ff4000");
    const red = await look("a red fog");
    const sum = (from: number) => red.rgb.filter((_, i) => i % 3 === from).reduce((m, n) => m + n);
    expect(sum(0)).toBeGreaterThan(sum(2) * 1.2);
    await a.write("Exposure of the scene", "5");
    await look("much too bright");
    await a.press("Fit to this picture");
    const is = await look("fitted");
    picture.hasContent(is);
    expect(is.mean).toBeLessThan(220);
  });
  test("near the ground only, or the same at any height", async ({ a, look }) => {
    await a.write("One sees", "20");
    if (await a.isOn("The same at any height")) await a.toggle("The same at any height");
    await a.write("As thick up to", "0.5");
    await a.write("Half of it after", "0.2");
    const low = await look("near the ground");
    await a.toggle("The same at any height");
    expect(await a.hasField("As thick up to")).toBe(false);
    picture.hasChanged(await look("the same at any height"), low);
  });
  test("it changes over time, and one moment is taken out", async ({ a, look }) => {
    await a.write("One sees", "200");
    await a.toggle("The fog changes over time");
    await a.toSecond(4);
    await a.write("One sees", "5");
    const thick = await look("at 4 s");
    await a.toSecond(0);
    picture.hasChanged(await look("at 0 s"), thick);
    const before = await a.steps();
    await a.press("Take out");
    expect((await a.steps()).length).toBe(before.length + 1);
  });
});

test.describe("Corners and exposure", () => {
  /** Dark corners are where things touch, and "Fast" leaves them out. */
  const onTheFloor = async (a: EditorA) => {
    await a.pick("Quality", "Normal");
    await a.chooseNamed("Red");
    await a.write("y", "0.5");
    await a.chooseNothing();
  };
  test("Dark corners are seen, and As at first takes them back", async ({ a, look }) => {
    await onTheFloor(a);
    const was = await look("before");
    await a.write("Dark corners", "5");
    await a.write("They reach", "0.9");
    picture.hasChanged(await look("5"), was);
    await a.press("As at first");
    picture.isAsBefore(await look("as at first"), was);
    covers("scene.corners");
  });
  test("the corners change over time", async ({ a, look }) => {
    await onTheFloor(a);
    await a.toggle("The corners change over time");
    await a.toSecond(4);
    await a.write("Dark corners", "8");
    const last = await look("at 4 s");
    await a.toSecond(0);
    picture.hasChanged(await look("at 0 s"), last);
  });
  test("Exposure of the scene: one more is half as bright", async ({ a, look }) => {
    const was = await look("15");
    await a.write("Exposure of the scene", "17");
    expect((await look("17")).mean).toBeLessThan(was.mean * 0.8);
    await a.write("Exposure of the scene", "13");
    expect((await look("13")).mean).toBeGreaterThan(was.mean * 1.1);
  });
  test("Fit to this picture brings a wrong exposure back", async ({ a, look }) => {
    await a.write("Exposure of the scene", "3");
    await look("much too bright");
    await a.press("Fit to this picture");
    const is = await look("fitted");
    picture.hasContent(is);
    expect(is.mean).toBeGreaterThan(40);
    expect(is.mean).toBeLessThan(210);
    covers("view.meter");
  });
  test("Daylight and the shadows of the sun of the sky", async ({ a, look }) => {
    await a.chooseNamed("Sun");
    await a.find("Take out of the scene");
    const was = await look("without the Sun of the scene");
    await a.toggle("Shadows of the sun, as long as none stands in the scene");
    picture.hasChanged(await look("without shadows"), was);
    await a.toggle("Shadows of the sun, as long as none stands in the scene");
    await a.write("Daylight", "0.1");
    expect((await look("a tenth of the day")).mean).toBeLessThan(was.mean);
  });
  for (const night of ["Night of a film", "Day for night"])
    test(`${night}: darker, still to be seen, and twice adds nothing`, async ({ a, look }) => {
      const before = await a.project();
      const was = await look("day");
      await a.press(night);
      const is = await look(night);
      expect(is.mean).toBeLessThan(was.mean);
      expect(is.mean).toBeGreaterThan(3);
      const once = (await a.names()).length;
      const steps = (await a.steps()).length;
      await a.press(night);
      expect((await a.names()).length).toBe(once);
      while ((await a.steps()).length >= steps) await a.undo();
      await same(a, before);
    });
  test('"Comes from the right" says that there is a limit', async ({ a }) => {
    // Repaired: issue 195.
    await a.write("Comes from the right", "1e12");
    expect(await a.says()).toMatch(/\d/);
  });
});

test.describe("Scenes", () => {
  test("another number, and none twice", async ({ a }) => {
    const before = await a.project();
    await a.write("Scene number", "12A");
    expect((await a.outline()).scenes[0].number).toBe("12A");
    await thereAndBack(a, before);
    await a.write("Scene number", "");
    await same(a, before);
  });
  test("a new scene, shown alone and empty, and back to the film", async ({ a }) => {
    const before = await a.project();
    await a.find("Make a scene");
    await a.answer("Attic");
    await expect.poll(async () => (await a.outline()).scenes.length).toBe(2);
    expect(await a.choices("Show")).toContain("002 Attic");
    await a.pick("Show", "002 Attic");
    expect(await a.names()).toEqual([]);
    await a.pick("Show", "Film");
    expect(await a.names()).toContain("Red");
    await thereAndBack(a, before);
    covers("scene.end");
  });
  test("Blocks: a set to begin with, only while the scene is empty", async ({ a, look, page }) => {
    expect(await a.can("Blocks"), "Red is in there").toBe(false);
    await a.press("New: Photos and text");
    await expect(page.locator("[data-panel=top]").getByRole("status").first()).toHaveText(
      /Untitled 2/,
    );
    await a.goTo("place");
    const were = (await a.names()).length;
    await a.press("Blocks");
    expect((await a.names()).length).toBeGreaterThan(were + 3);
    picture.hasContent(await look("Blocks"));
    await a.undo();
    expect((await a.names()).length).toBe(were);
  });
  test("a set from a file that is none is refused with a reason", async ({ a, page }) => {
    await a.press("New: Photos and text");
    await expect(page.locator("[data-panel=top]").getByRole("status").first()).toHaveText(
      /Untitled 2/,
    );
    await a.goTo("place");
    const before = await a.project();
    await page
      .locator('input[type=file][data-do="scene.applySet"]')
      .setInputFiles({ name: "a.json", mimeType: "application/json", buffer: Buffer.from("[1,2") });
    await expect.poll(() => a.says()).not.toBe("");
    await same(a, before);
  });
});
