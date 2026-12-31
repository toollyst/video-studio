import { expect, type Page, test } from "@playwright/test";
import { settled } from "./help/saver.ts";

const errors: string[] = [];
test.beforeEach(async ({ page }) => {
  errors.length = 0;
  page.on("pageerror", (error) => errors.push(error.message));
  page.on("console", (message) => message.type() === "error" && errors.push(message.text()));
  await page.goto("/");
  await expect(page.getByLabel("Open a project folder")).toBeEnabled();
});
test.afterEach(() => expect(errors).toEqual([]));

const blocks = (page: Page) => page.locator("[data-shot]");
const does = (page: Page, name: string) => page.locator(`button[data-do="shot.${name}"]`);
const field = (page: Page, name: string) => page.getByLabel(name, { exact: true });
const numbers = (page: Page) => page.locator("[data-shot] small").allTextContents();
const inScene = (all: string[]) => all.map((number) => `001-${number}`);

async function enter(page: Page, name: string, value: string) {
  await field(page, name).fill(value);
  await field(page, name).press("Enter");
}

async function openTwo(page: Page) {
  await page.getByLabel("Open a project folder").setInputFiles("tests/projects/two-shots");
  await expect(blocks(page)).toHaveCount(2);
}

/** Drags the block at `from` so far that it is let go in the left part of the one at `to`. */
async function drag(page: Page, from: number, to: number, end = async () => page.mouse.up()) {
  const all = await Promise.all([from, to].map((at) => blocks(page).nth(at).boundingBox()));
  const [a, b] = all;
  if (!a || !b) throw new Error("no such block");
  await page.mouse.move(a.x + a.width / 2, a.y + 70);
  await page.mouse.down();
  await page.mouse.move(b.x + b.width / 4, b.y + 70, { steps: 5 });
  await expect(page.locator("[data-drop]")).toHaveCount(1);
  await end();
  await expect(page.locator("[data-drop]")).toHaveCount(0);
}

test("a block is as wide as its shot is long, and none is there for one that is off", async ({
  page,
}) => {
  await openTwo(page);
  await blocks(page).first().click();
  await does(page, "add").click();
  await expect(field(page, "Number")).toHaveValue("001-0015");
  await field(page, "In the film").click();
  const [first, last] = [
    /1 001-0010.*Camera A 00:00:00:00 · 2\.5 s · 60 f$/,
    /3 001-0020.*Camera B 00:00:02:12 · 1\.5 s · 36 f$/,
  ];
  await expect(blocks(page)).toHaveText([first, last]);
  const off = page.locator("[data-off]");
  await expect(off).toHaveText("2 001-0015");
  await expect(page.getByRole("slider")).toHaveAttribute("max", "95");
  const all = page.locator("[data-shot], [type=range]");
  const width = (one: Element) => one.getBoundingClientRect().width;
  const [bar = 0, a = 0, b = 1] = await Promise.all(
    [0, 1, 2].map((at) => all.nth(at).evaluate(width)),
  );
  expect(Math.abs(a + b - bar)).toBeLessThanOrEqual(1);
  expect(Math.abs(a / b / (2.5 / 1.5) - 1)).toBeLessThan(0.02);

  // From the film, and from a scene too.
  for (const show of ["Film", "001 Scene 1"]) {
    await page.getByRole("combobox", { name: "Show" }).selectOption(show);
    await blocks(page).last().click();
    await expect(field(page, "Frame")).toHaveValue("60");
    await expect(field(page, "Number")).toHaveValue("001-0020");
  }

  // When everything is off there is no film to see, and still a way back.
  for (const left of [1, 0]) {
    await blocks(page).first().click();
    await field(page, "In the film").click();
    await expect(blocks(page)).toHaveCount(left);
  }
  await expect(off).toHaveCount(3);
  await off.nth(1).click();
  await field(page, "In the film").click();
  await expect(blocks(page)).toHaveText([/2 001-0015/]);
});

test("however many shots are off, each can be chosen and turned on", async ({ page }) => {
  await openTwo(page);
  await blocks(page).last().click();
  for (let count = 3; count <= 26; count++) {
    await does(page, "duplicate").click();
    await expect(blocks(page)).toHaveCount(count);
  }
  const all = await numbers(page);
  const off = page.locator("[data-off]");
  /** Turns these off, counted from 1 among all 26, and then presses every one that is off. */
  const turnOff = async (places: number[]) => {
    for (const place of places) {
      await blocks(page)
        .filter({ hasText: all[place - 1] ?? "" })
        .click();
      await field(page, "In the film").click();
      await expect(off.filter({ hasText: all[place - 1] ?? "" })).toHaveCount(1);
    }
    for (const button of await off.all()) {
      const number = await button.locator("small").textContent();
      await button.click({ timeout: 2000 });
      await expect(field(page, "Number")).toHaveValue(number ?? "");
    }
  };
  await turnOff([5, 6, 8]);
  await turnOff([9, 10]);
  await turnOff([7, ...Array.from({ length: 16 }, (_, at) => at + 11)]);
  await expect(off.locator("small")).toHaveText(all.slice(4));

  await off.first().click();
  await field(page, "In the film").click();
  await expect(blocks(page).locator("small")).toHaveText(all.slice(0, 5));
});

