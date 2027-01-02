import { expect, type Page, test } from "@playwright/test";
import { howMany, listen } from "./help/film.ts";
import { call } from "./help/kept.ts";

listen();

const FILM = "fi_01kdvdna01e008000000000001";
const SCENE = "sc_01kdvdna02e008000000000002";
const FRAME = 29_400_000;
const button = (page: Page, name: string) => page.getByRole("button", { name, exact: true });
const press = (page: Page, name: string) => button(page, name).click();
const source = (page: Page) => page.locator("[data-source]");
const history = (page: Page) => page.getByRole("list", { name: "History" }).getByRole("listitem");

async function show(page: Page, name: string | RegExp) {
  const list = page.getByRole("combobox", { name: "Show", exact: true });
  const option = list.locator("option", { hasText: name });
  await list.selectOption(await option.getAttribute("value"));
}
/** Goes to a frame of what is on screen, a scene or a film. */
async function goTo(page: Page, n: number) {
  const field = page.getByLabel("Timecode", { exact: true });
  await field.fill(`${n}f`);
  await field.press("Enter");
  const two = (x: number) => `${x}`.padStart(2, "0");
  await expect(field).toHaveValue(`00:00:${two(Math.floor(n / 24))}:${two(n % 24)}`);
  await field.blur();
}
/** Chooses these frames of a scene, without the last one. */
async function part(page: Page, name: string | RegExp, from: number, to: number) {
  await show(page, name);
  await goTo(page, from);
  await page.keyboard.press("i");
  await goTo(page, to);
  await page.keyboard.press("o");
  const many = to - from === 1 ? "1 frame" : `${to - from} frames`;
  await expect(source(page)).toContainText(` · ${many}`);
}
type Shot = { shot: string; first: number; frames: number };
async function shots(page: Page): Promise<Shot[]> {
  return JSON.parse(await call(page, "film.frames", { film: FILM })).shots;
}
const long = async (page: Page) => (await shots(page)).map(({ frames }) => frames);
/** The scene and the moment of it, in frames, in the first and the last picture of every shot. */
async function pictures(page: Page) {
  const all: [scene: string, first: number, last: number][] = [];
  for (const { first, frames } of await shots(page)) {
    const at = async (n: number) =>
      JSON.parse(await call(page, "film.at", { film: FILM, T: n * FRAME }));
    const [a, b] = [await at(first), await at(first + frames - 1)];
    all.push([a.scene, Math.round(a.t / FRAME), Math.round(b.t / FRAME)]);
  }
  return all;
}

test.beforeEach(async ({ page }) => {
  await page.goto("/");
  await expect(page.getByLabel("Open a project folder")).toBeEnabled();
  await page.getByLabel("Open a project folder").setInputFiles("tests/projects/two-shots");
  await expect(page.locator('[data-now-shot^="sh_"]')).toBeVisible();
});

test("parts of three scenes are put one after another", async ({ page }) => {
  test.setTimeout(200_000);
  const [TWO, THREE] = ["sc_01kdvdna02e0080000000000a2", "sc_01kdvdna02e0080000000000a3"];
  for (const [at, id] of [TWO, THREE].entries()) {
    const newLocation = `lo_01kdvdna02e0080000000000b${at}`;
    await call(page, "scene.create", { id, name: `Part ${at + 2}`, newLocation });
  }
  const was = await pictures(page);
  const wanted: typeof was = [];
  const scenes = [
    [/^001/, SCENE],
    [/Part 2/, TWO],
    [/Part 3/, THREE],
  ] as const;
  for (let n = 0; n < 10; n++) {
    const [name, id] = scenes[n % 3] ?? scenes[0];
    const [from, frames] = [n * 7, 5 + n];
    await part(page, name, from, from + frames);
    await page.keyboard.press("e");
    wanted.push([id, from, from + frames - 1]);
    await expect(page.locator("main .blocks > [data-shot]")).toHaveCount(was.length + n + 1);
  }
  expect(await pictures(page)).toEqual([...was, ...wanted]);
});

