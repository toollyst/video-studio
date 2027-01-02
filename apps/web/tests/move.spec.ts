import { expect, type Page, test } from "@playwright/test";
import { howMany, listen } from "./help/film.ts";
import { settled } from "./help/saver.ts";

// The picture has room for exactly 960 × 540 then.
test.use({ viewport: { width: 1601, height: 1200 } });

listen();
test.beforeEach(async ({ page }) => {
  // Everything the engine is asked to do is kept.
  await page.addInitScript(() => {
    const asked: string[] = [];
    Object.assign(window, { asked });
    const post = Worker.prototype.postMessage;
    Worker.prototype.postMessage = function (ask, ...more) {
      if (ask.do === "run") asked.push(JSON.parse(ask.command).name);
      return Reflect.apply(post, this, [ask, ...more]);
    };
  });
});

async function open(page: Page, project = "tests/projects/two-shots") {
  await page.goto("/");
  await expect(page.getByLabel("Open a project folder")).toBeEnabled();
  await page.getByLabel("Open a project folder").setInputFiles(project);
  await expect(page.locator('[data-do="play.toggle"]')).toHaveText("Play");
}

const press = (page: Page, name: string) => page.getByRole("button", { name, exact: true }).click();
const field = (page: Page, name: string) => page.getByLabel(name, { exact: true });
const history = (page: Page) => page.getByRole("list", { name: "History" }).getByRole("listitem");
const points = (page: Page) => page.getByRole("list", { name: "Points" }).getByRole("listitem");
/** Says when it is at each of them. */
const arrives = (page: Page) =>
  field(page, "Arrives").evaluateAll((all) => all.map((one) => (one as HTMLInputElement).value));
const hand = (page: Page) => page.locator("[data-hand]");
const inScene = (page: Page) =>
  page.getByRole("tree", { name: "In this scene" }).locator("[aria-selected]");
const now = (page: Page) => page.locator("[data-now]").first();
const asked = (page: Page) =>
  page.evaluate(() => (window as unknown as { asked: string[] }).asked.splice(0));

/** Puts the hand on a point of the picture and goes some way, without letting go. */
async function pull(
  page: Page,
  from: [number, number],
  by: [number, number],
  button: "left" | "right" = "left",
) {
  const box = await page.locator("[data-panel=view] canvas").boundingBox();
  const [x, y] = [
    (box?.x ?? 0) + (box?.width ?? 0) * from[0],
    (box?.y ?? 0) + (box?.height ?? 0) * from[1],
  ];
  await page.mouse.move(x, y);
  await page.mouse.down({ button });
  await page.mouse.move(x + by[0], y + by[1], { steps: 4 });
}

/** Where a thing is in the picture: something is pressed there until it is the chosen one. */
async function find(page: Page, name: string, ys: number[]): Promise<[number, number]> {
  const row = inScene(page).filter({ hasText: name });
  for (const y of ys) {
    for (let x = 0.04; x < 1; x += 0.04) {
      await pull(page, [x, y], [0, 0]);
      await page.mouse.up();
      // The answer comes before the next question is answered.
      await page.waitForTimeout(40);
      if ((await row.getAttribute("aria-selected")) === "true") return [x + 0.01, y];
    }
  }
  throw new Error(`${name} is nowhere in the picture`);
}

/** A new project of this kind with a box in it, which is the chosen one. */
async function box(page: Page, kind?: string) {
  await page.goto("/");
  await expect(page.locator("main")).toHaveAttribute("data-state", "ready");
  if (kind) {
    await press(page, `New: ${kind}`);
    // Until it is open, what is done goes into the project that is still there.
    await expect(page.getByRole("status").first()).toHaveText("Untitled 1");
  }
  await press(page, "+ Make");
  await press(page, "Box");
  await field(page, "Name of the new one").press("Enter");
  const made = page.getByRole("listitem").filter({ hasText: "Box 1" });
  await made.getByText("Put in the scene").click();
  if (kind) await expect(now(page)).toContainText("m/s");
}