test("only the picture of the shot that changed is drawn again", async ({ page }) => {
  await openTwo(page);
  const small = page.locator("[data-shot] canvas");
  const drawn = async (...times: string[]) => {
    for (const [at, count] of times.entries()) {
      await expect(small.nth(at)).toHaveAttribute("data-drawn", count);
    }
  };
  await drawn("1", "1");
  for (const at of [0, 1]) {
    const colors = await small.nth(at).evaluate((canvas: HTMLCanvasElement) => {
      const points = canvas.getContext("2d")?.getImageData(0, 0, 160, 90).data;
      return new Set(new Uint32Array(points?.buffer ?? new ArrayBuffer())).size;
    });
    expect(colors).toBeGreaterThan(20);
  }
  const list = page.getByRole("tree", { name: "In this scene" });
  await list.getByRole("treeitem", { name: "Camera B" }).click();
  await enter(page, "x", "11");
  await drawn("1", "2");
  await page.getByRole("button", { name: "Undo", exact: true }).click();
  await drawn("1", "3");
  await drag(page, 1, 0);
  await expect.poll(() => numbers(page)).toEqual(["001-0020", "001-0010"]);
  await settled(page);
  await drawn("3", "1");
});

test("ten shots are mixed, and every number stays", async ({ page }, info) => {
  await page.setViewportSize({ width: 1601, height: 1000 });
  await page.getByRole("button", { name: "New: 3D" }).click();
  // Until it is open, what is done goes into the project that is still there.
  await expect(page.getByRole("status").first()).toHaveText("Untitled 1");
  /** What is on screen becomes a shot, right after this one. */
  const addAfter = async (at: number) => {
    await blocks(page).nth(at).click();
    await expect(blocks(page).nth(at)).toHaveAttribute("aria-current", "true");
    await does(page, "add").click();
  };
  for (let count = 1; count < 10; count++) {
    await addAfter(count - 1);
    await expect(blocks(page)).toHaveCount(count + 1);
  }
  const ten = ["0010", "0020", "0030", "0040", "0050", "0060", "0070", "0080", "0090", "0100"];
  expect(await numbers(page)).toEqual(inScene(ten));

  await drag(page, 3, 0);
  const moved = inScene(["0040", ...ten.filter((number) => number !== "0040")]);
  await expect.poll(() => numbers(page)).toEqual(moved);
  await drag(page, 5, 1, () => page.keyboard.press("Escape"));
  await page.mouse.up();
  expect(await numbers(page)).toEqual(moved);

  // One in between, a copy, one out, one off.
  await addAfter(4);
  await expect(field(page, "Number")).toHaveValue("001-0055");
  await blocks(page).nth(1).click();
  await does(page, "duplicate").click();
  await expect(field(page, "Number")).toHaveValue("001-0015");
  await blocks(page).nth(3).click();
  await expect(field(page, "Number")).toHaveValue("001-0020");
  await does(page, "delete").click();
  await expect(blocks(page)).toHaveCount(11);
  await blocks(page).nth(9).click();
  await field(page, "In the film").click();
  await expect(page.locator("[data-off]")).toHaveText("10 001-0090");
  const mixed = ["0040", "0010", "0015", "0030", "0050", "0055", "0060", "0070", "0080", "0100"];
  expect(await numbers(page)).toEqual(inScene(mixed));

  // Two numbers that nobody can have: one that is there and one that was.
  await blocks(page).first().click();
  for (const [taken, why] of [
    ["001-0010", "shot 2"],
    ["001-0020", "before"],
  ] as const) {
    await enter(page, "Number", taken);
    await expect(page.getByRole("alert")).toContainText(why);
    await expect(field(page, "Number")).toHaveValue("001-0040");
  }
  await enter(page, "Name", "Door");
  await expect(blocks(page).first()).toContainText("Door");
  await page.getByRole("button", { name: "Undo only this" }).click();
  await expect(field(page, "Name")).toHaveValue("");
  await field(page, "Note").fill("hold\na little");
  await enter(page, "Scene number", "12");
  await expect(page.getByRole("heading", { name: "In 012" })).toBeVisible();
  await expect(field(page, "Note")).toHaveValue("hold\na little");
  await page.getByRole("combobox", { name: "New numbers" }).selectOption("12A");
  for (const number of ["12", "12A"]) {
    await does(page, "add").click();
    await expect(field(page, "Number")).toHaveValue(number);
  }
  const [first, ...others] = inScene(mixed);
  expect(await numbers(page)).toEqual([first, "12", "12A", ...others]);
  await expect(page.locator("[data-shot] canvas:not([data-drawn='0'])")).toHaveCount(12);
  await page.screenshot({ path: info.outputPath("ten.png") });
});
