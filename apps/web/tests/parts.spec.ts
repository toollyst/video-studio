import { readFileSync } from "node:fs";
import { gzipSync } from "node:zlib";
import { expect, type Locator, type Page, type Route, test } from "@playwright/test";
import { listen, made, on, start, wears } from "./film.ts";

test.setTimeout(120_000);

const SECOND = 705_600_000;
const BRICKS = "tests/pictures/bricks-color.png";
const WOOD = "tests/pictures/wood-color.png";
const PART = "**/media_bg-*.wasm";
const LATE = "Getting the part that reads pictures and writes videos…";
const FAILED = "the part that reads pictures and writes videos could not be fetched: ";

test.describe("what comes first", () => {
  // Somebody who was never here before.
  test.use({ storageState: { cookies: [], origins: [] } });
  listen();

  test("nobody gets more than is allowed before the first picture", async ({ page }) => {
    const { limit, files } = JSON.parse(readFileSync("target/sizes/first.json", "utf8"));
    const got = new Map<string, Promise<number>>();
    page.on("response", (answer) => {
      const name = new URL(answer.url()).pathname.split("/").at(-1) || "index.html";
      if (!answer.url().startsWith("http")) return;
      got.set(
        name,
        answer.body().then((all) => gzipSync(all, { level: 9 }).length),
      );
    });
    await page.goto("/");
    await expect(page.getByRole("status").first()).toHaveText("First film");
    await expect(page.getByRole("button", { name: "Stop", exact: true })).toBeVisible();
    const frame = page.getByLabel("Frame", { exact: true });
    await expect.poll(async () => +(await frame.inputValue())).toBeGreaterThan(0);
    expect([...got.keys()].filter((name) => /^(kino_bg|worker|index)-.*(wasm|js)$/.test(name)))
      // The engine, the page, and the worker in which the engine is.
      .toHaveLength(3);
    expect(files).toEqual(expect.arrayContaining([...got.keys()]));
    const all = (await Promise.all(got.values())).reduce((sum, one) => sum + one, 0);
    expect(all).toBeLessThanOrEqual(limit * 1000);
  });
});

