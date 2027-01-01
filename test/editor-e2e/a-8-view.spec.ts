import { covers, expect, known, onlyIn, picture, same, test } from "./a-app.ts";

onlyIn("new");
test.beforeEach(async ({ a }) => {
  await a.add("Box", "Red");
  await a.chooseNamed("Red");
  await a.write("y", "1");
  await a.write("z", "3");
  await a.chooseNothing();
});

test.describe("Choosing", () => {
  test("a press, Ctrl for one more, the sky lets all go", async ({ a, page }) => {
    await a.add("Box", "Blue");
    await a.chooseNamed("Blue");
    await a.write("x", "-2");
    await a.write("z", "2");
    await a.chooseNothing();
    expect(await a.chosen()).toEqual([]);
    await a.choose([0.5, 0.6]);
    await expect.poll(() => a.chosen()).toEqual(["Red"]);
    await page.keyboard.down("Control");
    await a.choose([0.22, 0.75]);
    await page.keyboard.up("Control");
    await expect.poll(async () => (await a.chosen()).sort()).toEqual(["Blue", "Red"]);
    await a.choose([0.5, 0.03]);
    await expect.poll(() => a.chosen()).toEqual([]);
    covers("view.pick", "view.chooseAt");
  });
  test("a box drawn from the sky around several", async ({ a, page }) => {
    await a.add("Box", "Blue");
    await a.chooseNamed("Blue");
    await a.write("x", "-2");
    await a.chooseNothing();
    const { x, y, width, height } = await a.shows("picture");
    await page.mouse.move(x + 5, y + 5);
    await page.mouse.down();
    await page.mouse.move(x + width - 5, y + height - 5, { steps: 8 });
    await page.mouse.up();
    await expect
      .poll(async () => (await a.chosen()).sort())
      .toEqual(expect.arrayContaining(["Blue", "Red"]));
    covers("view.chooseIn", "view.inBox");
  });
  test("what is chosen is let go from inside a field with Escape", async ({ a, page }) => {
    await a.chooseNamed("Red");
    await page.locator("[data-panel=values]").getByLabel("x", { exact: true }).first().click();
    await a.keyInField("Escape");
    await expect.poll(() => a.chosen()).toEqual([]);
  });
  test("Only what this shot shows leaves out what is behind the camera", async ({ a }) => {
    await a.add("Box", "Behind");
    await a.chooseNamed("Behind");
    await a.write("z", "40");
    await a.press("Only what this shot shows");
    await expect.poll(() => a.names()).not.toContain("Behind");
    expect(await a.names()).toContain("Red");
    await a.press("Only what this shot shows");
    await expect.poll(() => a.names()).toContain("Behind");
  });
});

