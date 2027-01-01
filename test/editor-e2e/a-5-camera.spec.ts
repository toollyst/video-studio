import { covers, expect, onlyIn, picture, same, test, thereAndBack } from "./a-app.ts";
import type { Seen } from "./app.ts";

onlyIn("new");
const CAMERA = "Camera A (camera)";

test.beforeEach(async ({ a }) => {
  await a.add("Box", "Red");
  await a.chooseNamed("Red");
  await a.write("y", "1");
  await a.write("z", "3");
  await a.chooseNamed(CAMERA);
});

test.describe("The lens", () => {
  for (const [field, value] of [
    ["Length of the lens", "85"],
    ["How much it sees", "90"],
  ] as const)
    test(`${field} ${value}`, async ({ a, look }) => {
      const before = await a.project();
      const was = await look("before");
      await a.write(field, value);
      expect(Number(await a.read(field))).toBeCloseTo(Number(value), 1);
      picture.hasChanged(await look("after"), was);
      await thereAndBack(a, before);
      covers("camera.lens");
    });
  test("a usual one", async ({ a }) => {
    for (const lens of await a.choices("A usual one")) {
      const mm = Number.parseFloat(lens);
      if (!mm) continue;
      await a.pick("A usual one", lens);
      expect(Number(await a.read("Length of the lens"))).toBe(mm);
    }
  });
  test("the keys [ and ] go from one to the next, and stop at the ends", async ({ a }) => {
    const lens = async () => {
      await a.chooseNamed(CAMERA);
      return Number(await a.read("Length of the lens"));
    };
    await a.write("Length of the lens", "35");
    await a.chooseNothing();
    for (const mm of [50, 75, 100, 100]) {
      await a.key("]");
      expect(await lens()).toBe(mm);
      await a.chooseNothing();
    }
    for (const mm of [75, 50, 35, 25, 18, 18]) {
      await a.key("[");
      expect(await lens()).toBe(mm);
      await a.chooseNothing();
    }
    covers("view.nextLens");
  });
  test("a larger sensor sees more", async ({ a }) => {
    const angle = async () => Number(await a.read("How much it sees"));
    const was = await angle();
    // Both, or the picture takes only a part of its width.
    await a.write("sensor height", "40.5");
    await a.write("sensor width", "72");
    expect(await angle()).toBeGreaterThan(was);
  });
});

test.describe("How bright it is", () => {
  const brighter = (is: Seen, was: Seen) => expect(is.mean).toBeGreaterThan(was.mean + 2);
  for (const [field, dark, bright] of [
    ["Aperture f/", "8", "1.4"],
    ["Shutter angle", "45", "360"],
    ["ISO", "200", "3200"],
    ["Filter", "3", "0"],
    ["Brighter by", "-1", "1"],
  ] as const)
    test(`${field}: ${dark} is darker than ${bright} when the scene does not follow`, async ({
      a,
      look,
    }) => {
      if (field !== "Brighter by") await a.toggle("Keep the brightness of the scene");
      const old = await a.read(field);
      const was = await look("before");
      await a.write(field, dark);
      const low = await look(dark);
      await a.write(field, bright);
      brighter(await look(bright), low);
      while ((await a.read(field)) !== old) await a.undo();
      picture.isAsBefore(await look("undone"), was);
      covers("camera.exposure");
    });
  test("Keep the brightness: another aperture changes only what is soft", async ({ a, look }) => {
    const was = await look("before");
    await a.write("Aperture f/", "11");
    picture.isAsBright(await look("f/11"), was);
  });
});

test.describe("What is sharp", () => {
  test.beforeEach(async ({ a }) => {
    await a.write("Aperture f/", "1.4");
  });
  test("pressed in the picture: near things sharp, then far ones", async ({ a, look }) => {
    const before = await a.project();
    await a.press("Press what is sharp");
    await a.choose([0.5, 0.65]);
    await a.chooseNamed(CAMERA);
    expect(Number(await a.read("Sharp at"))).toBeGreaterThan(3);
    expect(Number(await a.read("Sharp at"))).toBeLessThan(6);
    const near = await look("near");
    picture.hasContent(near);
    await thereAndBack(a, before);
    covers("camera.focus");
  });
  test("pressed in the sky: sharp far away, without an error", async ({ a, look }) => {
    const was = await look("before");
    await a.press("Press what is sharp");
    await a.choose([0.5, 0.1]);
    expect(await a.says()).toBe("");
    const is = await look("sharp far away");
    picture.hasContent(is);
    picture.isAsBright(is, was);
  });
  for (const [meters, ok] of [
    ["0.5", true],
    ["100", true],
    ["0", false],
    ["-1", false],
    ["abc", false],
  ] as const)
    test(`Sharp at ${meters} is ${ok ? "taken" : "refused with a reason"}`, async ({ a, look }) => {
      await a.pick("On", "A distance");
      await a.write("Sharp at", "4");
      const was = await look("4 m");
      await a.write("Sharp at", meters);
      expect((await a.says()) === "").toBe(ok);
      expect(await a.read("Sharp at")).toBe(ok ? meters : "4");
      const is = await look(`${meters} m`);
      picture.isAsBright(is, was);
      if (!ok) picture.isAsBefore(is, was);
    });
  test("sharp on a thing, wherever it goes", async ({ a }) => {
    await a.pick("On", "Red");
    expect(await a.choice("On")).toBe("Red");
    await a.chooseNamed("Red");
    await a.write("z", "-3");
    await a.chooseNamed(CAMERA);
    expect(await a.choice("On")).toBe("Red");
    const many = (await a.steps()).length;
    await a.press("Delete");
    expect((await a.steps()).length).toBe(many + 1);
    expect(await a.choice("On")).not.toBe("Red");
  });
  test("Show what is too bright: stripes, and none after it", async ({ a, look }) => {
    await a.write("Brighter by", "14");
    const was = await look("too bright");
    await a.press("Show what is too bright");
    picture.hasChanged(await look("stripes"), was);
    await a.press("Show what is too bright");
    picture.isAsBefore(await look("without"), was);
  });
});

