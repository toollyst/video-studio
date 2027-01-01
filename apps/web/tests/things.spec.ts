import { expect, type Page, test } from "@playwright/test";
import { listen } from "./help/film.ts";
import { call } from "./help/kept.ts";
import { settled } from "./help/saver.ts";
import { film, still } from "./help/still.ts";

test.use({ viewport: { width: 1601, height: 1000 } });
listen();

const press = (page: Page, name: string) => page.getByRole("button", { name, exact: true }).click();
const things = (page: Page) => page.getByRole("region", { name: "Find a thing" });
const field = (page: Page) => things(page).getByRole("combobox");
const found = (page: Page) => things(page).getByRole("option");
const said = (page: Page) => things(page).getByRole("status");
const rows = (page: Page) =>
  page.getByRole("tree", { name: "In this scene" }).locator("[aria-selected]");
const plan = (page: Page) => page.locator("[data-panel=plan] canvas, [data-panel=small] canvas");

async function open(page: Page) {
  await page.goto("/");
  await expect(page.getByLabel("Open a project folder")).toBeEnabled();
  await page.getByLabel("Open a project folder").setInputFiles("tests/projects/two-shots");
  await expect(page.locator('[data-now-shot^="sh_"]')).toBeVisible();
}
const does = async (page: Page, name: string, args: object) =>
  expect(await call(page, name, args)).toContain("Done");

test("a thing is found by a few letters, and what is filmed stays as it is", async ({
  page,
}, info) => {
  await open(page);
  const BOX = "pl_01kdvdna0ae00800000000000a";
  await does(page, "placement.setLabel", { placement: BOX, label: "빨간 자동차" });
  await settled(page);
  await page.keyboard.press("Escape");
  // First this, because its answer makes the page longer.
  const outline = await call(page, "project.outline");
  const before = await film(page);

  await page.keyboard.press("Control+f");
  await expect(field(page)).toBeFocused();
  await expect(field(page)).toHaveAttribute("aria-label", "Find in this scene");
  await page.keyboard.type("ㅈㄷㅊ");
  await expect(found(page)).toHaveCount(1);
  await expect(found(page)).toContainText("빨간 자동차");
  await expect(found(page).locator("mark")).toHaveText("자동차");
  await expect(said(page)).toHaveText("1 found");
  const far = await still(plan(page));
  await page.keyboard.press("Enter");
  await expect(rows(page).filter({ hasText: "빨간 자동차" })).toHaveAttribute(
    "aria-selected",
    "true",
  );
  await expect.poll(async () => (await still(plan(page))).equals(far)).toBe(false);
  await page.screenshot({ path: info.outputPath("found.png") });

  // The other kinds, with the arrows, and what it is made of when it has another name.
  await field(page).fill("box");
  await expect(found(page).filter({ hasText: "entity: Box" })).toHaveCount(1);
  await field(page).fill("a");
  await expect(things(page).getByRole("group", { name: "Cameras" })).toBeVisible();
  const at = () =>
    found(page).evaluateAll((all) => all.findIndex((one) => one.ariaSelected === "true"));
  await expect.poll(at).toBe(0);
  await field(page).press("ArrowDown");
  await field(page).press("ArrowDown");
  await expect.poll(at).toBe(2);
  await field(page).press("ArrowUp");
  await expect.poll(at).toBe(1);
  await field(page).fill("없는 것");
  await expect(said(page)).toHaveText("Nothing is called that");

  // However often somebody goes to something, no picture of the film and no file is another one.
  for (const text of ["ㅈㄷㅊ", "ball", "camera a", "floor", "b", "l"]) {
    await field(page).fill(text);
    await expect(said(page)).toHaveText(/found/);
    for (let down = 0; down < 3; down++) {
      await field(page).press("Enter");
      await field(page).press("ArrowDown");
    }
  }
  await field(page).press("Escape");
  await expect(things(page)).toHaveCount(0);
  await page.keyboard.press("Escape");
  await expect(page.locator("[aria-selected=true]")).toHaveCount(0);
  expect((await film(page)).equals(before)).toBe(true);
  expect(await call(page, "project.outline")).toBe(outline);
});

test("everything of the project is found, and another scene is asked for first", async ({
  page,
}) => {
  await open(page);
  const [SCENE, FILM] = ["sc_01kdvdna02e008000000000009", "fi_01kdvdna01e008000000000001"];
  await does(page, "scene.create", {
    ...{ id: SCENE, name: "Night", locationName: "Harbour" },
    newLocation: "lo_01kdvdna03e008000000000009",
  });
  await does(page, "placement.drop", {
    ...{ id: "pl_01kdvdna0he00800000000000h", scene: SCENE, p: [0, 1, 0] },
    entity: JSON.parse(await call(page, "project.outline")).placements[1].entity,
  });
  await does(page, "marker.add", {
    ...{ id: "mk_01kdvdna0ge00800000000000g", film: FILM, name: "Boxing bell", t: 29_400_000 * 40 },
  });
  await page.keyboard.press("Control+f");
  await page.keyboard.type("box");
  await expect(found(page)).toHaveCount(1);
  // Who comes back from somewhere else only types there again.
  await page.getByLabel("Frame", { exact: true }).click();
  await page.keyboard.press("Control+f");
  await expect(field(page)).toBeFocused();
  await expect(field(page)).toHaveAttribute("aria-label", "Find in this scene");
  // Once more, and everything counts.
  await page.keyboard.press("Control+f");
  await expect(field(page)).toHaveAttribute("aria-label", "Find in the whole project");
  await expect(field(page)).toBeFocused();
  await expect(found(page)).toHaveCount(4);
  const other = found(page).filter({ hasText: "Night" });
  await other.click();
  const asks = things(page).getByText(/It is in \S+ Night/);
  await expect(asks).toBeVisible();
  await expect(page.locator('[data-now-shot^="sh_"]')).toBeVisible();
  await things(page).getByRole("button", { name: "Go there" }).click();
  await expect(page.getByRole("heading", { name: /^In \S+ Night$/ })).toBeVisible();
  await expect(rows(page).filter({ hasText: "Box" })).toHaveAttribute("aria-selected", "true");
  await expect(asks).toHaveCount(0);

  await found(page).filter({ hasText: "Boxing bell" }).click();
  await expect(page.getByLabel("Frame", { exact: true })).toHaveValue("40");
  await field(page).fill("001-0020");
  await expect(said(page)).toHaveText("1 found");
  await page.keyboard.press("Enter");
  await expect(page.getByLabel("Frame", { exact: true })).toHaveValue("60");
  await expect(page.locator("main .blocks > [data-shot]").nth(1)).toHaveAttribute(
    "aria-pressed",
    "true",
  );
  await field(page).fill("harb");
  await expect(said(page)).toHaveText("1 found");
  await page.keyboard.press("Enter");
  await expect(page.getByRole("heading", { name: /^In \S+ Night$/ })).toBeVisible();
  // What is undone is not there any more.
  await field(page).fill("box");
  await expect(found(page)).toHaveCount(4);
  await press(page, "Undo");
  await expect(found(page)).toHaveCount(3);
});
