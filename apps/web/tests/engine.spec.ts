import { cpSync, readdirSync, readFileSync, writeFileSync } from "node:fs";
import { join } from "node:path";
import { expect, test } from "@playwright/test";

test("a project goes in and the right picture comes out", async ({ page }) => {
  const errors: string[] = [];
  page.on("pageerror", (error) => errors.push(error.message));
  page.on("console", (message) => message.type() === "error" && errors.push(message.text()));

  await page.goto("/");
  await expect(page.locator("main")).toHaveAttribute("data-state", "ready");
  await expect(page.getByRole("status")).toHaveText("Untitled");

  const canvas = page.locator("canvas");
  const first = await canvas.screenshot();
  await page.getByRole("slider").fill("5");
  await expect(async () => {
    expect((await canvas.screenshot()).equals(first)).toBe(false);
  }).toPass({ timeout: 10_000 });

  // The same picture that the desktop engine is checked against. The threshold lets every
  // colour be one step off. Cards cut edges differently, so a few points may be another colour.
  await page.getByRole("slider").fill("3");
  await expect(async () => {
    const picture = await canvas.screenshot();
    expect(picture).toMatchSnapshot("sample.png", { threshold: 0.004, maxDiffPixels: 100 });
  }).toPass({ timeout: 10_000 });

  expect(errors).toEqual([]);
});

test("when the graphics card stops, the page says so", async ({ page, browser }) => {
  await page.goto("/");
  await expect(page.locator("main")).toHaveAttribute("data-state", "ready");
  const chromium = await browser.newBrowserCDPSession();
  await chromium.send("Browser.crashGpuProcess");
  await expect(page.locator("main")).toHaveAttribute("data-state", "failed");
  await expect(page.getByRole("status")).toContainText("the graphics card stopped");
});

test("a project folder opens, and a damaged one says where", async ({ page }, info) => {
  const errors: string[] = [];
  page.on("pageerror", (error) => errors.push(error.message));
  page.on("console", (message) => message.type() === "error" && errors.push(message.text()));
  await page.goto("/");
  const choose = page.getByLabel("Open a project folder");
  const entries = (list: string) => page.getByRole("list", { name: list }).getByRole("listitem");
  const twoShots = async () => {
    await expect(page.getByRole("status")).toHaveText("Two shots");
    await expect(entries("Entities")).toHaveText([
      "Floor (background)",
      "Box (prop)",
      "Ball (prop)",
      "Camera A (camera)",
      "Camera B (camera)",
    ]);
    await expect(entries("Scenes")).toHaveText(["001 Scene 1"]);
    await expect(entries("Shots")).toHaveText(["001-0010 · 2.50 s", "001-0020 · 1.50 s"]);
  };

  await expect(choose).toBeEnabled();
  await choose.setInputFiles("tests/projects/two-shots");
  await twoShots();
  await expect(page.getByRole("alert")).toHaveCount(0);

  const damaged = info.outputPath("damaged");
  cpSync("tests/projects/two-shots", damaged, { recursive: true });
  const names = readdirSync(damaged, { recursive: true }).map(String);
  const file = join(damaged, names.find((name) => name.endsWith("placements.jsonl")) ?? "");
  const lines = readFileSync(file, "utf8").split("\n");
  lines[2] = lines[2]?.slice(0, 40) ?? "";
  writeFileSync(file, lines.join("\n"));
  await choose.setInputFiles(damaged);
  await expect(page.getByRole("alert")).toContainText(/^scenes\/.*\/placements\.jsonl, line 3: /);
  await twoShots();
  await expect(page.locator("main")).toHaveAttribute("data-state", "ready");
  expect(errors).toEqual([]);

  await choose.setInputFiles("tests/projects/two-shots");
  await expect(page.getByRole("alert")).toHaveCount(0);
});
