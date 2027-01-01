import { execFileSync } from "node:child_process";
import { readdirSync, readFileSync } from "node:fs";
import { join } from "node:path";
import { gzipSync } from "node:zlib";
import { expect, type Locator, type Page, type Route, test } from "@playwright/test";
import { colors, listen, made, on, start, wears } from "./help/film.ts";

test.setTimeout(120_000);

const SECOND = 705_600_000;
const BRICKS = "tests/pictures/bricks-color.png";
const WOOD = "tests/pictures/wood-color.png";
const PART = "**/media_bg-*.wasm";
const PANELS = "**/later-*.js";
const LATE = "Getting the part that reads pictures and writes videos…";
const FAILED = "the part that reads pictures and writes videos could not be fetched: ";

test.describe("what comes first", () => {
  // Somebody who was never here before.
  test.use({ storageState: { cookies: [], origins: [] } });
  listen();

  test("nobody gets more than is allowed before the first picture", async ({ page }) => {
    const { limit, files } = JSON.parse(readFileSync("target/sizes/first.json", "utf8"));
    const got = new Map<string, Promise<number>>();
    await page.addInitScript(() => {
      // When each view shows its first picture.
      const seen = new MutationObserver(() => performance.mark("picture"));
      seen.observe(document, { subtree: true, attributeFilter: ["data-stamp"] });
      // The film begins half a second after that, so that what does not wait for it is seen.
      const { postMessage } = Worker.prototype;
      let waits: (() => void)[] | undefined;
      Worker.prototype.postMessage = function (this: Worker, ...what: unknown[]) {
        const go = () => Reflect.apply(postMessage, this, what);
        // The answers come in the order of the questions.
        if (waits) return void waits.push(go);
        if (!JSON.stringify(what[0])?.includes("play.toggle")) return go();
        waits = [go];
        const play = () => {
          performance.mark("plays");
          for (const go of waits ?? []) go();
          waits = undefined;
        };
        const look = () => {
          const isSeen = performance.getEntriesByName("picture").length > 0;
          setTimeout(isSeen ? play : look, isSeen ? 500 : 20);
        };
        look();
      };
    });
    page.on("response", (answer) => {
      const name = new URL(answer.url()).pathname.split("/").at(-1) || "index.html";
      // What is heard while the film plays is mixed by the part that comes after its first picture.
      const isLater = name.startsWith("later-") || name.startsWith("media_bg-");
      if (!answer.url().startsWith("http") || isLater) return;
      got.set(
        name,
        answer.body().then((all) => gzipSync(all, { level: 9 }).length),
      );
    });
    await page.goto("/");
    await expect(page.getByRole("status").first()).toHaveText("First light");
    await expect(page.getByRole("button", { name: "Stop", exact: true })).toBeVisible();
    const frame = page.getByLabel("Frame", { exact: true });
    await expect.poll(async () => +(await frame.inputValue())).toBeGreaterThan(0);
    expect([...got.keys()].filter((name) => /^(kino_bg|worker|index)-.*(wasm|js)$/.test(name)))
      // The engine, the page, and the worker in which the engine is.
      .toHaveLength(3);
    expect(files).toEqual(expect.arrayContaining([...got.keys()]));
    const all = (await Promise.all(got.values())).reduce((sum, one) => sum + one, 0);
    expect(all).toBeLessThanOrEqual(limit * 1000);
    // Nor does the rest come in between, but right after that.
    const others = () =>
      page.evaluate(() => {
        const all = performance.getEntriesByType("resource");
        const later = all.filter(({ name }) => /\/(later|media_bg)-/.test(name));
        return later.map(({ startTime }) => startTime);
      });
    await expect.poll(others).toHaveLength(2);
    const plays = await page.evaluate(() => performance.getEntriesByName("plays")[0]?.startTime);
    expect(Math.min(...(await others()))).toBeGreaterThan(plays ?? Number.POSITIVE_INFINITY);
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

  /** How much of the picture has the color of bricks, which is more red than the line around them. */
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
      for (let i = 0; i < data.length; i += 4) {
        const [r = 0, g = 0, b = 0] = data.slice(i, i + 3);
        if (r > 40 + b && g - b < 0.4 * (r - b)) count++;
      }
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
  function count(page: Page, part = "media_bg") {
    const asked: string[] = [];
    page.on("request", (one) => one.url().includes(part) && asked.push(one.url()));
    return asked;
  }

  /** Nobody gets it before `go`. */
  async function hold(page: Page, part = PART) {
    const held: Route[] = [];
    await page.route(part, (route) => void held.push(route));
    const go = async (how = (route: Route) => route.continue()) => {
      await Promise.all(held.map(how));
      await page.unroute(part);
    };
    return { held, go };
  }

  const finder = (page: Page) => page.getByRole("dialog", { name: "Find something to do" });
  const find = (page: Page) => page.locator('[data-panel=top] [data-do="find.open"]');
  const coming = (page: Page) => page.getByText("Getting this part…");
  /** Opens the film with two shots, and waits for nothing but its shots. */
  async function open(page: Page) {
    await page.goto("/");
    const choose = page.getByLabel("Open a project folder");
    await expect(choose).toBeEnabled();
    await choose.setInputFiles("tests/projects/two-shots");
    await expect(page.locator("[data-shot]")).toHaveCount(2);
  }

  test("the other panels come before anybody can open one, and stay without a connection", async ({
    page,
    context,
  }) => {
    const asked = count(page, "/later-");
    await open(page);
    await expect(page.locator("canvas[data-view=main][data-stamp]")).toBeVisible();
    await page.waitForTimeout(1000);
    await page.evaluate(() => {
      const look = () => {
        if (document.body.textContent.includes("Getting this part…")) document.title = "late";
      };
      const all = { subtree: true, childList: true, characterData: true };
      new MutationObserver(look).observe(document.body, all);
      look();
    });
    const once = { timeout: 1000 };
    const lookAt = async () => {
      await find(page).click();
      await expect(finder(page).getByRole("option").first()).toBeVisible(once);
      await page.keyboard.press("Escape");
      await page.locator('[data-do="all.show"]').click();
      await expect(page.getByLabel("Arguments")).toBeVisible(once);
      await page.locator('[data-do="all.show"]').click();
      await page.getByRole("button", { name: "Box (prop)", exact: true }).click();
      await expect(field(page, "Name")).toHaveValue("Box", once);
    };
    await lookAt();
    await context.setOffline(true);
    await lookAt();
    for (const name of ["jobs.show", "project.list", "export.open"]) {
      const button = page.locator(`[data-do="${name}"]`);
      await button.click();
      await expect(button).toHaveAttribute("aria-expanded", "true");
    }
    await find(page).hover();
    await page.keyboard.press("F1");
    await expect(page.locator("[data-panel=help]")).toContainText("Find");
    const places = { "[data-room=shoot]": "cameras", "[data-room=color]": "grade" };
    for (const [room, panel] of Object.entries(places)) {
      await page.locator(room).click();
      await expect(page.locator(`[data-panel=${panel}]`)).toBeVisible();
    }
    expect(await page.title()).not.toBe("late");
    expect(asked).toHaveLength(1);
    await context.setOffline(false);
  });

  test("without the part for files the browser writes the same pictures", async ({
    page,
  }, info) => {
    await page.route(PART, (route) => route.abort());
    await start(page, info, 0, 3 * 29_400_000);
    await on(page).make.click();
    await expect(on(page).alert).toContainText("could not be fetched");
    await on(page).alert.getByText("Download the pictures").click();
    const plain = await made(info, "Two shots-pictures.zip", "plain.zip");
    await page.unroute(PART);
    await on(page).pictures.click();
    const ours = await made(info, "Two shots-pictures.zip", "ours.zip");
    const [folder, other] = [plain, ours].map((zip) => {
      const folder = zip.replace(/\.zip$/, "");
      execFileSync("unzip", ["-q", zip, "-d", folder]);
      return folder;
    }) as [string, string];
    const all = readdirSync(folder);
    expect(all).toHaveLength(3);
    for (const name of all) expect(colors(join(folder, name))).toEqual(colors(join(other, name)));
  });

  test("panels that do not come are told, and come when somebody tries again", async ({
    page,
  }, info) => {
    const asked = count(page, "/later-");
    const { held, go } = await hold(page, PANELS);
    await open(page);
    await find(page).click();
    await expect.poll(() => held.length).toBe(1);
    await go((route) => route.abort());
    await expect(alert(page)).toContainText("the rest of the panels could not be fetched: ");
    await expect(alert(page)).toContainText("save and reload the page");
    await expect(coming(page)).toHaveCount(0);
    await page.screenshot({ path: info.outputPath("no-panels.png") });
    await page.getByRole("button", { name: "Play", exact: true }).click();
    await expect(field(page, "Frame")).not.toHaveValue("0");
    await page.getByRole("button", { name: "Stop", exact: true }).click();
    await page.getByRole("button", { name: "Cut here", exact: true }).click();
    await expect(page.locator("[data-shot]")).toHaveCount(3);
    await page.getByRole("button", { name: "Undo", exact: true }).click();
    await expect(page.locator("[data-shot]")).toHaveCount(2);
    await expect(finder(page)).toHaveCount(0);

    await page.getByRole("button", { name: "Try again" }).click();
    await expect(alert(page)).toHaveCount(0);
    await find(page).click();
    await expect(finder(page)).toBeVisible();
    expect(asked).toHaveLength(2);
  });

  test("panels that a newer version of the page took away say so", async ({ page }) => {
    const { held, go } = await hold(page, PANELS);
    await open(page);
    await expect.poll(() => held.length).toBe(1);
    await page.route("/", async (route) => {
      const response = await route.fetch();
      const body = (await response.text()).replaceAll("/index-", "/index-new-");
      await route.fulfill({ response, body });
    });
    await go((route) => route.fulfill({ status: 404 }));
    await expect(alert(page)).toContainText("There is a newer version of this page; if it still");
    await expect(page.locator("[data-shot]")).toHaveCount(2);
  });

  test("nothing else waits for the panels, and what does is done once", async ({ page }, info) => {
    const { held, go } = await hold(page, PANELS);
    await open(page);
    await expect.poll(() => held.length).toBe(1);
    await expect(find(page)).toHaveAttribute("title", /^.+ · Ctrl\+K$/);
    await page.getByRole("button", { name: "Play", exact: true }).click();
    await expect(field(page, "Frame")).not.toHaveValue("0");
    await page.getByRole("button", { name: "Stop", exact: true }).click();
    await page.getByRole("button", { name: "Cut here", exact: true }).click();
    await expect(page.locator("[data-shot]")).toHaveCount(3);
    await page.keyboard.press("ControlOrMeta+z");
    await expect(page.locator("[data-shot]")).toHaveCount(2);
    for (const _ of [1, 2]) await find(page).click();
    await expect(coming(page).first()).toBeVisible();
    await expect(finder(page)).toHaveCount(0);
    await page.screenshot({ path: info.outputPath("panels-coming.png") });
    await go();
    await expect(finder(page)).toBeVisible();
    // What was done before that is known too.
    await expect(finder(page).getByRole("option").first()).toHaveAttribute(
      "data-do",
      "history.undo",
    );
    await expect(coming(page)).toHaveCount(0);
    await expect(find(page)).toHaveAttribute("title", /^.+ · Ctrl\+K\n.+$/);
    expect(held).toHaveLength(1);
  });

  for (const how of ["on their way", "not to be had"]) {
    test(`a key cuts where it is pressed, also while the panels are ${how}`, async ({ page }) => {
      const { held, go } = await hold(page, PANELS);
      await open(page);
      await expect.poll(() => held.length).toBe(1);
      if (how === "not to be had") {
        await held.pop()?.abort();
        await expect(alert(page)).toBeVisible();
      }
      const shots = page.locator("[data-shot]");
      const frame = field(page, "Frame");
      const at = async () => +(await frame.inputValue());
      /** The frames at which one shot ends and another begins. */
      const cuts = async () => {
        const all = (await shots.allInnerTexts()).map((text) => / · (\d+) f$/.exec(text)?.[1]);
        let end = 0;
        return all.slice(0, -1).map((frames) => {
          end += Number(frames);
          return end;
        });
      };
      const [between = 0] = await cuts();
      await page.getByRole("button", { name: "Play", exact: true }).click();
      const pressed: [number, number][] = [];
      for (const key of ["2", "1"]) {
        const count = await shots.count();
        const from = (pressed.at(-1)?.[1] ?? 0) + 6;
        await expect.poll(at, { intervals: [10] }).toBeGreaterThan(from);
        const before = await at();
        await page.keyboard.press(key);
        // While it still plays, not when it stops or when the panels are here.
        await expect(shots).toHaveCount(count + 1);
        await expect(page.getByRole("button", { name: "Stop", exact: true })).toBeVisible();
        pressed.push([before, await at()]);
      }
      const both = (await cuts()).filter((cut) => cut !== between);
      expect(both).toHaveLength(2);
      for (const [n, [before, after]] of pressed.entries()) {
        expect(both[n]).toBeGreaterThanOrEqual(before);
        expect(both[n]).toBeLessThanOrEqual(after);
      }
      await expect(coming(page).first()).toBeVisible({ visible: how === "on their way" });
      if (how === "not to be had") await page.getByRole("button", { name: "Try again" }).click();
      await go();
      await expect(find(page)).toHaveAttribute("title", /\n/);
      await expect(coming(page)).toHaveCount(0);
      expect((await cuts()).filter((cut) => cut !== between)).toEqual(both);
    });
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
    // Short, so that all of it is made before nobody waits for the part any more.
    await start(page, info, SECOND / 4, SECOND / 4);
    const { held, go } = await hold(page);
    const { make, pictures, jobs, stop } = on(page);
    await make.click();
    await expect.poll(() => held.length).toBe(1);
    await expect(late(page)).toBeVisible();
    await stop.click();
    await expect(jobs).toHaveCount(0);
    // What writes a picture comes with it too.
    await pictures.click();
    await expect(late(page)).toBeVisible();
    await go();
    await made(info, "Two shots-pictures.zip", "pictures.zip");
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

  test("pictures that only lack a photo because of that are not given out", async ({
    page,
  }, info) => {
    await start(page, info, 58_800_000, 58_800_000);
    const folder = info.outputPath("project");
    wears(folder, "en_01kdvdna05e008000000000005", "bricks.png", readFileSync(BRICKS));
    page.on("dialog", (dialog) => dialog.accept());
    await page.route(PART, (route) => route.abort());
    await page.getByLabel("Open a project folder").setInputFiles(folder);
    await expect(alert(page)).toContainText(FAILED);
    let files = 0;
    page.on("download", () => files++);
    const asked = count(page);
    const { pictures, jobs } = on(page);
    await pictures.click();
    const retry = page.getByRole("button", { name: "Retry", exact: true });
    await expect(jobs.filter({ has: retry })).toContainText(`bricks.png: ${FAILED}`);
    // It was asked for once more.
    expect(asked).toHaveLength(1);
    expect(files).toBe(0);
    await page.unroute(PART);
    await retry.click();
    await made(info, "Two shots-pictures.zip", "whole.zip");
    await expect(jobs.filter({ hasText: "4 frames, 0.167 s" })).toHaveCount(1);
    await expect(page.getByText("Not shown")).toHaveCount(0);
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
