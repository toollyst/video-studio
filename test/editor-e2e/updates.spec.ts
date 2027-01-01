// What the newest changes of the editor promise, and what was repaired with them.
import { onlyIn, same } from "./a-app.ts";
import { test as base, expect, known, type Part, picture, type Seen } from "./app.ts";
import type { UpdatesEditor } from "./updates-editor.ts";
import { TodayUpdates } from "./updates-today.ts";

const test = base.extend<{ u: UpdatesEditor }>({
  editor: async ({ page, kind }, use) => {
    const errors: string[] = [];
    page.on("pageerror", ({ message }) => errors.push(message));
    page.on("console", (said) => said.type() === "error" && errors.push(said.text()));
    const u = new TodayUpdates(page);
    await u.open(kind);
    await u.drawFast();
    await use(u);
    expect(errors, "the console has errors").toEqual([]);
  },
  u: ({ editor }, use) => use(editor as TodayUpdates),
});

test.describe("While another project opens", () => {
  onlyIn("example");
  test.describe.configure({ timeout: 300_000 });
  const NEW = /^Untitled/;
  const EXAMPLE = /^First light/;

  test('a shot that is added right after "New: 3D" is there', async ({ u, page }) => {
    await u.pressAtOnce(["New: 3D", "+ Shot"]);
    await expect.poll(() => u.projectName()).toMatch(NEW);
    await expect.poll(() => u.shotCount(), { message: "beside a film that stands" }).toBe(2);
    // It is lost only now and then, so this tries until it is, or is good six times.
    let count = 2;
    for (let i = 0; i < 6 && count === 2; i++) {
      await u.press("Open the example");
      await expect.poll(() => u.projectName(), { timeout: 30_000 }).toMatch(EXAMPLE);
      await expect.poll(() => u.isPlaying(), { timeout: 60_000 }).toBe(true);
      await u.pressAtOnce(["New: 3D", "+ Shot"]);
      await expect.poll(() => u.projectName(), { timeout: 30_000 }).toMatch(NEW);
      // What comes late is as good, and what is lost never comes.
      for (let t = 0; t < 100 && (await u.shotCount()) !== 2; t++) await page.waitForTimeout(250);
      count = await u.shotCount();
    }
    // #254, repaired
    expect(count, "beside a film that plays").toBe(2);
  });

  for (const [first, last, name] of [
    ["Open the example", "New: 3D", NEW],
    ["New: Photos and text", "Open the example", EXAMPLE],
    ["New: 3D", "Open the example", EXAMPLE],
  ] as const)
    test(`"${first}" and then "${last}": the last one stays`, async ({ u, page }) => {
      const often = first === "New: 3D" ? 12 : 3;
      for (let i = 0; i < often; i++) {
        await u.pressAtOnce([first, last]);
        // Nothing says that no other one comes any more.
        await page.waitForTimeout(4000);
        await expect.poll(() => u.projectName(), { timeout: 60_000 }).not.toMatch(/^Opening/);
        const is = await u.projectName();
        // #255, repaired
        expect(is, `try ${i + 1}`).toMatch(name);
        expect(await u.says()).toBe("");
      }
    });

  test('"Last frame" while the example opens ends at the last frame', async ({ u, page }) => {
    await u.press("Last frame");
    const last = await u.frame();
    expect(last, "the control").toBeGreaterThan(1000);
    // It goes wrong about once in three times, so this tries until it does, or is good eight times.
    let is = last;
    for (let i = 0; i < 8 && is === last; i++) {
      await u.toStart();
      await u.openExampleAgain("Last frame");
      await page.waitForTimeout(5000);
      is = await u.frame();
    }
    // This goes when the issue is closed.
    if (is !== last) known(269);
    expect(is).toBe(last);
  });

  test("the top says that it is opening until the new one is there", async ({ u }) => {
    const seen = await u.watchOpening("New: 3D", 1500);
    const tops = seen.map(({ top }) => top).filter((top, i, all) => top !== all[i - 1]);
    expect(tops.at(-1)).toMatch(NEW);
    expect(tops.slice(0, -1).join(), "nothing but the old one and that it opens").not.toMatch(NEW);
    // #256, repaired
    expect(
      seen.filter(({ noScene }) => noScene),
      'it says "No scene here"',
    ).toEqual([]);
  });

  test("the list of the scene stays from the moment when the example is there", async ({
    u,
    page,
  }) => {
    await u.press("New: 3D");
    await expect.poll(() => u.projectName()).toMatch(NEW);
    await page.waitForTimeout(3000);
    const seen = await u.watchOpening("Open the example", 6000);
    const there = seen.filter(({ top }) => EXAMPLE.test(top));
    expect(there.length, "the control").toBeGreaterThan(20);
    const gone = there.filter(({ noScene }) => noScene);
    // This goes when the issue is closed.
    if (gone.length > 0) known(287);
    expect(gone, 'it says "No scene here"').toEqual([]);
  });
});

