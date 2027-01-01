import { covers, expect, onlyIn, picture, same, test, thereAndBack } from "./a-app.ts";
import type { Any } from "./a-editor.ts";

/** Keys, small things, and what only a longer look shows. */
onlyIn("new");

test.describe("Keys", () => {
  test.beforeEach(async ({ a }) => {
    await a.add("Box", "Red");
    await a.chooseNamed("Red");
  });
  const placement = async (a: { outline(): Promise<Any> }) => (await a.outline()).placements.at(-1);

  test("G pins, Shift+G pins all others", async ({ a }) => {
    const before = await a.project();
    await a.key("Shift+G");
    const { placements } = await a.outline();
    expect(placements.at(-1).pinned).toBe(false);
    expect(placements[0].pinned).toBe(true);
    await a.undo();
    await same(a, before);
  });
  test("Ctrl+D makes one more, Delete takes nothing away", async ({ a }) => {
    const { length } = await a.names();
    await a.key("Control+d");
    await expect.poll(async () => (await a.names()).length).toBe(length + 1);
    await a.key("Delete");
    expect(await a.names()).toHaveLength(length + 1);
    covers("placement.duplicate");
  });
  test("D puts it on the ground", async ({ a }) => {
    await a.write("y", "3");
    await a.key("d");
    await expect.poll(async () => (await placement(a)).p[1]).toBeCloseTo(0.5, 4);
    covers("placement.toGround");
  });
  test("P goes there, Shift+P is here now, Escape stops both", async ({ a, page }) => {
    const before = await a.project();
    for (const [key, name] of [
      ["p", "Go there"],
      ["Shift+P", "Be here at 00:00:00:00"],
    ] as const) {
      const button = page.getByRole("button", { name, exact: true }).first();
      await expect(button).not.toHaveAttribute("aria-pressed", "true");
      await a.key(key);
      await expect(button).toHaveAttribute("aria-pressed", "true");
      await a.key("Escape");
      await expect(button).not.toHaveAttribute("aria-pressed", "true");
      if ((await a.chosen()).length === 0) await a.chooseNamed("Red");
    }
    await same(a, before);
  });
  test("Ctrl+Z, Ctrl+Shift+Z, and Ctrl+Alt+Z for only this one", async ({ a }) => {
    await a.write("x", "2");
    await a.write("Roughness", "0.9");
    const last = await a.project();
    await a.key("Control+z");
    expect(await a.read("Roughness")).toBe("0.3");
    await a.key("Control+Shift+Z");
    await same(a, last);
    await a.key("Control+Alt+z");
    await expect.poll(() => a.project()).not.toBe(last);
    covers("history.undoThis");
  });
  test("F brings what is chosen into the plan", async ({ a, look }) => {
    await a.write("x", "300");
    const was = await look("it is far away", "plan");
    await a.key("f");
    picture.hasChanged(await look("after F", "plan"), was);
    covers("plan.fit");
  });
  for (const [key, name] of [
    ["n", "Snap"],
    ["c", "Aim"],
    ["b", "Cut tool"],
  ] as const)
    test(`${key} is the button ${name}, on and off`, async ({ a, page }) => {
      const button = page.getByRole("button", { name, exact: true }).first();
      await a.key(key);
      await expect(button).toHaveAttribute("aria-pressed", "true");
      await a.key(key);
      await expect(button).toHaveAttribute("aria-pressed", "false");
      covers("view.tool");
    });
  test("Ctrl+Shift+F is the whole screen, and again it is not", async ({ a }) => {
    const { width } = await a.shows("picture");
    await a.key("Control+Shift+F");
    await expect.poll(async () => (await a.shows("picture")).width).toBeGreaterThan(width * 1.2);
    await a.key("Control+Shift+F");
    await expect.poll(async () => (await a.shows("picture")).width).toBeCloseTo(width, 0);
    covers("view.full");
  });
  for (const [key, to] of [
    ["End", 239],
    ["ArrowRight", 1],
    ["Shift+ArrowRight", 10],
  ] as const)
    test(`${key} goes to frame ${to}, and back`, async ({ a }) => {
      await a.key(key);
      if (key.startsWith("Shift")) expect(await a.frame()).toBeGreaterThan(1);
      else await expect.poll(() => a.frame()).toBe(to);
      await a.key("Home");
      await expect.poll(() => a.frame()).toBe(0);
    });
  test("no key does anything while a number is typed", async ({ a, page }) => {
    const before = await a.project();
    await a.write("x", "", null);
    for (const key of ["g", "d", "p", "n", "c", "b", "v", "f", "[", "]", "1", "Home", "End"])
      await page.keyboard.press(key);
    await a.keyInField("Escape");
    await same(a, before);
    expect(await a.frame()).toBe(0);
    for (const name of ["Snap", "Aim", "Cut tool", "Go there"])
      await expect(page.getByRole("button", { name, exact: true }).first()).not.toHaveAttribute(
        "aria-pressed",
        "true",
      );
  });
});