/** Where it is at the time that is on screen. */
const place = async (page: Page) =>
  (await now(page).textContent())
    ?.match(/-?\d+\.\d\d/g)
    ?.slice(0, 3)
    .map(Number);

test("of two at the same place the hand takes the chosen one", async ({ page }) => {
  await box(page, "3D");
  // Both are put at the same place, and nobody sees which one is in front.
  await page
    .getByRole("listitem")
    .filter({ hasText: "Box 1" })
    .getByText("Put in the scene")
    .click();
  await expect(inScene(page).filter({ hasText: "Box 1" })).toHaveCount(2);
  for (const which of [1, 0]) {
    const row = inScene(page).filter({ hasText: "Box 1" }).nth(which);
    await row.click();
    await expect(row).toHaveAttribute("aria-selected", "true");
    await expect.poll(() => place(page)).toEqual([0, 0.5, 0]);
    await pull(page, [0.5, 0.8], [120, 0]);
    await expect(hand(page)).toBeVisible();
    await page.mouse.up();
    await expect.poll(async () => (await place(page))?.[0]).toBeGreaterThan(0.5);
    await expect(row).toHaveAttribute("aria-selected", "true");
    await press(page, "Undo");
  }
});

test("a box moves because it is put somewhere else in another second", async ({ page }, info) => {
  await box(page);
  await press(page, "Shoot");
  await press(page, "Place a camera here");
  // Only then there is a film, and one looks through the camera first.
  await expect(page.getByRole("combobox", { name: "Camera" })).toBeVisible();
  await page.getByRole("combobox", { name: "Show" }).selectOption("Film");
  await expect(field(page, "Frame")).toBeVisible();
  await inScene(page).filter({ hasText: "Box 1" }).click();
  const steps = await howMany(history(page));

  // Without a path it is somewhere else all the time.
  const middle: [number, number] = [0.5, 0.5];
  await pull(page, middle, [40, 10]);
  await expect(hand(page)).toHaveText("Stands here all the time");
  await page.mouse.up();
  await expect(hand(page)).toHaveCount(0);
  await expect(history(page)).toHaveCount(steps + 1);
  await expect(points(page)).toHaveCount(0);
  await page.keyboard.press("Control+z");

  await field(page, "Frame").fill("72");
  await press(page, "Be here at 00:00:03:00");
  await pull(page, [0.3, 0.7], [0, 0]);
  await page.mouse.up();
  await expect.poll(() => arrives(page)).toEqual(["00:00:00:00", "00:00:03:00"]);
  await field(page, "Frame").fill("144");
  await expect(page.getByRole("button", { name: "Be here at 00:00:06:00" })).toBeEnabled();
  await settled(page);
  const there = await find(page, "Box 1", [0.7, 0.6, 0.65, 0.75]);
  await pull(page, there, [300, 20]);
  await expect(hand(page)).toHaveText("Here at 00:00:06:00");
  await page.screenshot({ path: info.outputPath("dragging.png") });
  await page.mouse.up();
  await expect.poll(() => arrives(page)).toEqual(["00:00:00:00", "00:00:03:00", "00:00:06:00"]);
  await expect(history(page)).toHaveCount(steps + 2);

  await field(page, "Point 2").fill("교차로");
  await field(page, "Point 2").press("Enter");
  await expect(
    page.locator("[data-panel=view] [data-point]").filter({ hasText: "교차로" }),
  ).toHaveCount(1);
  await expect(page.locator("[data-panel=view] [data-path='3']")).toContainText("Box");

  // The whole path goes along with Shift, and no new point comes.
  await page.keyboard.down("Shift");
  await pull(page, [there[0] + 300 / 960, there[1] + 20 / 540], [-60, 0]);
  await expect(hand(page)).toHaveText("Moves the whole path");
  await page.mouse.up();
  await page.keyboard.up("Shift");
  await expect(history(page)).toHaveCount(steps + 4);
  await expect(points(page)).toHaveCount(3);

  // What is not chosen stays where it is, and the button on the right only looks around.
  await page.keyboard.press("Control+z");
  await inScene(page)
    .filter({ hasText: "Box 1" })
    .click({ modifiers: ["Control"] });
  await expect(inScene(page).filter({ hasText: "Box 1" })).toHaveAttribute(
    "aria-selected",
    "false",
  );
  await settled(page);
  await asked(page);
  await pull(page, there, [50, 30]);
  await expect(page.locator("[data-box-of]")).toBeVisible();
  await page.keyboard.press("Escape");
  await expect(page.locator("[data-box-of]")).toHaveCount(0);
  await page.mouse.up();
  await expect(page.getByText("Free view")).toHaveCount(0);
  await pull(page, there, [50, 0], "right");
  await expect(page.getByText("Free view")).toBeVisible();
  await page.mouse.up({ button: "right" });
  expect(await asked(page)).toEqual([]);
});