test.describe("What carries a camera", () => {
  const LEVELS = {
    Dolly: [],
    Arm: [
      ["Arm length m", "2"],
      ["Arm raise \u00b0", "30"],
      ["Arm swing \u00b0", "20"],
    ],
    Head: [],
    Fix: [
      ["Fix pan \u00b0", "20"],
      ["Fix tilt \u00b0", "-10"],
      ["Fix roll \u00b0", "15"],
      ["Fix x m", "0.5"],
      ["Fix y m", "0.5"],
      ["Fix z m", "1"],
    ],
    Hand: [
      ["Hand size % of the picture", "4"],
      ["Hand roll \u00b0", "2"],
      ["Hand speed", "2"],
      ["Hand seed", "7"],
    ],
  } as const;
  for (const [level, fields] of Object.entries(LEVELS))
    test(`${level}: on, its numbers, and off again`, async ({ a, look }) => {
      const was = await look("before");
      expect(await a.isOn(`${level}: On`), "all of them are on, and do nothing yet").toBe(true);
      for (const [field, value] of fields) {
        await a.write(field, value);
        expect(await a.read(field), field).toBe(value);
      }
      await a.toSecond(1);
      if (fields.length) picture.hasChanged(await look("at 1 s"), was);
      await a.toSecond(0);
      await a.toggle(`${level}: On`);
      expect(await a.isOn(`${level}: On`)).toBe(false);
      picture.isAsBefore(await look("off"), was);
      covers("camera.explain");
    });
  test("Hand: 50% is taken as 50", async ({ a }) => {
    await a.write("Hand size % of the picture", "3");
    expect(await a.read("Hand size % of the picture")).toBe("3");
    await a.write("Hand size % of the picture", "5%");
    await a.keyInField("Tab");
    expect(await a.read("Hand size % of the picture")).toBe("5");
  });
  test("a span from a later moment, and taken out", async ({ a }) => {
    const before = await a.steps();
    await a.toSecond(2);
    await a.press("Add span");
    expect((await a.steps()).length).toBe(before.length + 1);
    await a.press("Delete span");
    expect((await a.steps()).length).toBe(before.length + 2);
  });
  test("follows Red: it goes where Red goes", async ({ a }) => {
    await a.pick("Follows", "Red");
    const [x] = await a.where();
    await a.chooseNamed("Red");
    await a.write("x", "3");
    await a.chooseNamed(CAMERA);
    expect((await a.where())[0]).toBeCloseTo(x + 3, 1);
  });
});

test.describe("Cameras", () => {
  test("Place a camera here: the same picture, to the point", async ({ a, look, page }) => {
    await a.goTo("shoot");
    const was = await look("Camera A");
    const before = await a.project();
    await a.press("Place a camera here");
    const cameras = page.locator("[data-panel=cameras]").getByRole("button");
    await expect(cameras.filter({ hasText: /^2/ })).toBeVisible();
    await cameras.filter({ hasText: /^2/ }).click();
    picture.isAsBefore(await look("the new one"), was);
    await a.undo();
    await same(a, before);
  });
  test("pressed while the film plays, it looks through that camera", async ({ a, page }) => {
    // Repaired: issue 192.
    await a.add("Camera", "Second");
    await a.goTo("shoot");
    await a.play();
    const second = page
      .locator("[data-panel=cameras]")
      .getByRole("button")
      .filter({ hasText: /^2/ });
    await second.click();
    await expect(second).toHaveAttribute("aria-pressed", "true");
  });
  test("A camera of its own for this shot", async ({ a }) => {
    await a.toSecond(4);
    await a.press("Cut here");
    await a.chooseShot(2);
    const before = await a.project();
    await a.press("A camera of its own");
    const { shots } = await a.outline();
    expect(shots[0].camera).not.toBe(shots[1].camera);
    await thereAndBack(a, before);
  });
});