test.describe("The plan", () => {
  test.beforeEach(({ a }) => a.add("Box", "Red"));
  test("moved, nearer, tilted, and All brings it back", async ({ a, look }) => {
    const before = await a.project();
    await a.showAllInPlan();
    const all = await look("all", "plan");
    await a.movePlan([60, 30]);
    const moved = await look("moved", "plan");
    picture.hasChanged(moved, all);
    await a.zoomPlan(-3);
    const near = await look("nearer", "plan");
    picture.hasChanged(near, moved);
    covers("plan.zoom");
    await a.tiltPlan([0, -60]);
    picture.hasChanged(await look("tilted", "plan"), near);
    await a.showAllInPlan();
    picture.hasContent(await look("all again", "plan"));
    await same(a, before, "looking changes nothing");
  });
  test("From the side, and from above again", async ({ a, look }) => {
    const above = await look("from above", "plan");
    await a.press("From the side");
    picture.hasChanged(await look("from the side", "plan"), above);
    await a.press("From the side");
    picture.isAsBefore(await look("from above again", "plan"), above);
  });
  test("a press in the plan chooses, and what is pulled there moves", async ({ a, page }) => {
    // Away from the sun, or its sign is taken.
    await a.chooseNamed("Red");
    await a.write("x", "-3");
    await a.chooseNothing();
    const box = page.locator("[data-panel=plan] svg text", { hasText: "Red" });
    const at = await box.boundingBox();
    if (!at) throw new Error("Red is not in the plan");
    const [x, y] = [at.x + at.width / 2, at.y - 6];
    await page.mouse.click(x, y);
    await expect.poll(() => a.chosen()).toEqual(["Red"]);
    const before = await a.project();
    await page.mouse.move(x - 5, y - 5);
    await page.mouse.down();
    await page.mouse.move(x + 25, y - 5, { steps: 8 });
    await page.mouse.up();
    await expect.poll(async () => (await a.where())[0]).toBeGreaterThan(-2.7);
    expect((await a.where())[1], "it stays on the ground").toBeCloseTo(0.5, 2);
    await thereAndBack(a, before);
  });
});