test("what stands on a floor goes to the end of it, and up in the air only in the sky", async ({
  page,
}) => {
  await box(page, "3D");
  await field(page, "Frame").fill("48");
  // The camera is 1.6 m high and looks straight ahead, and half of the picture is this high at 1 m.
  const half = 20.25 / 2 / 35;
  for (const y of [0.53, 0.56, 0.67, 0.9]) {
    await press(page, "Be here at 00:00:02:00");
    await pull(page, [0.3, y], [0, 0]);
    await page.mouse.up();
    await expect(points(page)).toHaveCount(2);
    const z = 8 - 1.6 / ((2 * y - 1) * half);
    await expect.poll(async () => (await place(page))?.[1]).toBe(0.5);
    await expect.poll(async () => (await place(page))?.[2]).toBeCloseTo(z, 1);
    await page.keyboard.press("Control+z");
    await expect(points(page)).toHaveCount(0);
  }
  await press(page, "Be here at 00:00:02:00");
  await pull(page, [0.3, 0.2], [0, 0]);
  await page.mouse.up();
  await expect.poll(async () => (await place(page))?.[1]).toBeGreaterThan(2);
  expect((await place(page))?.[2]).toBe(0);
  await page.keyboard.press("Control+z");
  await expect(points(page)).toHaveCount(0);
  // By its upper end right below the ring that turns it, by its middle and by its lower end.
  for (const y of [0.68, 0.75, 0.83]) {
    await expect(field(page, "z")).toHaveValue("0");
    await pull(page, [0.5, y], [0, -40]);
    await page.mouse.up();
    await expect.poll(async () => Number(await field(page, "z").inputValue())).toBeLessThan(-1);
    await expect(field(page, "y")).toHaveValue("0.5");
    await page.keyboard.press("Control+z");
  }
});

test("what is up in the air comes to stand on what is pressed", async ({ page }) => {
  await box(page, "3D");
  await field(page, "Frame").fill("48");
  const lands = async (y: string) => {
    await field(page, "y").fill(y);
    await field(page, "y").press("Enter");
    await expect.poll(async () => (await place(page))?.[1]).toBe(Number(y));
    await press(page, "Be here at 00:00:02:00");
    await pull(page, [0.3, 0.85], [0, 0]);
    await page.mouse.up();
    await expect(points(page)).toHaveCount(2);
    // It was in the middle, and the page says where it is now a moment after the point is there.
    await expect.poll(async () => (await place(page))?.[0]).not.toBe(0);
    const is = await place(page);
    await page.keyboard.press("Control+z");
    await expect(points(page)).toHaveCount(0);
    return is;
  };
  const stood = await lands("0.5");
  expect(stood?.slice(1)).toEqual([0.5, 0.1]);
  for (const y of ["0.8", "3"]) expect(await lands(y)).toEqual(stood);
});

