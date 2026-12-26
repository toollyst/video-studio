import { cpSync, writeFileSync } from "node:fs";
import { join } from "node:path";
import { expect, type Page, test } from "@playwright/test";
import { listen } from "./film.ts";

listen();

const SCENE = "scenes/sc_01kdvdna02e008000000000002/placements.jsonl";
const field = (page: Page, name: string) => page.getByLabel(name, { exact: true });
const choice = (page: Page, name: string) => page.getByRole("combobox", { name, exact: true });
const press = (page: Page, name: string) => page.getByRole("button", { name, exact: true }).click();
const rows = (page: Page) =>
  page.getByRole("tree", { name: "In this scene" }).getByRole("treeitem");
const chosen = (page: Page) => page.getByRole("group", { name: "Chosen", exact: true });

test("every shape can be made, measured, and made into another one", async ({ page }) => {
  await page.goto("/");
  await expect(page.getByLabel("Open a project folder")).toBeEnabled();
  const kinds: [kind: string, height: string][] = [
    ["Box", "0.5"],
    ["Ball", "0.5"],
    ["Cylinder", "0"],
    ["Cone", "0"],
    ["Plane", "0.01"],
    ["Capsule", "0"],
    ["Ramp", "0"],
    ["Point", "0"],
    ["Stairs", "0"],
  ];
  for (const [n, [kind, height]] of kinds.entries()) {
    await press(page, "+ Make");
    await press(page, kind);
    await field(page, "Name of the new one").press("Enter");
    const one = page.getByRole("listitem").filter({ hasText: `${kind} 1` });
    await one.getByText("Put in the scene").click();
    await expect(rows(page)).toHaveCount(n + 1);
    await expect(chosen(page).getByLabel("Name", { exact: true })).toHaveValue(`${kind} 1`);
    await expect(field(page, "y")).toHaveValue(height);
  }
  await expect(page.getByText("Not as it should be yet")).toHaveCount(0);

  await expect(choice(page, "Made as")).toHaveValue("stairs");
  await expect(choice(page, "Stands on")).toHaveValue("floor");
  await expect(field(page, "steps")).toHaveValue("5");
  await field(page, "steps").fill("12");
  await field(page, "steps").press("Enter");
  await expect(field(page, "steps")).toHaveValue("12");
  await expect(field(page, "steps")).not.toHaveAttribute("data-unsent");
  await choice(page, "Made as").selectOption("Ramp");
  await expect(field(page, "steps")).toHaveCount(0);
  await expect(field(page, "depth")).toHaveValue("2");
  await expect(choice(page, "Stands on")).toHaveValue("floor");
  await press(page, "Undo");
  await expect(field(page, "steps")).toHaveValue("12");
  await press(page, "Undo");
  await expect(field(page, "steps")).toHaveValue("5");
  // More than there can be is said with what there can be, and changes nothing.
  await field(page, "steps").fill("5000");
  await field(page, "steps").press("Enter");
  await expect(page.getByRole("alert").first()).toContainText("from 1 to 1024");

  await choice(page, "Stands on").selectOption("its middle");
  await expect(choice(page, "Stands on")).toHaveValue("middle");
  await expect(field(page, "y")).toHaveValue("0");
});

const id = (n: number) => `${n}`.padStart(26, "0");

test("points are seen over the picture, as large wherever they are", async ({ page }, info) => {
  const folder = info.outputPath("points");
  cpSync("tests/projects/two-shots", folder, { recursive: true });
  const forms = ["cross", "arrow", "ball"];
  const lines = Array.from({ length: 21 }, (_, n) => {
    const entity = { format: "entity/4", id: `en_${id(n)}`, name: `P${n}`, order: `b${n + 10}` };
    const body = { form: forms[n % 3], ...(n === 1 && { color: { space: "srgb", v: [0, 1, 0] } }) };
    const rest = { kind: "point", category: "point", body };
    writeFileSync(
      join(folder, `entities/en_${id(n)}.json`),
      JSON.stringify({ ...entity, ...rest }),
    );
    // The last one is behind the camera.
    const p = n === 20 ? [0, 2, 40] : [(n % 5) * 2 - 4, 1 + (n % 4), -n];
    const is = { id: `pl_${id(n)}`, entity: `en_${id(n)}`, order: `b${n + 10}`, at: { p } };
    return JSON.stringify(is);
  });
  writeFileSync(join(folder, SCENE), `${lines.join("\n")}\n`, { flag: "a" });
  await page.goto("/");
  await expect(page.getByLabel("Open a project folder")).toBeEnabled();
  await page.getByLabel("Open a project folder").setInputFiles(folder);
  const marks = page.locator("[data-mark]");
  await expect(marks).toHaveCount(20);
  await expect(page.getByText("Not as it should be yet")).toHaveCount(0);
  const mark = (n: number) => page.locator(`[data-mark=pl_${id(n)}]`);
  await expect(mark(1)).toHaveAttribute("fill", "rgb(0 255 0)");
  await expect(mark(0)).toHaveAttribute("fill", "rgb(255 153 0)");
  await expect(mark(0)).toContainText("P0");
  // The nearest ball and the farthest one.
  const width = async (n: number) => (await mark(n).locator("circle").boundingBox())?.width ?? 0;
  expect(await width(2)).toBeGreaterThan(5);
  expect(await width(17)).toBeCloseTo(await width(2), 1);
  // A cross has its three axes, and an arrow its line and four for its tip.
  const pieces = async (n: number) =>
    (await mark(n).locator("path").getAttribute("d"))?.split("M").length;
  expect([await pieces(0), await pieces(1)]).toEqual([4, 6]);

  // It goes where somebody puts it, and behind the camera it is gone.
  const left = async () => (await mark(2).locator("circle").boundingBox())?.x ?? 0;
  const before = await left();
  await page.getByRole("treeitem", { name: "P2", exact: true }).click();
  await field(page, "x").fill("3");
  await field(page, "x").press("Enter");
  await expect.poll(left).toBeGreaterThan(before + 20);
  await field(page, "z").fill("40");
  await field(page, "z").press("Enter");
  await expect(marks).toHaveCount(19);
  await press(page, "Undo");
  await expect(marks).toHaveCount(20);

  await choice(page, "Form").selectOption("Arrow");
  await expect.poll(async () => pieces(2)).toBe(6);
  await expect(mark(2)).toHaveAttribute("fill", "rgb(255 153 0)");
  await page.screenshot({ path: info.outputPath("points.png") });
});
