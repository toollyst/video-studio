import { expect, type Page, test } from "@playwright/test";
import { hash, howMany, listen } from "./help/film.ts";
import { call } from "./help/kept.ts";

listen();
test.use({ viewport: { width: 1600, height: 1200 } });

const CAMERA = "pl_01kdvdna0ce00800000000000c";
const [FIRST, SECOND] = ["sh_01kdvdna0pe00800000000000p", "sh_01kdvdna0qe00800000000000q"];
const asks = (page: Page) => page.locator("[data-which-shots]");
const history = (page: Page) => page.getByRole("list", { name: "History" }).getByRole("listitem");
const field = (page: Page, name: string) => page.getByLabel(name, { exact: true });
/** What the big picture shows, without what lies on it. */
const seen = async (page: Page) =>
  hash(
    await page.locator("[data-panel=view] canvas").screenshot({
      style: "[data-panel=view] svg { visibility: hidden }",
    }),
  );
const press = (page: Page, name: string) => page.getByRole("button", { name, exact: true }).click();
const chosen = (page: Page) =>
  page.getByRole("tree", { name: "In this scene" }).locator("[aria-selected=true]");
const type = async (page: Page, name: string, text: string) => {
  await field(page, name).fill(text);
  await page.keyboard.press("Enter");
};
const goTo = async (page: Page, frame: string, shot: string) => {
  await type(page, "Frame", frame);
  await expect(page.locator("[data-now-shot]")).toHaveAttribute("data-now-shot", shot);
};

/** Three shots are taken with the first camera, and the last of them is on screen. */
async function open(page: Page) {
  await page.goto("/");
  await expect(field(page, "Open a project folder")).toBeEnabled();
  await field(page, "Open a project folder").setInputFiles("tests/projects/two-shots");
  await expect(page.locator('[data-now-shot^="sh_"]')).toBeVisible();
  await call(page, "shot.setCamera", { shot: SECOND, camera: CAMERA });
  const again = { id: "sh_01kdvdna0re00800000000000r", shot: FIRST, camera: CAMERA };
  await call(page, "shot.again", again);
  await page.locator('button[data-do="all.show"]').click();
  await goTo(page, "130", SECOND);
  await page.locator("[aria-selected]").filter({ hasText: "Camera A" }).click();
  await expect(field(page, "x")).toHaveValue("0");
}

test("only the shot on screen changes, and the others are as they were", async ({ page }, info) => {
  test.setTimeout(90_000);
  await open(page);
  await goTo(page, "10", FIRST);
  const before = await seen(page);
  await goTo(page, "130", SECOND);
  const steps = await howMany(history(page));

  await type(page, "x", "4");
  await expect(asks(page)).toContainText("Shots 1 and 2 are taken with Camera A too.");
  await page.screenshot({ path: info.outputPath("asks.png") });
  await expect(field(page, "x")).toHaveValue("0");
  await expect(history(page)).toHaveCount(steps);
  await press(page, "Leave it");
  await expect(asks(page)).toHaveCount(0);

  await type(page, "x", "4");
  await press(page, "Only this shot");
  await expect(history(page)).toHaveCount(steps + 1);
  await expect(asks(page)).toHaveCount(0);
  await expect(field(page, "x")).toHaveValue("4");
  await expect(chosen(page)).toContainText("Camera A 2");
  await page.screenshot({ path: info.outputPath("only this.png") });
  // It is alone now, so nobody asks again.
  await type(page, "x", "5");
  await expect(history(page)).toHaveCount(steps + 2);

  await goTo(page, "10", FIRST);
  await expect.poll(() => seen(page)).toBe(before);
  await press(page, "Undo");
  await press(page, "Undo");
  await goTo(page, "130", SECOND);
  await page.locator("[aria-selected]").filter({ hasText: "Camera A" }).click();
  await expect(field(page, "x")).toHaveValue("0");
});

test("all of them change, and it is asked once until another shot is on screen", async ({
  page,
}) => {
  test.setTimeout(120_000);
  await open(page);
  await goTo(page, "10", FIRST);
  const before = await seen(page);
  const steps = await howMany(history(page));
  await type(page, "x", "1");
  await press(page, "Change all of them");
  await expect(history(page)).toHaveCount(steps + 1);
  for (let n = 2; n <= 20; n++) {
    await type(page, "x", `${n / 10}`);
    await expect(history(page)).toHaveCount(steps + n);
  }
  await expect(asks(page)).toHaveCount(0);
  await expect.poll(() => seen(page)).not.toBe(before);

  await goTo(page, "130", SECOND);
  await expect(field(page, "x")).toHaveValue("2");
  await type(page, "x", "3");
  await expect(asks(page)).toContainText("Shots 1 and 2 are");
  // Whoever goes away without an answer changed nothing.
  await goTo(page, "10", FIRST);
  await expect(asks(page)).toHaveCount(0);
  await expect(field(page, "x")).toHaveValue("2");
});

test("a hand sees what it does, and is asked when it lets go", async ({ page }, info) => {
  test.setTimeout(90_000);
  await open(page);
  const steps = await howMany(history(page));
  const before = await seen(page);
  const label = page.locator("span", { hasText: /^x$/ }).first();
  await label.scrollIntoViewIfNeeded();
  const box = await label.boundingBox();
  if (!box) throw new Error("there is no x");
  const [x, y] = [box.x + box.width / 2, box.y + box.height / 2];
  await page.mouse.move(x, y);
  await page.mouse.down();
  await page.mouse.move(x + 100, y, { steps: 8 });
  await expect.poll(() => seen(page)).not.toBe(before);
  const during = await seen(page);
  await expect(asks(page)).toHaveCount(0);
  await page.mouse.up();
  await expect(asks(page)).toBeVisible();
  await page.screenshot({ path: info.outputPath("let go.png") });
  await expect.poll(() => seen(page)).toBe(before);
  await expect(history(page)).toHaveCount(steps);
  await press(page, "Only this shot");
  await expect.poll(() => seen(page)).toBe(during);
  await expect(history(page)).toHaveCount(steps + 1);
});