test.describe("A lamp in something closed", () => {
  onlyIn("new");
  test.describe.configure({ timeout: 600_000 });
  /** The floor in front of the thing. */
  const FLOOR: Part = [0.3, 0.75, 0.7, 0.98];
  const FILES = ["Draft", "Fast", "Good", "Best"];
  const mean = ({ mean }: Seen) => mean;

  test.beforeEach(async ({ u }) => {
    await u.chooseNamed("Sun");
    await u.find("Take out of the scene");
    await u.write("Exposure of the scene", "6");
    await u.write("Daylight", "0");
    await u.add("Lamp", "Bulb");
    await u.chooseNamed("Bulb");
    await u.write("y", "1.5");
    await u.write("Power", "5000");
    await u.write("Bulb radius", "0.05");
  });

  for (const [kind, size] of [
    ["Ball", "0.4"],
    ["Box", "0.5"],
  ] as const)
    test(`no light comes out of a ${kind}, on screen and in every file`, async ({
      u,
      look,
      file,
    }) => {
      await u.chooseNothing();
      const open = mean(await look("without it", "picture", FLOOR));
      expect(open, "the control: the lamp lights the floor").toBeGreaterThan(10);
      await u.add(kind, "Around");
      await u.chooseNamed("Around");
      await u.write("y", "1.5");
      await u.write("size", size);
      await u.chooseNothing();
      for (const radius of ["0.05", "0.1"]) {
        await u.chooseNamed("Bulb");
        await u.write("Bulb radius", radius);
        await u.chooseNothing();
        await u.eachQuality(async (name) => {
          const is = mean(await look(`${name}, ${radius}`, "picture", FLOOR));
          expect(is, `on screen, ${name}, a bulb of ${radius} m`).toBeLessThan(open / 50);
        });
        for (const name of FILES)
          expect(
            mean(await file(name, FLOOR)),
            `in the file, ${name}, a bulb of ${radius} m`,
          ).toBeLessThan(open / 50);
        // The box of the export is over the list of the scene.
        await u.press("Export");
      }
    });
});

test.describe("The wheel", () => {
  onlyIn("new");

  test("it stops before a thing that came below a mouse that rests", async ({ u, look, page }) => {
    await u.add("Box", "Red");
    await u.chooseNamed("Red");
    await u.paint("color", "#d01010");
    await u.write("y", "1");
    await u.write("x", "30");
    // The mouse is over nothing now.
    await u.chooseNothing();
    await u.lookNearer(1);
    await page.waitForTimeout(1000);
    // With a key, because the button would take the mouse away.
    await page.keyboard.press("Control+z");
    const far = await look("it is below the mouse");
    const red = ({ rgb }: Seen) =>
      rgb.filter((r, i) => i % 3 === 0 && r > 2 * (rgb[i + 1] ?? 0) && r > 40).length;
    expect(red(far), "the control: the box is there").toBeGreaterThan(50);
    await u.wheelHere(40);
    const near = await look("40 steps nearer");
    expect(red(near), "the box is large, and nobody looks into it").toBeGreaterThan(red(far) * 2);
    await u.wheelHere(40);
    picture.isAsBefore(await look("80 steps nearer"), near);
  });
});

