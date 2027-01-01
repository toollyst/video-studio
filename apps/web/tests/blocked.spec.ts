import { execFileSync } from "node:child_process";
import { cpSync, mkdirSync, readFileSync, writeFileSync } from "node:fs";
import { join } from "node:path";
import { test as base, chromium, expect } from "@playwright/test";
import { again } from "./help/again.ts";
import { pathOf, wears } from "./help/film.ts";

const BRICKS = "tests/pictures/bricks-color.png";

/** A browser in which somebody forbade all pages to keep anything. */
const test = base.extend({
  context: async ({ launchOptions, channel, baseURL }, use, info) => {
    const folder = info.outputPath("browser");
    mkdirSync(join(folder, "Default"), { recursive: true });
    const blocked = { profile: { default_content_setting_values: { cookies: 2 } } };
    writeFileSync(join(folder, "Default/Preferences"), JSON.stringify(blocked));
    const how = { ...launchOptions, ...(channel && { channel }), ...(baseURL && { baseURL }) };
    const context = await chromium.launchPersistentContext(folder, how);
    await use(context);
    await context.close();
  },
});

test("where a page may keep nothing, a film can still be made and taken home", async ({
  page,
}, info) => {
  const errors: string[] = [];
  page.on("pageerror", (error) => errors.push(error.message));
  await page.goto("/");
  const main = page.locator("main");
  await expect(main).toHaveAttribute("data-state", "ready");
  await page.locator('[data-do="project.new"]').first().click();
  await expect(page.getByRole("status").first()).toHaveText("Untitled 1");
  await expect(page.locator("[data-saved]")).toHaveText(
    /^Not saved: this browser does not let this page keep anything \(.*denied.*\)\.$/,
  );
  const more = page.locator("[data-notice=none]");
  await expect(more).toContainText("Use Download the project now and then");
  await expect(more).toContainText("Or open an empty folder to save in.");

  const floor = page.locator('[aria-label="Entities"] [aria-pressed]').first();
  await floor.click();
  const name = page.getByRole("group", { name: "Chosen" }).getByLabel("Name");
  await name.fill("Mine");
  await name.press("Enter");
  await expect(floor).toHaveText("Mine (background)");
  await page.screenshot({ path: info.outputPath("blocked.png") });

  const choosing = page.waitForEvent("filechooser");
  await page.getByLabel("Picture for base_color").first().click();
  await (await choosing).setFiles(BRICKS);
  const picture = page.getByText("bricks-color.png 256 × 256");
  await expect(picture).toBeVisible();

  const asked: string[] = [];
  page.on("dialog", async (dialog) => {
    asked.push(dialog.type());
    await dialog.dismiss();
  });
  const ways = [
    () => page.getByRole("button", { name: "New: 3D" }).click(),
    () => page.getByRole("button", { name: "Open the example" }).click(),
    () => page.evaluate(() => location.reload()),
  ];
  for (const way of ways) {
    await way();
    await expect.poll(() => asked.length).toBe(ways.indexOf(way) + 1);
    await expect(floor).toHaveText("Mine (background)");
  }
  expect(asked).toEqual(["confirm", "confirm", "beforeunload"]);

  // Another engine does it all again, also without any lock to wait for.
  await again(page, async () => {
    const engine = page.workers().find((worker) => worker.url().includes("/worker-"));
    await engine?.evaluate(() => self.postMessage({ broken: "a test" }));
  });
  await expect(floor).toHaveText("Mine (background)");
  await expect(picture).toBeVisible();

  const coming = page.waitForEvent("download");
  await more.getByRole("button", { name: "Download the project" }).click();
  const file = info.outputPath("mine.zip");
  await (await coming).saveAs(file);
  expect(execFileSync("unzip", ["-p", file, "entities/*"]).toString()).toContain('"Mine"');
  expect(execFileSync("unzip", ["-p", file, "assets/*"])).toEqual(readFileSync(BRICKS));
  expect(errors).toEqual([]);
});

test("where a page may keep nothing, only the pictures of the open project are kept", async ({
  page,
}, info) => {
  await page.addInitScript(() => {
    const Real = Worker;
    window.Worker = class extends Real {
      constructor(url: string | URL, how?: WorkerOptions) {
        super(url, how);
        if (`${url}`.includes("/saver-")) Object.assign(window, { saver: this });
      }
    };
  });
  await page.goto("/");
  await expect(page.locator("main")).toHaveAttribute("data-state", "ready");
  const title = page.locator("strong[role=status]");
  /** What the worker that saves holds: the paths and how large they are. */
  const held = () =>
    page.evaluate(async () => {
      const { saver } = window as never as { saver: Worker };
      const said = new Promise<{ path: string; bytes: Blob }[]>((said) => {
        const hear = ({ data }: MessageEvent) => {
          if (!data.assets) return;
          saver.removeEventListener("message", hear);
          said(data.assets.all);
        };
        saver.addEventListener("message", hear);
      });
      saver.postMessage({ do: "assets" });
      return (await said).map(({ path, bytes }) => [path, bytes.size]);
    });
  const open = (folder: string) => page.getByLabel("Open a project folder").setInputFiles(folder);
  // Five projects, and in each of them another picture.
  let last: [string, number][] = [];
  for (const name of ["one", "two", "three", "four", "five"]) {
    const folder = info.outputPath(name);
    const bytes = Buffer.concat([readFileSync(BRICKS), Buffer.from(name)]);
    cpSync("tests/projects/two-shots", folder, { recursive: true });
    const file = join(folder, "project.json");
    writeFileSync(file, readFileSync(file, "utf8").replace("Two shots", name));
    wears(folder, "en_01kdvdna05e008000000000005", "bricks.png", bytes);
    await open(folder);
    await expect(title).toHaveText(name);
    last = [[pathOf(bytes), bytes.length]];
    await expect.poll(held).toEqual(last);
  }

  // One that cannot be opened changes nothing, although its pictures came first.
  const broken = info.outputPath("one");
  writeFileSync(join(broken, "project.json"), "");
  await open(broken);
  await expect(page.getByRole("alert")).toBeVisible();
  expect(await held()).toEqual(last);
  await expect(title).toHaveText("five");

  // Neither does another engine, nor the one after that.
  for (const button of [false, true]) {
    const engine = page.workers().findLast((worker) => worker.url().includes("/worker-"));
    const stops = () => engine?.evaluate(() => self.postMessage({ broken: "a test" }));
    if (button) {
      await stops();
      await page.getByRole("button", { name: "Restart" }).click();
      await expect(page.locator("main")).toHaveAttribute("data-state", "ready");
    } else await again(page, async () => stops());
    await expect(title).toHaveText("five");
    expect(await held()).toEqual(last);
  }
});
