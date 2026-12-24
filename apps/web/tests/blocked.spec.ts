import { execFileSync } from "node:child_process";
import { mkdirSync, readFileSync, writeFileSync } from "node:fs";
import { join } from "node:path";
import { test as base, chromium, expect } from "@playwright/test";
import { again } from "./again.ts";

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
  await expect(page.getByRole("status")).toHaveText("Untitled 1");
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

  const bricks = "tests/pictures/bricks-color.png";
  const choosing = page.waitForEvent("filechooser");
  await page.getByLabel("Picture for base_color").first().click();
  await (await choosing).setFiles(bricks);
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
  expect(execFileSync("unzip", ["-p", file, "assets/*"])).toEqual(readFileSync(bricks));
  expect(errors).toEqual([]);
});