test.describe("All of it", () => {
  test('"See all" shows the only box of a new project large', async ({ u, look, kind }) => {
    test.skip(kind !== "new", "in the example there is more");
    await u.add("Box", "Red");
    await u.chooseNamed("Red");
    await u.paint("color", "#d01010");
    await u.chooseNothing();
    await u.lookNearer(5);
    await u.lookAtAll();
    const { rgb } = await look("all of it");
    const red = rgb.filter((r, i) => i % 3 === 0 && r > 2 * (rgb[i + 1] ?? 0) && r > 40).length;
    // The camera and the sun are some metres away, and did count before.
    expect(red / (rgb.length / 3), "how much of the picture it fills").toBeGreaterThan(0.1);
  });

  test('"See all" pressed again changes nothing', async ({ u, look, page, kind }) => {
    test.skip(kind !== "example", "a single box is always in the picture");
    await u.lookAround([0, -60]);
    await u.lookAtAll();
    await page.waitForTimeout(3000);
    const first = await look("the first time");
    await u.lookAtAll();
    await page.waitForTimeout(3000);
    known(268);
    picture.isAsBefore(await look("the second time"), first);
  });
});

test.describe("Defaults of an older editor", () => {
  onlyIn("new");

  test("a file without the qualities of files keeps those that are there, and adds its own", async ({
    u,
  }) => {
    const first = await u.fileQualities();
    expect(first.all.slice(0, 4)).toEqual(["Draft", "Fast", "Good", "Best"]);
    const was = await u.project();
    const files = { samples: 4, ways: 2, within: 0.5, shadows: 1, soft: 32, lamps: 2048 };
    const fine = { faint: 0.0005, blur: 96, widest: 0.1, streaks: 48, longest: 0.3 };
    const set = { points: 1, ...files, ...fine, pictures: 1 };
    const old = {
      sets: { best: set, normal: set, fast: { ...set, points: 0.5 } },
      screen: "normal",
      screenWithoutCard: "fast",
      files: { ...files, ...fine },
    };
    const bytes = Buffer.from(JSON.stringify(old));
    await u.press("Defaults");
    await u.giveFile({ name: "quality.json", bytes }, () => u.press("Open files"));
    await expect.poll(async () => (await u.fileQualities()).chosen).toBe("Mine");
    const { all } = await u.fileQualities();
    expect(all.slice(0, 5)).toEqual(["Draft", "Fast", "Good", "Best", "Mine"]);
    await same(u, was, "defaults are not in the project");
    await u.resetDefaults();
    await expect.poll(() => u.fileQualities()).toEqual(first);
  });
});

test.describe("A number that is being typed", () => {
  test("Escape in Frame, after two numbers", async ({ u }) => {
    await u.write("Frame", "15");
    await u.write("Frame", "7", null);
    await u.write("Frame", "77", null);
    await u.keyInField("Escape");
    expect(await u.read("Frame")).toBe("15");
  });

  test("Escape in Frame while the film plays", async ({ u, kind }) => {
    test.skip(kind !== "example", "only its film is long enough");
    await u.write("Frame", "600");
    await u.play();
    await expect.poll(async () => Number(await u.read("Frame"))).toBeGreaterThan(601);
    await u.write("Frame", "3", null);
    await u.keyInField("Escape");
    const is = Number(await u.read("Frame"));
    if (await u.isPlaying()) await u.stop();
    known(270);
    expect(is, "where it was before the 3").toBeGreaterThan(600);
  });

  test("how much a camera sees, typed right after its lens was changed, is taken", async ({
    u,
    kind,
  }) => {
    test.skip(kind !== "new", "made in a new project");
    await u.chooseNamed("Camera A");
    for (const [lens, sees] of [
      ["20", "31.5"],
      ["90", "12.5"],
      ["35", "60.5"],
    ] as const) {
      await u.write("Length of the lens", lens);
      await u.write("How much it sees", sees);
      expect(Number(await u.read("How much it sees")), `after ${lens} mm`).toBeCloseTo(
        Number(sees),
        1,
      );
    }
  });
});
