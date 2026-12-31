import { expect, type Page, test } from "@playwright/test";
import { howMany, listen } from "./help/film.ts";
import { call } from "./help/kept.ts";

test.use({ viewport: { width: 1601, height: 1200 } });
listen();

const press = (page: Page, name: string) => page.getByRole("button", { name, exact: true }).click();
const history = (page: Page) => page.getByRole("list", { name: "History" }).getByRole("listitem");
const field = (page: Page, name: string) => page.getByLabel(name, { exact: true });
const inScene = (page: Page) => page.getByRole("tree", { name: "In this scene" });
/** The heading over all that is pinned. */
const set = (page: Page) => inScene(page).locator("[data-head]").filter({ hasText: /^Set / });
const rows = (of: ReturnType<typeof inScene>) => of.locator("[aria-selected]");
const alert = (page: Page) => page.locator("main > [role=alert]");
const BOX = "pl_01kdvdna0ae00800000000000a";

async function open(page: Page) {
  await page.goto("/");
  await expect(page.getByLabel("Open a project folder")).toBeEnabled();
  await page.getByLabel("Open a project folder").setInputFiles("tests/projects/two-shots");
  await expect(page.locator('[data-now-shot^="sh_"]')).toBeVisible();
}

test("all others are pinned with one press, and let go with the next", async ({ page }) => {
  await open(page);
  await expect(rows(inScene(page))).toHaveCount(5);
  const steps = await howMany(history(page));
  await rows(inScene(page)).filter({ hasText: "Ball" }).click();
  await press(page, "Pin all others");
  await expect(set(page)).toHaveText("Set 2");
  await expect(set(page)).toHaveAttribute("aria-expanded", "false");
  // Cameras stay free, and what stays is still chosen.
  await expect(rows(inScene(page))).toHaveText(["Camera A (camera)", "Camera B (camera)", "Ball"]);
  await expect(rows(inScene(page)).last()).toHaveAttribute("aria-selected", "true");
  await expect(history(page)).toHaveCount(steps + 1);

  // A press goes through what is pinned.
  const canvas = page.locator("[data-panel=view] canvas");
  const { width = 0, height = 0 } = (await canvas.boundingBox()) ?? {};
  await canvas.click({ position: { x: width * 0.3, y: height * 0.8 } });
  await expect(page.locator("[aria-selected=true]")).toHaveCount(0);

  await rows(inScene(page)).filter({ hasText: "Ball" }).click();
  await page.keyboard.press("Shift+G");
  await expect(set(page)).toHaveCount(0);
  await expect(rows(inScene(page))).toHaveCount(5);
  await page.keyboard.press("Control+z");
  await expect(set(page)).toHaveText("Set 2");
  await page.keyboard.press("Control+z");
  await expect(set(page)).toHaveCount(0);
});

test("all that is chosen is taken out in one step, or nothing of it", async ({ page }) => {
  await open(page);
  const steps = await howMany(history(page));
  const all = rows(inScene(page));
  await all.filter({ hasText: "Ball" }).click();
  await all.filter({ hasText: "Box" }).click({ modifiers: ["Control"] });
  const takeOut = async () => {
    await page.keyboard.press("Control+k");
    await page.keyboard.type("take out of the scene");
    await page.keyboard.press("Enter");
  };
  await takeOut();
  await expect(all).toHaveCount(3);
  await expect(history(page)).toHaveCount(steps + 1);
  await page.keyboard.press("Control+z");
  await expect(all).toHaveCount(5);

  await call(page, "placement.pin", { placements: [BOX] });
  await set(page).click();
  await all.filter({ hasText: "Ball" }).click();
  await all.filter({ hasText: "Box" }).click({ modifiers: ["Control"] });
  await takeOut();
  await expect(alert(page)).toContainText('"Box" (');
  await expect(alert(page)).toContainText("is pinned");
  await expect(all).toHaveCount(5);
});

test("what is pinned cannot be changed by a number either, and says so", async ({ page }) => {
  await open(page);
  await rows(inScene(page)).filter({ hasText: "Box" }).click();
  await page.keyboard.press("g");
  await expect(set(page)).toHaveText("Set 1");
  // The hand is free for something else.
  await expect(page.locator("[aria-selected=true]")).toHaveCount(0);
  await set(page).click();
  await rows(inScene(page)).filter({ hasText: "Box" }).click();
  const before = await call(page, "where", { placement: BOX, t: 0 });
  const x = field(page, "x");
  const stood = await x.inputValue();
  await x.fill("7");
  await x.press("Enter");
  await expect(alert(page)).toContainText("is pinned");
  await expect(x).toHaveValue(stood);
  expect(await call(page, "where", { placement: BOX, t: 0 })).toBe(before);
  await alert(page).getByRole("button", { name: "Let go" }).click();
  await expect(alert(page)).toHaveCount(0);
  await expect(set(page)).toHaveCount(0);
  await x.fill("7");
  await x.press("Enter");
  await expect
    .poll(async () => JSON.parse(await call(page, "where", { placement: BOX, t: 0 })).p[0])
    .toBe(7);
});
