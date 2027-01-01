import { expect, type Page, test } from "@playwright/test";
import { listen } from "./help/film.ts";
import { call } from "./help/kept.ts";

test.use({ viewport: { width: 1601, height: 1600 } });

listen();

const CAMERA = "pl_01kdvdna0ce00800000000000c";
const BOX = "pl_01kdvdna0ae00800000000000a";
const SECOND = 705_600_000;
const id = (kind: string, n: number) => `${kind}_${String(n).padStart(26, "0")}`;

const field = (page: Page, name: string) => page.getByLabel(name, { exact: true });
const press = (page: Page, name: string) => page.getByRole("button", { name, exact: true }).click();
async function enter(page: Page, name: string, text: string) {
  await field(page, name).fill(text);
  await field(page, name).press("Enter");
}
async function open(page: Page, name: string) {
  await page.goto("/");
  await expect(field(page, "Open a project folder")).toBeEnabled();
  await field(page, "Open a project folder").setInputFiles("tests/projects/two-shots");
  await expect(page.locator('[data-do="play.toggle"]')).toHaveText("Play");
  const list = page.getByRole("tree", { name: "In this scene" }).locator("[aria-selected]");
  await list.filter({ hasText: name }).first().click();
}
/** Does it, and it is done. */
async function done(page: Page, name: string, args: object) {
  expect(await call(page, name, args)).toMatch(/^Done: [1-9]/);
}
const facing = (page: Page) => page.locator("[data-facing]");

test("the arm is that of the chosen layer, and what covers it is said", async ({ page }) => {
  await open(page, "Camera A");
  await enter(page, "Arm length m", "1");
  await expect(field(page, "Arm length m")).toHaveValue("1");
  await press(page, "New layer");
  await expect(page.locator("[data-into]")).toContainText("Layer 2");
  // Nothing of the new one is said yet, so the one below is seen.
  const arm = page.locator("[data-level=arm]");
  await expect(arm).toContainText("Layer 1: arm, length 1 m");
  const to = { placement: CAMERA, layer: await chosen(page), mode: "over" };
  await call(page, "layer.convert", to);
  await enter(page, "Arm length m", "3");
  await expect(field(page, "Arm length m")).toHaveValue("3");
  await expect(arm.locator("[data-seen-instead]")).toHaveCount(0);

  await press(page, "Layer 1");
  await expect(field(page, "Arm length m")).toHaveValue("1");
  await expect(arm).toContainText("a layer above says it Layer 2: arm, length 3 m");
  await enter(page, "Arm length m", "2");
  await press(page, "Layer 2");
  await expect(field(page, "Arm length m")).toHaveValue("3");
  await press(page, "Layer 1");
  await expect(field(page, "Arm length m")).toHaveValue("2");
});

const chosen = async (page: Page) =>
  (await page.locator("[data-into]").getAttribute("data-into")) ?? "";

test("however soon the next layer comes, it has its own name", async ({ page }) => {
  await open(page, "Camera A");
  // Before anybody can know what the first one did.
  await page.getByRole("button", { name: "New layer" }).evaluate((button: HTMLButtonElement) => {
    for (const _ of [1, 2, 3]) button.click();
  });
  const names = page.locator("[data-layer] strong");
  await expect(names).toHaveText(["Layer 3", "Layer 2", "Layer 1"]);
});

test("a button that moves away while it is held down is pressed all the same", async ({ page }) => {
  await open(page, "Camera A");
  await field(page, "Arm length m").click();
  await page.keyboard.type("1");
  const button = page.getByRole("button", { name: "New layer" });
  await button.scrollIntoViewIfNeeded();
  const { x = 0, y = 0, width = 0, height = 0 } = (await button.boundingBox()) ?? {};
  const [midX, midY] = [x + width / 2, y + height / 2];
  await page.mouse.move(midX, midY);
  await page.mouse.down();
  const names = page.locator("[data-layer] strong");
  await expect(names).toHaveText(["Layer 1"]);
  await page.mouse.up();
  await expect(names).toHaveText(["Layer 2", "Layer 1"]);
  // Who takes the mouse away before letting go did not want it.
  await button.hover();
  await page.mouse.down();
  await page.mouse.move(midX, 5);
  await page.mouse.up();
  await page.waitForTimeout(300);
  await expect(names).toHaveText(["Layer 2", "Layer 1"]);
});

test("a covered number shows what its layer says", async ({ page }) => {
  await open(page, "Camera A");
  const lens = field(page, "Lens");
  await field(page, "Lens over time").click();
  await lens.last().fill("50");
  await lens.last().press("Enter");
  await press(page, "New layer");
  await expect(page.locator("[data-into]")).toContainText("Layer 2");
  const to = { placement: CAMERA, layer: await chosen(page), mode: "over" };
  await call(page, "layer.convert", to);
  await field(page, "Lens over time").click();
  await lens.last().fill("80");
  await lens.last().press("Enter");
  await expect(lens.last()).toHaveValue(/^80/);
  await press(page, "Layer 1");
  await expect(lens.last()).toHaveValue(/^50/);
  const row = page.locator('[data-field="body.lens"]');
  await expect(row.locator("[data-covered-by]")).toHaveText("Layer 2 covers it: 80");
  // It is taken all the same, and is seen as soon as the other one is off.
  await lens.last().fill("35");
  await lens.last().press("Enter");
  await expect(lens.last()).toHaveValue(/^35/);
  await field(page, "Layer 2: On").click();
  await expect(row.locator("[data-covered-by]")).toHaveCount(0);
  await expect(lens.last()).toHaveValue(/^35/);
});

