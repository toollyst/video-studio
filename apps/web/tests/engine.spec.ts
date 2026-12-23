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

test("names and places can be changed, taken back and done again", async ({ page }) => {
  const errors: string[] = [];
  page.on("pageerror", (error) => errors.push(error.message));
  page.on("console", (message) => message.type() === "error" && errors.push(message.text()));
  await page.goto("/");
  const undo = page.getByRole("button", { name: "Undo" });
  const redo = page.getByRole("button", { name: "Redo" });
  const box = page.getByRole("list", { name: "Entities" }).getByRole("button").nth(1);
  const [name, x] = [page.getByLabel("Name"), page.getByLabel("x", { exact: true })];
  await expect(page.getByLabel("Open a project folder")).toBeEnabled();
  await page.getByLabel("Open a project folder").setInputFiles("tests/projects/two-shots");
  await expect(box).toHaveText("Box (prop)");
  await expect(undo).toBeDisabled();
  await expect(redo).toBeDisabled();

  await box.click();
  await expect(name).toHaveValue("Box");
  await expect(x).toHaveValue("-10");
  await expect(page.getByText("moves the whole path")).toBeVisible();
  await name.fill("상자 1");
  await name.press("Enter");
  await expect(box).toHaveText("상자 1 (prop)");
  await x.fill("-7.25");
  await x.press("Enter");
  await expect(undo).toBeEnabled();
  await expect(x).toHaveValue("-7.25");

  await undo.click();
  await expect(x).toHaveValue("-10");
  await expect(box).toHaveText("상자 1 (prop)");
  await undo.click();
  await expect(box).toHaveText("Box (prop)");
  await expect(name).toHaveValue("Box");
  await expect(undo).toBeDisabled();
  await redo.click();
  await expect(box).toHaveText("상자 1 (prop)");
  await expect(redo).toBeEnabled();

  // What cannot be a place is refused by the engine. The number stays as it was.
  for (const wrong of ["1e999", "", "far"]) {
    await x.fill(wrong);
    await x.press("Enter");
    await expect(page.getByRole("alert")).toHaveText(/^"p" should be a list of 3/);
    await expect(x).toHaveValue("-10");
    await expect(page.locator("main")).toHaveAttribute("data-state", "ready");
  }
  await expect(redo).toBeEnabled();
  await redo.click();
  await expect(x).toHaveValue("-7.25");
  await expect(page.getByRole("alert")).toHaveCount(0);

  // Three numbers are one place: each stays while the next is typed, and Enter sends them all.
  const [y, z] = [page.getByLabel("y", { exact: true }), page.getByLabel("z", { exact: true })];
  const place = async (...is: [string, string, string]) => {
    await expect(x).toHaveValue(is[0]);
    await expect(y).toHaveValue(is[1]);
    await expect(z).toHaveValue(is[2]);
  };
  await x.fill("5");
  await x.press("Tab");
  await page.keyboard.type("6");
  await page.keyboard.press("Tab");
  await page.keyboard.type("7");
  await place("5", "6", "7");
  await page.keyboard.press("Enter");
  await expect(redo).toBeDisabled();
  await place("5", "6", "7");
  // What was typed and not sent does not hide what is there.
  await y.fill("9");
  await undo.click();
  await place("-7.25", "0.7", "0");

  // Another project has nothing to take back.
  await page.getByLabel("Open a project folder").setInputFiles("tests/projects/two-shots");
  await expect(box).toHaveText("Box (prop)");
  await expect(undo).toBeDisabled();
  expect(errors).toEqual([]);
});