test.describe("what comes when it is needed", () => {
  // The browser itself says it when a file does not come.
  listen(/Failed to load resource/);
  const field = (page: Page, name: string) => page.getByLabel(name, { exact: true });
  const late = (page: Page) => page.locator("output").filter({ hasText: LATE });
  const alert = (page: Page) =>
    page.getByRole("alert").filter({ has: page.locator('[data-do="part.fetch"]') });
  /** The small pictures of the shots, as text. */
  const strip = (page: Page) =>
    page
      .locator("[data-shot] canvas")
      .evaluateAll((all) => all.map((one) => (one as HTMLCanvasElement).toDataURL()));
  /** Whoever says that it did not come. */
  const complaints = (page: Page) => page.getByText(FAILED.trim());

  /** How much of the picture has the color of bricks. Nothing else in this film has it. */
  async function bricks(page: Page) {
    // Without what lies over it. Some machines draw letters with colored edges.
    const style = "* { visibility: hidden } [data-panel=view] canvas { visibility: visible }";
    const canvas = page.locator("[data-panel=view] canvas");
    const png = (await canvas.screenshot({ style })).toString("base64");
    return page.evaluate(async (png) => {
      const blob = await (await fetch(`data:image/png;base64,${png}`)).blob();
      const image = await createImageBitmap(blob);
      const { width, height } = image;
      const context = new OffscreenCanvas(width, height).getContext("2d");
      context?.drawImage(image, 0, 0);
      const { data } = context?.getImageData(0, 0, width, height) ?? { data: [] };
      let count = 0;
      for (let i = 0; i < data.length; i += 4)
        if ((data[i] ?? 0) > 40 + (data[i + 2] ?? 0)) count++;
      return count / width / height;
    }, png);
  }

  /** Goes to where a tenth of the picture is the box. */
  async function toBox(page: Page) {
    await field(page, "Frame").fill("27");
    await field(page, "Frame").press("Enter");
  }

  async function select(page: Page) {
    await page.getByRole("button", { name: "Box (prop)", exact: true }).click();
    await toBox(page);
  }

  /** Presses what asks for a file, and gives it one. */
  async function choose(page: Page, press: Locator, file: string) {
    const chooser = page.waitForEvent("filechooser");
    await press.click();
    await (await chooser).setFiles(file);
  }

  const add = (page: Page, value: string, file: string) =>
    choose(page, page.getByLabel(`Picture for ${value}`).first(), file);

  async function rename(page: Page, to: string) {
    await field(page, "Name").fill(to);
    await field(page, "Name").press("Enter");
    await expect(page.getByRole("button", { name: `${to} (prop)`, exact: true })).toBeVisible();
  }

  /** Counts how often the part is asked for. */
  function count(page: Page) {
    const asked: string[] = [];
    page.on("request", (one) => one.url().includes("media_bg") && asked.push(one.url()));
    return asked;
  }

  /** Nobody gets it before `go`. */
  async function hold(page: Page) {
    const held: Route[] = [];
    await page.route(PART, (route) => void held.push(route));
    const go = async () => {
      await page.unroute(PART);
      await Promise.all(held.map((route) => route.continue()));
    };
    return { held, go };
  }

  test("it comes once, with the first picture, and stays without a connection", async ({
    page,
    context,
  }, info) => {
    const asked = count(page);
    await start(page, info, SECOND, SECOND);
    await select(page);
    await rename(page, "Crate");
    await page.getByRole("button", { name: "Play", exact: true }).click();
    await page.getByRole("button", { name: "Stop", exact: true }).click();
    await toBox(page);
    await page.waitForTimeout(500);
    expect(asked).toEqual([]);

    expect(await bricks(page)).toBe(0);
    await add(page, "base_color", BRICKS);
    await expect(page.getByText("bricks-color.png 256 × 256")).toBeVisible();
    await expect.poll(() => bricks(page)).toBeGreaterThan(0.05);
    expect(asked).toHaveLength(1);

    await context.setOffline(true);
    await add(page, "specular_roughness", "tests/pictures/small/lossless.webp");
    await expect(page.getByText(/lossless\.webp \d+ × \d+/)).toBeVisible();
    await expect(page.getByText("Preparing")).toHaveCount(0);
    await on(page).make.click();
    await made(info, "Two shots.mp4", "offline.mp4");
    await expect(on(page).says).toHaveText("48 frames, 2.000 s, H.264");
    expect(asked).toHaveLength(1);
    await context.setOffline(false);
  });

  test("while it is on its way everything else goes on", async ({ page }, info) => {
    await start(page, info, SECOND, SECOND);
    await select(page);
    const { held, go } = await hold(page);
    await expect(late(page)).toHaveCount(0);
    await add(page, "base_color", BRICKS);
    await expect(late(page)).toBeVisible();
    await rename(page, "Crate");
    await expect(late(page)).toBeVisible();
    await page.screenshot({ path: info.outputPath("getting.png") });
    expect(held).toHaveLength(1);
    expect(await bricks(page)).toBe(0);
    await go();
    await expect(late(page)).toHaveCount(0);
    await expect(page.getByText("bricks-color.png 256 × 256")).toBeVisible();
    await expect.poll(() => bricks(page)).toBeGreaterThan(0.05);
  });

  test("a film that waits for it can be cancelled and holds up no other", async ({
    page,
  }, info) => {
    await start(page, info, SECOND, SECOND);
    const { held, go } = await hold(page);
    const { make, pictures, jobs, stop } = on(page);
    await make.click();
    await expect.poll(() => held.length).toBe(1);
    await expect(late(page)).toBeVisible();
    await stop.click();
    await expect(jobs).toHaveCount(0);
    await pictures.click();
    await made(info, "Two shots-pictures.zip", "pictures.zip");
    await expect(late(page)).toBeVisible();
    await go();
    await expect(late(page)).toHaveCount(0);
    await make.click();
    await made(info, "Two shots.mp4", "later.mp4");
  });

  test("one that does not come is told, and what waits for it can go on later", async ({
    page,
  }, info) => {
    await start(page, info, SECOND, SECOND);
    // A project that has a picture already.
    const folder = info.outputPath("project");
    wears(folder, "en_01kdvdna05e008000000000005", "bricks.png", readFileSync(BRICKS));
    page.on("dialog", (dialog) => dialog.accept());
    await page.route(PART, (route) => route.fulfill({ status: 404 }));
    await page.getByLabel("Open a project folder").setInputFiles(folder);
    await expect(alert(page)).toContainText(`${FAILED}it is not there any more, reload the page`);
    await expect(page.getByText(`bricks.png: ${FAILED}`)).toBeVisible();
    await select(page);
    const drawn = page.locator('[data-shot] canvas:not([data-drawn="0"])');
    await expect(drawn).toHaveCount(2);
    expect(await bricks(page)).toBe(0);
    const squares = await strip(page);
    await rename(page, "Crate");
    await page.screenshot({ path: info.outputPath("failed.png") });

    // Without a connection it is not better, and a film says the same.
    await page.unroute(PART);
    await page.route(PART, (route) => route.abort());
    await page.getByRole("button", { name: "Try again" }).click();
    await expect(alert(page)).toContainText("Failed to fetch");
    // The page itself says it once.
    const below = page.locator("main > [role=alert]");
    await expect(below).toHaveCount(0);
    const { make, jobs } = on(page);
    await make.click();
    const retry = page.getByRole("button", { name: "Retry", exact: true });
    await expect(jobs.filter({ has: retry })).toContainText(FAILED);
    const values = page.getByRole("region", { name: "Values" }).getByRole("alert");
    const before = await values.count();
    await add(page, "specular_roughness", BRICKS);
    await expect(values).toHaveCount(before + 1);
    await expect(values.last()).toContainText(FAILED);
    // So it is when a picture is added by the name of the command, in the finder or in the list.
    await page.keyboard.press("ControlOrMeta+k");
    const finder = page.getByRole("dialog", { name: "Find something to do" });
    await finder.locator("input").first().fill("Add a picture");
    await choose(page, finder.locator('[role=option][data-do="picture.add"]'), BRICKS);
    await expect(finder).toHaveCount(0);
    const list = page.locator('[data-do="all.show"]');
    await list.click();
    await page.getByLabel("Command", { exact: true }).selectOption("picture.add");
    await choose(page, page.getByRole("button", { name: "Do", exact: true }), BRICKS);
    await expect(page.getByLabel("Answer")).toContainText(FAILED);
    await expect(below).toHaveCount(0);
    await page.screenshot({ path: info.outputPath("by-name.png") });
    await list.click();

    await page.unroute(PART);
    await page.getByRole("button", { name: "Try again" }).click();
    await expect(alert(page)).toHaveCount(0);
    await expect(page.getByText("bricks.png 256 × 256")).toBeVisible();
    await expect.poll(() => bricks(page)).toBeGreaterThan(0.05);
    await expect(page.getByRole("button", { name: "Crate (prop)", exact: true })).toBeVisible();
    const both = async () => (await strip(page)).filter((one, at) => one !== squares[at]).length;
    await expect.poll(both).toBe(2);
    const small = await strip(page);
    // Only the film still waits for somebody.
    await list.click();
    await expect(page.getByLabel("Answer")).toBeEmpty();
    await expect(below).toHaveCount(0);
    await expect(complaints(page)).toHaveCount(1);
    await expect(jobs.filter({ has: retry })).toContainText(FAILED);
    await page.screenshot({ path: info.outputPath("again.png") });
    await retry.click();
    await made(info, "Two shots.mp4", "later.mp4");
    await expect(complaints(page)).toHaveCount(0);

    // Whoever opens it now sees the same.
    await page.reload();
    await expect(drawn).toHaveCount(2);
    await expect.poll(() => strip(page)).toEqual(small);
  });

  test("it also comes for a picture that had no turn yet when it did not", async ({
    page,
  }, info) => {
    await start(page, info, 10 * SECOND, 10 * SECOND);
    const folder = info.outputPath("project");
    wears(folder, "en_01kdvdna05e008000000000005", "bricks.png", readFileSync(BRICKS));
    wears(folder, "en_01kdvdna04e008000000000004", "wood.png", readFileSync(WOOD));
    page.on("dialog", (dialog) => dialog.accept());
    const held: Route[] = [];
    await page.route(PART, (route) => void held.push(route));
    await page.getByLabel("Open a project folder").setInputFiles(folder);
    await expect.poll(() => held.length).toBe(1);
    // Nobody else has a turn while a film plays.
    await page.getByRole("button", { name: "Play", exact: true }).click();
    await held[0]?.abort();
    await expect(alert(page)).toBeVisible();
    await page.unroute(PART);
    await page.getByRole("button", { name: "Try again" }).click();
    await expect(alert(page)).toHaveCount(0);
    await page.getByRole("button", { name: "Stop", exact: true }).click();
    await expect(page.getByText("Preparing")).toHaveCount(0);
    await page.screenshot({ path: info.outputPath("both.png") });
    await expect(complaints(page)).toHaveCount(0);
  });
});