test("a part comes in between, over what is there, or into a shot", async ({ page }) => {
  await goTo(page, 10);
  // Where the film is stays, and the scene begins at what the film showed of it.
  await part(page, /^001/, 30, 42);
  const into = page.locator("[data-into]");
  await expect(into).toContainText("into the film at 00:00:00:10");
  await press(page, "Insert");
  await expect(into).toContainText("into the film at 00:00:00:22");
  await expect.poll(() => long(page)).toEqual([10, 12, 50, 36]);
  const all = await pictures(page);
  expect(all[1]).toEqual([SCENE, 30, 41]);

  // The next one comes right behind it.
  await page.keyboard.press("w");
  await expect.poll(() => long(page)).toEqual([10, 12, 12, 50, 36]);
  await press(page, "Undo");
  await press(page, "Undo");
  await expect.poll(() => long(page)).toEqual([60, 36]);

  // Over the film, as soon as somebody works there. Otherwise D is about what is chosen.
  await show(page, "Film");
  await goTo(page, 54);
  await page.getByRole("heading").first().click();
  const before = await howMany(history(page));
  await page.keyboard.press("d");
  await page.waitForTimeout(300);
  expect(await howMany(history(page))).toBe(before);
  await page.locator("[data-now-shot]").click();
  await page.keyboard.press("d");
  await expect.poll(() => long(page)).toEqual([54, 12, 30]);
  await expect(page.getByLabel("Frame", { exact: true })).toHaveValue("66");
  await press(page, "Undo");
  await expect.poll(() => long(page)).toEqual([60, 36]);

  // Into the shot that is chosen: it stays as long as it is.
  await page.locator("main .blocks > [data-shot]").nth(1).click();
  await page.keyboard.press("Shift+R");
  const asks = page.getByRole("alertdialog", { name: "The parts are not as long" });
  await expect(asks).toContainText("The scene has 12 frames and the film 36 frames");
  expect(await long(page)).toEqual([60, 36]);
  await press(page, "Change the speed");
  await expect(asks).toHaveCount(0);
  await expect.poll(async () => (await pictures(page))[1]).toEqual([SCENE, 30, 42]);
  expect(await long(page)).toEqual([60, 36]);
});

test("three ends are enough, and with four somebody says what counts", async ({ page }) => {
  await goTo(page, 20);
  await page.keyboard.press("i");
  await goTo(page, 39);
  await page.keyboard.press("o");
  await show(page, /^001/);
  await goTo(page, 5);
  // Where it begins in the scene, and a part of the film.
  await page.keyboard.press("i");
  await expect(source(page)).toContainText("from 0.21 s");
  await press(page, "Overwrite");
  await expect.poll(() => long(page)).toEqual([20, 20, 20, 36]);
  expect((await pictures(page))[1]).toEqual([SCENE, 5, 24]);
  // That part is not chosen any more, and now nobody knows how long it is.
  await press(page, "Overwrite");
  await expect(page.getByRole("main").getByRole("alert")).toContainText("Choose where it ends");
  await press(page, "Undo");

  await show(page, "Film");
  await goTo(page, 20);
  await page.keyboard.press("i");
  await goTo(page, 39);
  await page.keyboard.press("o");
  await part(page, /^001/, 5, 15);
  for (const [fit, now] of [
    ["As long as in the scene", [20, 10, 30, 36]],
    ["As long as in the film", [20, 20, 20, 36]],
    ["Change the speed", [20, 20, 20, 36]],
  ] as const) {
    await press(page, "Overwrite");
    await press(page, fit);
    await expect.poll(() => long(page)).toEqual(now);
    if (fit === "Change the speed") break;
    await press(page, "Undo");
    await expect.poll(() => long(page)).toEqual([60, 36]);
    await show(page, "Film");
    await goTo(page, 20);
    await page.keyboard.press("i");
    await goTo(page, 39);
    await page.keyboard.press("o");
    await show(page, /^001/);
  }

  // Another project has other scenes, also when they have the same ids.
  await page.getByLabel("Open a project folder").setInputFiles("tests/projects/two-shots");
  await expect.poll(() => long(page)).toEqual([60, 36]);
  await show(page, /^001/);
  await expect(source(page)).toContainText("from what is seen on");
});