test.describe("What helps to see", () => {
  for (const [button, box] of [
    ["Guides", "Thirds"],
    ["Guides", "Middle of it"],
    ["Guides", "Safe areas"],
  ] as const)
    test(`${button}: ${box}`, async ({ a, look }) => {
      const was = await look("without");
      await a.press(button);
      for (const one of ["Thirds", "Middle of it", "Safe areas"])
        if ((await a.isOn(one)) !== (one === box)) await a.toggle(one);
      // Thin lines, so only little of the picture is another one.
      const is = await look(box);
      const others = is.rgb.filter((v, i) => Math.abs(v - (was.rgb[i] ?? 0)) > 3).length;
      expect(others, "nothing is drawn").toBeGreaterThan(10);
      await a.press(button);
      picture.isAsBefore(await look("off again"), was);
    });
  test("Guides: also as another ratio, and one more", async ({ a, look }) => {
    await a.press("Guides");
    const was = await look("guides");
    await a.pick("Also as", "2.39");
    const wide = await look("2.39");
    picture.hasChanged(wide, was);
    await a.pick("and as", "1.85");
    picture.hasChanged(await look("and 1.85"), wide);
  });
  test("Before and after: the way as other ones of it, and as many as said", async ({
    a,
    look,
    page,
  }) => {
    await a.chooseNamed("Red");
    await a.press("Place x over time");
    await a.toSecond(4);
    await a.write("Place x", "4");
    await a.toSecond(1);
    await a.chooseNothing();
    const was = await look("without");
    await a.press("Before and after");
    picture.hasChanged(await look("with"), was);
    const times = page.getByLabel("Times", { exact: true }).first();
    await times.click();
    await page.keyboard.press("End");
    for (let i = 0; i < 4; i++) await page.keyboard.press("Backspace");
    await page.keyboard.type("5");
    await page.keyboard.press("Enter");
    await expect(times).toHaveValue("5");
    await a.write("Every so many frames", "40");
    picture.hasContent(await look("5 times, every 40"));
    await a.press("Before and after");
    picture.isAsBefore(await look("off again"), was);
  });
  test("All paths: also those of what is not chosen", async ({ a, look }) => {
    await a.chooseNamed("Red");
    await a.press("Go there");
    await a.choose([0.8, 0.8]);
    await a.key("Enter");
    await a.chooseNothing();
    const was = await look("nothing is chosen");
    await a.press("All paths");
    const is = await look("all paths");
    const blue = is.rgb.filter((v, i) => i % 3 === 2 && v - (was.rgb[i] ?? 0) > 20).length;
    expect(blue, "a path is seen").toBeGreaterThan(20);
    await a.press("All paths");
    picture.isAsBefore(await look("off again"), was);
  });
  test("Arrows and Together", async ({ a }) => {
    await a.add("Box", "Blue");
    await a.chooseNamed("Blue");
    await a.write("x", "2");
    await a.chooseNamed("Red");
    expect(await a.hasHandle("move x"), "none at first").toBe(false);
    await a.press("Arrows");
    expect(await a.hasHandle("move x")).toBe(true);
    await a.chooseAlso("Blue");
    const place = async (at: number) => (await a.outline()).placements.at(at).p;
    const were = [await place(-2), await place(-1)];
    await a.grab("turn y", [70, 20]);
    const are = [await place(-2), await place(-1)];
    expect(are, "together they go around one middle").not.toEqual(were);
    await a.undo();
    await a.press("Together");
    await a.grab("turn y", [70, 20]);
    expect([await place(-2), await place(-1)], "each around itself").toEqual(were);
  });
  test("Quality: My own, every number, and what is refused", async ({ a }) => {
    await a.pick("Quality", "My own");
    for (const [field, value, no] of [
      ["Points", "0.8", "9"],
      ["Shadows of a lamp", "1024", "0"],
      ["Softest rim", "8", "1"],
    ] as const) {
      await a.write(field, value);
      expect(await a.read(field), field).toBe(value);
      await a.write(field, no);
      expect(await a.read(field), `${field} ${no}`).toBe(value);
      expect(await a.says(), `the limits of ${field}`).toMatch(/from .* to|more than|at least/);
    }
  });
  test("a film alone and a scene alone: N, C, B, [ and Shift+Z work in both", async ({
    a,
    page,
  }) => {
    const pressed = (name: string) =>
      page.getByRole("button", { name, exact: true }).first().getAttribute("aria-pressed");
    for (const show of ["Film", "001 Scene 1"]) {
      await a.pick("Show", show);
      for (const [key, button] of [
        ["n", "Snap"],
        ["c", "Aim"],
      ] as const) {
        const was = await pressed(button);
        await a.key(key);
        expect(await pressed(button), `${key} in ${show}`).not.toBe(was);
        await a.key(key);
        expect(await pressed(button)).toBe(was);
      }
    }
  });
  test("keys are not taken while somebody types a name", async ({ a, page }) => {
    await a.chooseNamed("Red");
    const pinned = async () => (await a.outline()).placements.at(-1).pinned;
    await a.write("Name", "ngcdbv", null);
    expect(
      await page
        .getByRole("button", { name: "Snap", exact: true })
        .first()
        .getAttribute("aria-pressed"),
    ).toBe("false");
    await a.keyInField("Enter");
    expect(await a.names()).toContain("ngcdbv");
    expect(await pinned()).toBe(false);
  });
});