test("among photos and texts everything goes along the picture, at any height", async ({
  page,
}) => {
  await box(page, "Photos and text");
  const has = async () =>
    Promise.all(["x", "y", "z"].map(async (name) => Number(await field(page, name).inputValue())));
  // Without a path a hand makes none, whenever it comes.
  for (const [frame, y] of [7, 100, 239].map((n, at) => [n, 2 - 2 * at] as const)) {
    await field(page, "Frame").fill(`${frame}`);
    await field(page, "y").fill(`${y}`);
    await field(page, "y").press("Enter");
    await expect.poll(async () => (await place(page))?.[1]).toBe(y);
    // One point of the picture is as wide on the front of the box, 9.5 m away.
    const wide = (9.5 * 36) / 35 / 960;
    await pull(page, [0.5, 0.5 - y / 10 / (20.25 / 35)], [100, y > 0 ? 60 : -60]);
    await expect(hand(page)).toHaveText("Stands here all the time");
    await page.mouse.up();
    await expect.poll(async () => (await has())[0]).toBeCloseTo(100 * wide, 3);
    expect((await has())[1]).toBeCloseTo(y + (y > 0 ? -60 : 60) * wide, 3);
    expect((await has())[2]).toBe(0);
    await expect(points(page)).toHaveCount(0);
    await page.keyboard.press("Control+z");
    await expect.poll(async () => (await has())[0]).toBe(0);
  }
  await field(page, "Frame").fill("48");
  const stood = (await has())[1] ?? 0;
  for (const y of [0.1, 0.3, 0.5, 0.7, 0.9]) {
    await press(page, "Be here at 00:00:02:00");
    await pull(page, [0.3, y], [0, 0]);
    await page.mouse.up();
    await expect(points(page)).toHaveCount(2);
    const high = (10 * (1 - 2 * y) * 20.25) / 2 / 35;
    await expect.poll(async () => (await place(page))?.[1]).toBeCloseTo(high, 1);
    expect((await place(page))?.[2]).toBe(0);
    await page.keyboard.press("Control+z");
    await expect.poll(async () => (await place(page))?.[1]).toBeCloseTo(stood, 1);
  }
});

test("a press moves nothing any more once something else is chosen or nothing", async ({
  page,
}) => {
  await open(page);
  const button = page.locator('[data-do="motion.setPointAt"]');
  const row = (name: string) => inScene(page).filter({ hasText: name });
  const ways = [
    () => row("Ball").click({ modifiers: ["Control"] }),
    () => page.locator("[data-shot]").first().click(),
    () => row("Box").click(),
  ];
  for (const leave of ways) {
    await row("Ball").click();
    await expect(button).toHaveAttribute("aria-pressed", "false");
    await page.keyboard.press("Shift+P");
    await expect(button).toHaveAttribute("aria-pressed", "true");
    await leave();
    await expect(button).toHaveAttribute("aria-pressed", "false");
    await row("Ball").click();
    await expect(button).toBeEnabled();
    await expect(button).toHaveAttribute("aria-pressed", "false");
  }
  await asked(page);
  await pull(page, [0.3, 0.8], [0, 0]);
  await page.mouse.up();
  await expect(row("Floor")).toHaveAttribute("aria-selected", "true");
  expect(await asked(page)).toEqual([]);
});

