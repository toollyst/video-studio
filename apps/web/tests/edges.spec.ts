import { expect, type Page, test } from "@playwright/test";
import { howMany, listen } from "./help/film.ts";

listen();

const blocks = (page: Page) => page.locator("main .blocks > [data-shot]");
const history = (page: Page) => page.getByRole("list", { name: "History" }).getByRole("listitem");
const press = (page: Page, name: string) => page.getByRole("button", { name, exact: true }).click();
const says = (page: Page) => page.locator("[data-trims]");
const frame = (page: Page) => page.getByLabel("Frame", { exact: true });

async function open(page: Page) {
  await page.goto("/");
  await expect(page.getByLabel("Open a project folder")).toBeEnabled();
  await page.getByLabel("Open a project folder").setInputFiles("tests/projects/two-shots");
  await expect(page.locator('[data-now-shot^="sh_"]')).toBeVisible();
  await expect(blocks(page).nth(1)).toContainText("1.5 s · 36 f");
}

/** Takes hold there and pulls so many frames to the right, of the 96 that the film has. */
async function pull(page: Page, what: ReturnType<Page["locator"]>, end: number, frames: number) {
  const box = await what.boundingBox();
  const bar = await page.locator("main .blocks").boundingBox();
  if (!box || !bar) throw new Error("nothing to pull");
  const [x, y] = [box.x + (end < 0 ? box.width + end : end), box.y + box.height - 8];
  await page.mouse.move(x, y);
  await page.mouse.down();
  await page.mouse.move(x + (frames * bar.width) / 96, y, { steps: 8 });
}

test("a hand at the end of a shot makes it shorter and longer, and the others stay", async ({
  page,
}, info) => {
  await open(page);
  const [first, second] = [blocks(page).first(), blocks(page).nth(1)];
  const begin = await howMany(history(page));
  await frame(page).fill("10");
  await page.keyboard.press("Enter");
  await pull(page, first, -8, -24);
  await expect(says(page)).toHaveText("001-0010: 2.5 s · 60 f → 1.5 s · 36 f");
  // What is on screen is the last picture it has then.
  await expect(frame(page)).toHaveValue("35");
  await page.screenshot({ path: info.outputPath("shorter.png") });
  await page.mouse.up();
  await expect(says(page)).toHaveCount(0);
  await expect(first).toContainText("1.5 s · 36 f");
  await expect(second).toContainText("1.5 s · 36 f");
  await expect(second).toContainText("skips 1 s");
  await expect(frame(page)).toHaveValue("10");
  await expect(history(page)).toHaveCount(begin + 1);

  // Escape: as if nothing had been. The film has 72 frames now, so it is a bit less far.
  await pull(page, second, 8, 10);
  await expect(says(page)).toHaveText("001-0020: 1.5 s · 36 f → 1.167 s · 28 f");
  await page.keyboard.press("Escape");
  await page.mouse.up();
  await expect(second).toContainText("1.5 s · 36 f");
  await expect(history(page)).toHaveCount(begin + 1);
  await press(page, "Undo");
  await expect(first).toContainText("2.5 s · 60 f");
  await expect(second).not.toContainText("skips");
});

test("the cut between two shots is moved, and one that begins too early waits", async ({
  page,
}, info) => {
  await open(page);
  const joint = page.locator("[data-joint]");
  const box = await joint.boundingBox();
  await pull(page, joint, (box?.width ?? 0) / 2, 12);
  await expect(says(page)).toHaveText("001-0010: 2.5 s · 60 f → 3 s · 72 f");
  await expect(frame(page)).toHaveValue("72");
  await page.mouse.up();
  await expect(blocks(page).first()).toContainText("3 s · 72 f");
  await expect(blocks(page).nth(1)).toContainText("1 s · 24 f");
  // It was held and not pressed.
  await expect(joint).toHaveAttribute("aria-pressed", "false");
  await joint.click();
  await expect(joint).toHaveAttribute("aria-pressed", "true");
  await press(page, "Undo");

  await expect(blocks(page).first()).toContainText("2.5 s · 60 f");
  await pull(page, blocks(page).first(), 8, -20);
  await expect(says(page)).toHaveText("001-0010: 2.5 s · 60 f → 3.333 s · 80 f");
  await page.mouse.up();
  const waits = page.locator("[data-waits]");
  await expect(waits).toHaveAttribute("style", "width: 25%;");
  await page.screenshot({ path: info.outputPath("waits.png") });
});

test("a shot is slowed down, turned around and seen again, and several go at once", async ({
  page,
}, info) => {
  await open(page);
  await blocks(page).first().click();
  const speed = page.getByLabel("Speed of the shot", { exact: true });
  await expect(speed).toHaveValue("100");
  await speed.fill("30");
  await page.keyboard.press("Enter");
  await expect(blocks(page).first()).toContainText("8.333 s · 200 f");
  await speed.fill("-100");
  await page.keyboard.press("Enter");
  await expect(blocks(page).first()).toContainText("2.5 s · 60 f");
  await page.getByRole("combobox", { name: "and keep" }).selectOption("length");
  await speed.fill("50 %");
  await page.keyboard.press("Enter");
  await expect(speed).toHaveValue("50");
  await expect(blocks(page).first()).toContainText("2.5 s · 60 f");
  const again = page.getByRole("combobox", { name: "Once more with" });
  await again.selectOption({ label: "2 Camera B" });
  await expect(blocks(page)).toHaveCount(3);
  await expect(blocks(page).nth(1)).toContainText("001-0015");
  await expect(blocks(page).nth(1)).toContainText("Camera B");
  await expect(blocks(page).nth(1)).toContainText("1.25 s again");
  await page.screenshot({ path: info.outputPath("again.png") });

  await blocks(page)
    .nth(2)
    .click({ modifiers: ["Control"] });
  await expect(blocks(page).and(page.locator("[aria-pressed=true]"))).toHaveCount(2);
  const begin = await howMany(history(page));
  await blocks(page)
    .nth(2)
    .dragTo(blocks(page).nth(1), { targetPosition: { x: 20, y: 70 } });
  await expect(blocks(page).nth(1)).toContainText("001-0020");
  await expect(blocks(page).first()).toContainText("001-0010");
  await expect(blocks(page).nth(2)).toContainText("001-0015");
  await expect(history(page)).toHaveCount(begin + 1);
});

test("how long a shot is can be typed, and the last one gets longer by itself", async ({
  page,
}, info) => {
  await open(page);
  const last = blocks(page).nth(1);
  await last.click();
  const long = page.getByLabel("How long", { exact: true });
  await expect(long).toBeVisible();
  await long.fill("1s");
  await page.keyboard.press("Enter");
  await expect(last).toContainText("1 s · 24 f");
  await expect(page.locator("[data-goes-on]")).toContainText("goes on for 0.5 s · 12 f");
  await page.screenshot({ path: info.outputPath("goes on.png") });
  await press(page, "Show that too");
  await expect(last).toContainText("1.5 s · 36 f");
  await expect(page.locator("[data-goes-on]")).toHaveCount(0);
  const auto = page.getByLabel("The last shot gets longer by itself");
  await auto.click();
  await expect(auto).toBeChecked();
  await expect(last).toContainText("4.5 s · 108 f");
  await long.fill("2s");
  await page.keyboard.press("Enter");
  await expect(last).toContainText("2 s · 48 f");
  await expect(auto).not.toBeChecked();
});