test.describe("Small picture and plan", () => {
  test("V swaps them, and again", async ({ a, look }) => {
    const was = await look("before");
    await a.key("v");
    picture.hasChanged(await look("swapped"), was);
    await a.key("v");
    picture.isAsBefore(await look("swapped back"), was);
    covers("view.swap");
  });
  test("the small picture shows what is chosen, alone; it is hidden and comes again", async ({
    a,
    page,
  }) => {
    await a.goTo("shoot");
    await a.chooseNamed("Red");
    await a.pick("Small picture", "Chosen thing");
    expect(await a.choice("Small picture")).toBe("Chosen thing");
    const small = page.locator("[data-panel=small]");
    await a.press("Hide");
    await expect(small.locator("canvas").first()).toBeHidden();
    await a.press("Show");
    await expect(small.locator("canvas").first()).toBeVisible();
  });
  test("F brings what is chosen into the plan", async ({ a, look }) => {
    await a.chooseNamed("Red");
    await a.zoomPlan(12);
    const far = await look("far away", "plan");
    await a.key("f");
    picture.hasChanged(await look("after F", "plan"), far);
  });
  test("Cut at: what is higher is not in the plan", async ({ a, look }) => {
    const was = await look("all", "plan");
    await a.write("Cut at m", "0.4");
    picture.hasChanged(await look("cut at 0.4", "plan"), was);
    await a.write("Cut at m", "");
    picture.isAsBefore(await look("all again", "plan"), was);
  });
  test("Whole screen, and Escape", async ({ a, page }) => {
    const { width } = await a.shows("picture");
    await a.press("Whole screen");
    await expect.poll(async () => (await a.shows("picture")).width).toBeGreaterThan(width * 1.2);
    await page.keyboard.press("Escape");
    await expect.poll(async () => (await a.shows("picture")).width).toBeCloseTo(width, 0);
  });
});

test.describe("Moments", () => {
  test("the ruler shows the frame that is pressed, also in the right half of a frame", async ({
    a,
    page,
  }) => {
    // Repaired: issue 152.
    const ruler = page.locator("[data-panel=timeline] .ruler").first();
    const at = await ruler.boundingBox();
    if (!at) throw new Error("there is no ruler");
    const one = at.width / 240;
    for (const [frame, share] of [
      [60, 0.2],
      [60, 0.8],
      [133, 0.5],
      [200, 0.7],
    ] as const) {
      await page.mouse.click(at.x + (frame + share) * one, at.y + at.height / 2);
      await expect.poll(() => a.frame(), `${share} of frame ${frame}`).toBe(frame);
    }
    covers("view.time");
  });
  for (const [typed, is] of [
    ["100", 100],
    ["2*8", 16],
    ["-5", 0],
    ["99999", 239],
  ] as const)
    test(`Frame ${typed} shows ${is}`, async ({ a }) => {
      // Repaired: issue 187.
      await a.write("Frame", typed);
      expect(await a.frame()).toBe(is);
      expect(await a.read("Frame")).toBe(String(is));
    });
  test("Timecode", async ({ a }) => {
    await a.write("Timecode", "00:00:03:12");
    expect(await a.frame()).toBe(84);
    await a.write("Timecode", "abc");
    expect(await a.frame()).toBe(84);
  });
  test("what was set for looking is as it was after a reload", async ({ a }) => {
    await a.press("Guides");
    await a.toSecond(3);
    await a.goTo("shoot");
    expect(await a.frame()).toBe(72);
    await a.reload();
    // Closed until the whole page is worked over, not repaired.
    known(198);
    expect(await a.frame()).toBe(72);
  });
  test("a reload keeps the project exactly", async ({ a }) => {
    const before = await a.project();
    await a.reload();
    await same(a, before);
  });
});
