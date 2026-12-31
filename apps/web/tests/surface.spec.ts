import { execFileSync } from "node:child_process";
import { cpSync, readFileSync, writeFileSync } from "node:fs";
import { expect, type Page, test } from "@playwright/test";
import { looksLike, plainly } from "./help/looks.ts";
import { film } from "./help/still.ts";

// The picture has room for exactly 960 × 540 then.
test.beforeEach(({ context }) => plainly(context));
test.use({ viewport: { width: 1601, height: 1200 } });

const errors: string[] = [];
test.beforeEach(async ({ page }) => {
  errors.length = 0;
  page.on("pageerror", (error) => errors.push(error.message));
  page.on("console", (message) => message.type() === "error" && errors.push(message.text()));
  await page.goto("/");
  await expect(page.locator("main")).toHaveAttribute("data-state", "ready");
});
test.afterEach(() => expect(errors).toEqual([]));

const field = (page: Page, name: string) => page.getByLabel(name, { exact: true });
const picture = (page: Page) => film(page);

test("the surface of a box is changed, kept and reset", async ({ page }, info) => {
  await page.getByLabel("Open a project folder").setInputFiles("tests/projects/two-shots");
  const box = page.getByRole("button", { name: "Box (prop)", exact: true });
  await box.click();
  // It drives into the picture.
  await field(page, "Frame").fill("48");
  await field(page, "Frame").press("Enter");
  const reset = page.locator('[data-do="entity.resetMaterial"]');
  await expect(field(page, "Roughness")).toHaveValue("0.3");
  await expect(page.getByText("Preparing")).toHaveCount(0);
  for (const [name, value] of Object.entries({ Metal: "1", Roughness: "0.2" })) {
    const before = await picture(page);
    await field(page, name).fill(value);
    await field(page, name).press("Enter");
    await expect.poll(async () => (await picture(page)).equals(before)).toBe(false);
  }
  // Cut out as a whole it is gone.
  const there = await picture(page);
  await field(page, "Opacity").fill("0");
  await field(page, "Opacity").press("Enter");
  await expect.poll(async () => (await picture(page)).equals(there)).toBe(false);
  await field(page, "Opacity").fill("1");
  await field(page, "Opacity").press("Enter");
  await expect.poll(async () => (await picture(page)).equals(there)).toBe(true);
  // Dragged by its name, up to where it ends.
  const name = page.getByText("Coat", { exact: true });
  await name.hover();
  await page.mouse.down();
  await page.mouse.move(5, 5);
  await page.mouse.move(1600, 5);
  await expect(field(page, "Coat")).toHaveValue("1");
  await page.mouse.up();
  await expect(field(page, "Coat")).toHaveValue("1");

  await page.getByText("All values").click();
  const row = page.locator("details > div").filter({ hasText: "subsurface_weight" });
  await expect(row).toContainText("kept, not drawn yet");
  await field(page, "subsurface_weight").fill("0.5");
  await field(page, "subsurface_weight").press("Enter");
  await expect(page.locator("details > div")).toHaveCount(41);
  await expect(page.getByText("geometry_normal: from the shape")).toBeVisible();
  const coming = page.waitForEvent("download");
  await page.locator("[data-do='project.download']").first().click();
  const zip = info.outputPath("it.zip");
  await (await coming).saveAs(zip);
  expect(`${execFileSync("unzip", ["-p", zip, "*.json"])}`).toContain('"subsurface_weight":0.5');

  await page.reload();
  await box.click();
  await expect(field(page, "Metal")).toHaveValue("1");
  await reset.click();
  await expect(field(page, "Roughness")).toHaveValue("0.3");
  await expect(reset).toBeDisabled();
  await page.locator('[data-do="history.undo"]').first().click();
  await expect(field(page, "Roughness")).toHaveValue("0.2");
});

test("a file can say anything about a surface, and a hand can still change it", async ({
  page,
}, info) => {
  const folder = info.outputPath("wrong");
  cpSync("tests/projects/two-shots", folder, { recursive: true });
  const file = `${folder}/entities/en_01kdvdna05e008000000000005.json`;
  const box = JSON.parse(readFileSync(file, "utf8"));
  const names = Object.keys(
    JSON.parse(readFileSync("tests/values/every-material-value.json", "utf8")),
  );
  const color = { space: "srgb", v: "x" };
  // The first is calculated. Nobody can read the others, whatever sort of value it should be.
  const rule = { ...color, from: "ru_1" };
  const wrong = [color, { ...color, v: null }, { ...color, v: [1, "x", 0] }, { space: 1 }, "x"];
  const rows = page.locator("fieldset details > div");
  const unread = rows.filter({ hasText: "what is written cannot be read" });
  for (const value of [rule, ...wrong, null, { space: "?", v: [0, 0, 0] }]) {
    const base = Object.fromEntries(names.map((name) => [name, value]));
    writeFileSync(file, JSON.stringify({ ...box, materials: { main: { base } } }));
    await page.getByLabel("Open a project folder").setInputFiles(folder);
    await page.getByRole("button", { name: "Box (prop)", exact: true }).click();
    if (value === rule) {
      await page.getByText("All values").click();
      // The four directions are always said to be those of the shape.
      await expect(rows.filter({ hasText: "not a fixed value" })).toHaveCount(37);
      continue;
    }
    await expect(unread).toHaveCount(41);
    await expect(field(page, "Roughness")).toHaveValue("0.3");
    await expect(field(page, "color")).toHaveValue("#bcbcbc");
  }
  await field(page, "Roughness").fill("0.6");
  await field(page, "Roughness").press("Enter");
  await field(page, "color").fill("#ff0000");
  await expect(unread).toHaveCount(39);
  await expect(field(page, "Roughness")).toHaveValue("0.6");
  await expect(field(page, "color")).toHaveValue("#ff0000");
});

/** The engine outside of the browser is checked against the same picture. */
test("forty balls look like they do outside of the browser", async ({ page }) => {
  const lines = readFileSync("tests/commands/surfaces.txt", "utf8").split("\n");
  const commands = lines
    .filter((line) => line && !line.startsWith("#"))
    .map((line) => {
      const [name = ""] = line.split(" ");
      return { name, args: JSON.parse(line.slice(name.length)) };
    });
  await page.locator('button[data-do="project.new"]').first().click();
  // Until it is open, what is done goes into the project that is still there.
  await expect(page.getByRole("status").first()).toHaveText("Untitled 1");
  await page.locator('button[data-do="all.show"]').click();
  await field(page, "Command").selectOption("batch");
  await field(page, "Arguments").fill(JSON.stringify({ name: "All", commands }));
  await page.getByRole("button", { name: "Do", exact: true }).click();
  await page.getByRole("combobox", { name: "Show" }).selectOption({ label: "Forty balls" });
  await expect(async () => {
    looksLike(await picture(page), "surfaces.png");
    // Forty kinds of surfaces are much for a processor that has to draw them.
  }).toPass({ timeout: 40_000 });
});
