import { expect, type Page, test } from "@playwright/test";
import { call } from "./help/kept.ts";

/** How often something came on screen. */
const stamp = async (page: Page) =>
  Number(await page.locator('canvas[data-view="main"]').getAttribute("data-stamp"));

/** Waits until nothing is drawn any more, as it has to be where nothing happens. */
async function rests(page: Page): Promise<number> {
  let last = 0;
  await expect(async () => {
    const before = last;
    last = await stamp(page);
    expect(last).toBe(before);
  }).toPass({ intervals: [1000], timeout: 30_000 });
  return last;
}

async function enter(page: Page, name: string, value: string) {
  const field = page.getByRole("textbox", { name, exact: true });
  await field.fill(value);
  await field.press("Enter");
}

async function open(page: Page) {
  const folder = page.getByLabel("Open a project folder");
  // Before the engine is there nobody could.
  await expect(folder).toBeEnabled();
  await folder.setInputFiles("tests/projects/two-shots");
  await expect(page.getByRole("status").first()).toContainText("Two shots");
}

test("without a graphics card a picture is made fast, until somebody chooses", async ({ page }) => {
  await page.goto("/");
  const quality = page.getByRole("combobox", { name: "Quality" });
  const why = page.getByText("Fast, because there is no graphics card");
  // The browser of these tests has none.
  await expect(quality).toHaveValue("fast");
  await expect(why).toBeVisible();
  await quality.selectOption("Normal");
  await expect(why).toHaveCount(0);
  await open(page);
  await rests(page);
  await page.reload();
  await expect(quality).toHaveValue("normal");
});

test("what stays gets better, and everybody can choose how much", async ({ page }) => {
  test.setTimeout(120_000);
  await page.goto("/");
  await open(page);
  const main = page.locator('canvas[data-view="main"]');
  const quality = page.getByRole("combobox", { name: "Quality" });
  await expect(quality).toHaveValue("fast");
  await expect.poll(() => main.getAttribute("data-stamp")).not.toBeNull();
  const half = Number((await main.getAttribute("data-size"))?.split("x")[0]);
  await quality.selectOption("My own");
  // They begin as they were.
  await expect(page.getByRole("textbox", { name: "Points", exact: true })).toHaveValue("0.5");
  await expect(page.getByRole("textbox", { name: "Corners", exact: true })).toHaveValue("0");
  await enter(page, "Points", "0.2");
  await expect
    .poll(async () => Number((await main.getAttribute("data-size"))?.split("x")[0]))
    .toBeLessThan(half * 0.45);
  await enter(page, "Edges", "4");
  const before = await rests(page);
  await enter(page, "Pictures when still", "6");
  // Six of them come after the first, and then nothing more is drawn.
  await expect.poll(() => stamp(page)).toBeGreaterThanOrEqual(before + 7);
  const after = await rests(page);
  expect(after).toBeLessThan(before + 14);
  // Another moment is a new beginning.
  await page.getByRole("slider").fill("20");
  await expect.poll(() => stamp(page)).toBeGreaterThanOrEqual(after + 7);
  await rests(page);

  await page.getByText("What is drawn").click();
  await enter(page, "Corners", "1");
  const table = page.locator("details table");
  for (const name of ["depth", "corners", "things", "finish"])
    await expect(table.getByRole("rowheader", { name })).toBeVisible();
  const all = JSON.parse(await call(page, "engine.passes"));
  for (const one of all) expect(one.ms === null || typeof one.ms === "number").toBe(true);
  expect(await call(page, "view.quality", { samples: 3 })).toContain("1 or 4");
  // The points of what lights see, and all else that the engine takes a number for.
  await enter(page, "Shadows", "2");
  await expect(page.getByRole("alert")).toHaveCount(0);
  await enter(page, "Softest rim", "1");
  await expect(page.getByText('"Softest rim" goes from 2 to 64')).toBeVisible();
  await enter(page, "Softest rim", "4");
  await expect(page.getByText("goes from 2 to 64")).toHaveCount(0);
  expect(await call(page, "view.quality", { shadows: 5 })).toContain("from 0.25 to 4");
  expect(await call(page, "view.quality", { soft: 8, lamps: 512, faint: 0.01, within: 0.2 })).toBe(
    "Done",
  );
  await expect(page.getByRole("textbox", { name: "Softest rim" })).toHaveValue("8");
});

test("the scene that is there without a project gets better too, and then rests", async ({
  page,
}) => {
  await page.addInitScript(() =>
    localStorage.setItem(
      "kopfkino.quality",
      '{"name":"own","level":{"points":0.3,"samples":1,"ways":0,"pictures":5}}',
    ),
  );
  await page.goto("/");
  await expect.poll(() => stamp(page)).toBeGreaterThanOrEqual(6);
  await rests(page);
});

test("only numbers that something can be drawn with are taken", async ({ page }) => {
  await page.goto("/");
  await expect(page.getByLabel("Open a project folder")).toBeEnabled();
  await page.getByRole("button", { name: "New: 3D", exact: true }).click();
  await page.getByRole("button", { name: "Export", exact: true }).click();
  const fields = page.locator('input[data-do="export.how"]');
  // They are behind a name until somebody wants own ones.
  await expect(fields).toHaveCount(0);
  await page.getByLabel("Quality of the pictures").selectOption("own");
  const [edges, corners, many] = [
    fields.and(page.getByLabel("Edges")),
    fields.and(page.getByLabel("Corners")),
    fields.and(page.getByLabel("Pictures in a frame")),
  ];
  for (const [field, usual, wrong] of [
    [edges, "4", ["2", "1.5", "0"]],
    [corners, "2", ["2.5", "17", "-1"]],
    [many, "1", ["0", "1.5", "1025"]],
  ] as const) {
    for (const is of wrong) {
      await field.fill(is);
      await field.press("Enter");
      await expect(field, is).toHaveValue(usual);
    }
  }
  await edges.fill("1");
  await edges.press("Enter");
  await expect(edges).toHaveValue("1");
  await many.fill("3");
  await many.press("Enter");
  await expect(many).toHaveValue("3");
});