test("several go together, and what is let go of can be undone at once", async ({ page }) => {
  // Fifty times a picture that a processor draws. It is a small one, because nobody looks at it.
  // In a page that is narrower, "Changes not exported yet." needs one more line on top, and the
  // picture goes down right when the hand comes for the second time.
  test.slow();
  await page.setViewportSize({ width: 1280, height: 700 });
  await open(page);
  await field(page, "Frame").fill("30");
  const at = await find(page, "Ball", [0.5, 0.45, 0.55, 0.4]);
  await inScene(page)
    .filter({ hasText: "Box" })
    .click({ modifiers: ["Control"] });
  await expect(inScene(page).filter({ hasText: "Box" })).toHaveAttribute("aria-selected", "true");
  await expect(page.locator("[data-panel=view] [data-path]")).toHaveCount(1);
  const steps = await howMany(history(page));
  const [before, x] = [await now(page).textContent(), field(page, "x")];
  const stood = await x.inputValue();
  await asked(page);
  for (let round = 0; round < 50; round++) {
    await pull(page, at, [30 + round, 0]);
    await page.mouse.up();
    await page.keyboard.press("Control+z");
  }
  // After the last one it looks like after the one before, which can still be on screen.
  const names: string[] = [];
  const undone = async () => {
    names.push(...(await asked(page)));
    return names.filter((name) => name === "history.undo").length;
  };
  await expect.poll(undone, { timeout: 30_000 }).toBe(50);
  await expect(page.getByRole("button", { name: /^Redo/ })).toBeEnabled();
  await expect(history(page)).toHaveCount(steps + 1);
  await expect(x).toHaveValue(stood);
  await expect(now(page)).toHaveText(before ?? "");
  expect(names.filter((name) => name === "drag.commit")).toHaveLength(50);
  for (const [at, name] of names.entries()) {
    if (name === "history.undo") expect(names[at - 1]).toBe("drag.commit");
  }
  await page.keyboard.press("Control+Shift+Z");
  await expect(x).not.toHaveValue(stood);
  await expect(page.locator("[data-panel=view] [data-point]")).toHaveCount(4);
  await page.keyboard.press("Control+z");
  await expect(page.locator("[data-panel=view] [data-point]")).toHaveCount(3);

  // Escape is as if nothing had been.
  await pull(page, at, [80, 0]);
  await expect(hand(page)).toHaveText("Stands here all the time");
  await page.keyboard.press("Escape");
  await expect(hand(page)).toHaveCount(0);
  await page.mouse.up();
  await expect(x).toHaveValue(stood);
  await expect(history(page)).toHaveCount(steps + 1);
});

test("a number whose panel goes away while it is dragged is let go of", async ({ page }) => {
  await open(page);
  await inScene(page).filter({ hasText: "Ball" }).click();
  const x = field(page, "x");
  await expect(x).toHaveValue("3");
  const handle = page.locator("[data-placement] [data-do='drag.begin']").first();
  await handle.scrollIntoViewIfNeeded();
  await handle.hover();
  await page.mouse.down();
  await page.mouse.move(900, 500, { steps: 5 });
  await expect(x).not.toHaveValue("3");
  await asked(page);
  // Without the mouse, which is still held.
  await inScene(page)
    .filter({ hasText: "Floor" })
    .evaluate((row: HTMLElement) => row.click());
  await expect.poll(() => asked(page)).toEqual(["drag.cancel"]);
  await page.mouse.up();
  await inScene(page).filter({ hasText: "Ball" }).click();
  await expect(x).toHaveValue("3");
  await x.fill("5");
  await x.press("Enter");
  await expect(history(page)).toHaveCount(2);
});

test("looking around while a film plays stops it, and back is where it stopped", async ({
  page,
}) => {
  await open(page);
  const [button, frame] = [page.locator('[data-do="play.toggle"]'), field(page, "Frame")];
  await button.click();
  await expect.poll(async () => Number(await frame.inputValue())).toBeGreaterThan(5);
  await pull(page, [0.5, 0.1], [60, 0], "right");
  await page.mouse.up({ button: "right" });
  await expect(page.getByText("Free view")).toBeVisible();
  await press(page, "Back");
  await expect(button).toHaveText("Play");
  const stopped = Number(await frame.inputValue());
  expect(stopped).toBeGreaterThan(5);
  await settled(page);
  await expect(frame).toHaveValue(`${stopped}`);
});