test("whoever turns a camera whose head looks at something is told", async ({ page }) => {
  await open(page, "Camera A");
  await expect(facing(page)).not.toContainText("does not show");
  const head = page.locator("[data-level=head]");
  await head.getByRole("combobox", { name: "Look at" }).selectOption({ label: "Box" });
  await expect(facing(page)).toContainText("Its head looks at Box: turning it does not show");
  await enter(page, "turn y", "40");
  await expect(facing(page)).toContainText("Its head looks at Box: turning it does not show");
  await head.getByRole("combobox", { name: "Look at" }).selectOption("turn");
  await expect(facing(page)).not.toContainText("does not show");
});

test("a layer that says nothing about where it looks says so", async ({ page }) => {
  await open(page, "Box");
  const looks = page.getByRole("combobox", { name: "Looks", exact: true });
  await expect(looks).toHaveValue("along");
  await press(page, "New layer");
  await expect(page.locator("[data-into]")).toContainText("Layer 2");
  await expect(looks.locator("option:checked")).toHaveText("Nothing in this layer");
  await expect(facing(page)).toContainText("Where it goes, from Layer 1");
  await press(page, "Layer 1");
  await expect(looks.locator("option:checked")).toHaveText("Where it goes");
  await expect(facing(page).locator("[data-covered-by]")).toHaveCount(0);
  // Without any of them it looks as it was placed.
  await looks.selectOption("stand");
  await expect(looks.locator("option:checked")).toHaveText("As placed");
});

test("a photo is said to be in the place of the color that changes", async ({ page }) => {
  await open(page, "Box");
  const surface = page.getByRole("group", { name: "Surface" });
  const chooses = page.waitForEvent("filechooser");
  await surface.getByRole("button", { name: "Picture for base_color" }).click();
  await (await chooses).setFiles("tests/pictures/bricks-color.png");
  const row = page.locator('[data-field="materials.main.base.base_color"]');
  await expect(row).toContainText("the picture is in its place");
  await field(page, "Color over time").click();
  await expect(field(page, "Color over time")).toBeChecked();
  await expect(row).toContainText("the picture is in its place");
  // It can still be taken away there.
  await expect(surface).toContainText("bricks-color.png 256 × 256");
});

test("the points of a layer that adds are marked, listed and pulled", async ({ page }) => {
  await open(page, "Box");
  await press(page, "New layer");
  await expect(page.locator("[data-into]")).toContainText("Layer 2");
  const into = await chosen(page);
  const points = page.getByRole("list", { name: "Points" }).getByRole("listitem");
  const marks = page.locator("[data-panel=view] [data-point]");
  for (const [n, p] of [
    [0, [0, 0, 0]],
    [24, [1, 1, 0]],
    [48, [0, 2, 0]],
  ] as const) {
    const ids = { point: id("pt", n + 1), start: id("pt", 99), take: id("tk", 1), layer: into };
    const at = { placement: BOX, into, t: (n / 24) * SECOND, p };
    await done(page, "motion.setPointAt", { ...at, ...ids });
  }
  await expect(points).toHaveCount(3);
  await expect(page.getByText("is only what this layer adds")).toBeVisible();
  await expect(marks).toHaveCount(3);
  // It is where the box is then, with all layers.
  await enter(page, "Frame", "24");
  const seen = () => page.locator(`[data-now="${BOX}"]`).textContent();
  const numbers = async () =>
    (await seen())
      ?.match(/-?\d+\.\d\d/g)
      ?.slice(0, 3)
      .map(Number) ?? [];
  const middle = async (css: string) => {
    const box = await page.locator(`[data-panel=view] ${css}`).first().boundingBox();
    return box ? [box.x + box.width / 2, box.y + box.height / 2] : [0, 0];
  };
  await expect(page.locator("[data-panel=view] [data-dot]")).toHaveCount(1);
  const away = async () => {
    const [dot, mark] = [await middle("[data-dot]"), await middle("[data-point] rect >> nth=1")];
    return Math.hypot((dot[0] ?? 0) - (mark[0] ?? 0), (dot[1] ?? 0) - (mark[1] ?? 0));
  };
  await expect.poll(away).toBeLessThan(2);

  // As far as the hand goes, the box goes at that moment, and so does the mark.
  const before = await numbers();
  await enter(page, "Frame", "0");
  await expect.poll(away).toBeGreaterThan(20);
  const [x = 0, y = 0] = await middle("[data-point] rect >> nth=1");
  await page.mouse.move(x, y);
  await page.mouse.down();
  await page.mouse.move(x + 60, y, { steps: 4 });
  await page.mouse.up();
  await expect(page.locator("[data-hand]")).toHaveCount(0);
  const missed = async () => {
    const [there = 0, high = 0] = await middle("[data-point] rect >> nth=1");
    return Math.hypot(there - x - 60, high - y);
  };
  await expect.poll(missed).toBeLessThan(2);
  await enter(page, "Frame", "24");
  await expect.poll(async () => (await numbers())[0]).toBeGreaterThan((before[0] ?? 9e9) + 0.5);
  await expect.poll(away).toBeLessThan(2);
  await expect(points).toHaveCount(3);
});