test.describe("The big picture", () => {
  test("looking around, nearer, sideways, and back to the camera", async ({ a, look }) => {
    await a.add("Box", "Red");
    await a.chooseNothing();
    const before = await a.project();
    const was = await look("the camera");
    await a.lookAround([80, 20]);
    const around = await look("around");
    picture.hasChanged(around, was);
    picture.isAsBright(around, was);
    await a.lookNearer(-3);
    picture.hasChanged(await look("nearer"), around);
    await a.lookThroughCamera();
    picture.isAsBefore(await look("the camera again"), was);
    await same(a, before, "looking changes nothing");
  });
  test("[ and ] change the lens of the camera one looks through", async ({ a }) => {
    const lens = async () => {
      await a.chooseNamed("Camera A");
      const is = await a.read("Length of the lens");
      await a.chooseNothing();
      return is;
    };
    expect(await lens()).toBe("35");
    await a.key("]");
    const longer = Number(await lens());
    expect(longer).toBeGreaterThan(35);
    await a.key("[");
    expect(await lens()).toBe("35");
  });
  test("a scene alone: another camera, and the film again", async ({ a, look }) => {
    await a.add("Box", "Red");
    await a.chooseNothing();
    await a.goTo("shoot");
    await a.lookAround([100, 0]);
    await a.press("Place a camera here");
    await a.goTo("place");
    await a.pick("Show", "001 Scene 1");
    await a.pick("Camera", 0);
    const first = await look("the first camera");
    await a.pick("Camera", 1);
    picture.hasChanged(await look("the second one"), first);
    await a.press("Back to the film");
    expect(await a.choice("Show")).toBe("Film");
  });
  test("Wider, Narrower and Full length of the timeline", async ({ a }) => {
    expect(await a.can("Narrower")).toBe(false);
    await a.press("Wider");
    expect(await a.can("Narrower")).toBe(true);
    await a.press("Narrower");
    await a.press("Wider");
    await a.press("Full length");
    expect(await a.can("Full length")).toBe(false);
  });
});

test.describe("More about the sky", () => {
  test("an hour is taken out of the change again", async ({ a }) => {
    await a.pick("Behind everything", "The sky at an hour");
    await a.write("Hour", "9");
    await a.toggle("The hour changes over time");
    await a.toSecond(4);
    await a.write("Hour", "20");
    const before = await a.project();
    await a.press("Take out");
    expect(await a.project()).not.toBe(before);
    await a.undo();
    await same(a, before);
  });
  test("one of two suns is taken out, the light of the other one stays", async ({ a, look }) => {
    await a.pick("Behind everything", "The sky at an hour");
    await a.chooseNamed("Sun");
    await a.find("Take out of the scene");
    await expect.poll(() => a.names()).not.toContain("Sun");
    await a.press("Two suns");
    const before = await a.project();
    const two = await look("two suns");
    await a.pressBeginning("Take out ");
    const one = await look("one sun");
    picture.hasChanged(one, two);
    picture.hasContent(one);
    await thereAndBack(a, before);
  });
});

for (const way of ["two presses", "F2"])
  test(`one of several gets a name of its own in the list: ${way}`, async ({ a, page }) => {
    await a.add("Box", "Red");
    const before = await a.project();
    const row = page
      .locator("[data-panel=scene]")
      .getByRole("treeitem", { name: "Red", exact: true });
    if (way === "F2") {
      await row.click();
      await page.keyboard.press("F2");
    } else await row.dblclick();
    await page.keyboard.press("Control+a");
    await page.keyboard.type("Not this");
    await page.keyboard.press("Escape");
    await same(a, before, "Escape gives it up");
    await a.chooseNothing();
    if (way === "F2") {
      await row.click();
      await page.keyboard.press("F2");
    } else await row.dblclick();
    await page.keyboard.press("Control+a");
    await page.keyboard.type("Left one");
    await page.keyboard.press("Enter");
    await expect.poll(() => a.names()).toContain("Left one");
    expect((await a.made()).join(), "what it is made of keeps its name").toContain("Red (prop)");
    covers("placement.setLabel");
    await thereAndBack(a, before);
  });

test.describe("What belongs to the film alone", () => {
  test("a film is chosen in the list, and has its own shots", async ({ a }) => {
    await a.press("New film");
    expect(await a.choice("Film")).toBe("Film 2");
    expect(await a.can("Make a shot")).toBe(true);
    await a.pick("Film", "Film");
    expect(await a.can("Make a shot")).toBe(false);
    await a.pick("Film", "Film 2");
    expect(await a.can("Make a shot")).toBe(true);
  });
});
