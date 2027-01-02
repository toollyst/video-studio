import { expect, known, onlyIn, test } from "./a-app.ts";
import type { Any } from "./a-editor.ts";

/** What was found by using everything there is on the page, repaired or not. */
onlyIn("new");

test("#257 a default that is typed back leaves nothing to bring back", async ({ a }) => {
  await a.openDefaults("editor");
  expect(await a.canResetDefaults()).toBe(false);
  await a.setDefault("editor/lenses", "[24]");
  await expect.poll(() => a.canResetDefaults("editor/lenses")).toBe(true);
  await a.setDefault("editor/lenses", "[18,25,35,50,75,100]");
  await expect.poll(() => a.canResetDefaults("editor/lenses")).toBe(false);
  await expect.poll(() => a.canResetDefaults()).toBe(false);
});

test("#263 two guides of the same ratio: the second stays, or says why not", async ({ a }) => {
  await a.press("Guides");
  await a.pick("Also as", "1.85");
  await a.pick("and as", "1:1");
  expect(await a.choice("and as")).toMatch(/^1:1/);
  const offers = (await a.choices("and as")).some((one) => one.startsWith("1.85"));
  // #263, repaired
  if (offers) await a.pick("and as", "1.85");
  expect(`${await a.choice("and as")} ${await a.says()}`).not.toMatch(/^None\s*$/);
});

test("#271 the first point of a way can be pressed in the timeline", async ({ a, page }) => {
  await a.add("Box", "Red");
  await a.chooseNamed("Red");
  await a.press("Go there");
  await a.choose([0.65, 0.75]);
  await a.choose([0.35, 0.75]);
  await a.key("Enter");
  await expect.poll(async () => (await a.steps()).at(-1)).toBe("motion.drawPath");
  const first = page
    .locator("[data-panel=timeline]")
    .getByRole("button", { name: "Is there at 00:00:00:00", exact: true });
  await expect(first).toHaveCount(1);
  // #271, repaired
  await first.click({ timeout: 3000 });
});

test("#274 each of two markers at the same moment can be pressed", async ({ a, page }) => {
  await a.goTo("join");
  await a.write("Frame", "30");
  const flags = page.locator("[data-marker]");
  for (const count of [1, 2]) {
    await page.getByRole("button", { name: "Add a marker", exact: true }).first().click();
    await expect(flags).toHaveCount(count);
  }
  await flags.nth(1).click({ timeout: 3000 });
  known(274);
  await flags.nth(0).click({ timeout: 3000 });
});

test("#278 a size by which each one differs stays as it was typed", async ({ a }) => {
  await a.goTo("place");
  await a.write("size \u00b1 %", "10");
  expect(await a.read("size \u00b1 %")).toBe("10");
  for (const size of ["7", "14", "28", "55"]) {
    await a.write("size \u00b1 %", size);
    expect(await a.read("size \u00b1 %")).toBe(size);
  }
});

test("#279 Enter answers the question for a color in Find", async ({ a, page }) => {
  await a.add("Box", "Red");
  await a.chooseNamed("Red");
  await page.keyboard.press("Control+k");
  const find = page.getByRole("dialog");
  await find.getByRole("combobox").fill("Change the material of an entity");
  await find.getByRole("option").first().click();
  await find.locator("input[type=color]").fill("#336699");
  await page.keyboard.press("Enter");
  await expect(find).toHaveCount(0);
});

test("#281 Find does not ask for a marker when there is none", async ({ a, page }) => {
  await a.add("Box", "Red");
  await a.chooseNamed("Red");
  // Only what moves can go along with a marker.
  await a.press("Place x over time");
  await page.keyboard.press("Control+k");
  const find = page.getByRole("dialog");
  await find.getByRole("combobox").fill("Go along with a marker");
  const line = find.getByRole("option").and(page.locator('[data-do="motion.goWith"]'));
  await page.waitForTimeout(500);
  // Not offered, switched off, or with a word about it: all of that is right.
  if (!(await line.count()) || (await line.getAttribute("aria-disabled")) === "true") return;
  await line.click();
  await expect(find.getByText("Which marker")).toBeVisible({ timeout: 3000 });
  await expect(find.getByText("0 of 0")).toHaveCount(0);
});

test("#316 of two boxes at the same place the chosen one is pulled", async ({ a, page }) => {
  await a.add("Box", "First");
  await a.add("Box", "Second");
  await a.goTo("place");
  await a.chooseNamed("Second");
  const places = async () => (await a.outline()).placements.slice(-2).map((one: Any) => one.p[0]);
  expect(await places()).toEqual([0, 0]);
  const picture = await page.locator("canvas[data-view=main]").boundingBox();
  if (!picture) throw new Error("there is no picture");
  // Both are seen here, a little below the middle.
  const [x, y] = [picture.x + picture.width / 2, picture.y + picture.height * 0.75];
  await page.mouse.move(x, y);
  // The page asks what is below the mouse.
  await page.waitForTimeout(500);
  await page.mouse.down();
  await page.mouse.move(x + picture.width / 16, y, { steps: 8 });
  await page.mouse.up();
  // #316, repaired.
  await expect.poll(async () => (await places())[1]).toBeGreaterThan(0.1);
  expect((await places())[0]).toBe(0);
  expect(await a.chosen()).toEqual(["Second"]);
});

test("#317 what is said about a turn goes when it is not true any more", async ({ a, page }) => {
  await a.add("Box", "Red");
  await a.chooseNamed("Red");
  await a.press("Go there");
  await a.choose([0.65, 0.75]);
  await a.choose([0.35, 0.75]);
  await a.key("Enter");
  await expect.poll(async () => (await a.steps()).at(-1)).toBe("motion.drawPath");
  await a.write("Frame", "0");
  await a.chooseNamed("Red");
  await a.grab("turn y", [60, 5]);
  const said = page.locator("[data-panel=view]").getByText("turning it does not show");
  await expect(said).toBeVisible();
  await a.pick("Looks", "As placed");
  // #317, repaired.
  await expect(said).toHaveCount(0);
});

test("#320 what a locked layer refuses is said with the name of the thing", async ({ a }) => {
  await a.add("Box", "Red");
  await a.chooseNamed("Red");
  await a.press("Go there");
  await a.choose([0.65, 0.75]);
  await a.choose([0.35, 0.75]);
  await a.key("Enter");
  await expect.poll(async () => (await a.steps()).at(-1)).toBe("motion.drawPath");
  await a.goTo("move");
  await a.chooseNamed("Red");
  await a.press("New layer");
  await a.toggle("Layer 2: Locked");
  await a.press("Clear: stay here");
  await expect.poll(() => a.says()).toContain("is locked");
  // #320, repaired.
  expect(await a.says()).toContain('of "Red"');
});

test.describe("Escape while something is pulled", () => {
  // In a smaller window the panel is as narrow as it can be.
  test.use({ viewport: { width: 1600, height: 1000 } });
  test.beforeEach(({ a }) => a.goTo("join"));
  test("#285 the edge of a panel goes back", async ({ page }) => {
    const edge = page.locator("[data-edge=right]");
    const at = async () => (await edge.boundingBox())?.x ?? Number.NaN;
    const was = await at();
    await page.mouse.move(was + 3, 500);
    await page.mouse.down();
    await page.mouse.move(was + 20, 500);
    await page.mouse.move(was + 43, 500);
    await expect.poll(at).toBeGreaterThan(was + 30);
    await page.keyboard.press("Escape");
    await page.mouse.up();
    known(285);
    await expect.poll(at).toBeCloseTo(was, 0);
  });
  test("#286 the ruler goes back to the moment from before", async ({ a, page }) => {
    await a.write("Frame", "30");
    const ruler = await page.locator("[data-panel=timeline] [data-step]").first().boundingBox();
    if (!ruler) throw new Error("there is no ruler");
    const y = ruler.y + ruler.height / 2;
    await page.mouse.move(ruler.x + 500, y);
    await page.mouse.down();
    await page.mouse.move(ruler.x + 560, y);
    await page.mouse.move(ruler.x + 620, y);
    await expect.poll(() => a.read("Frame")).not.toBe("30");
    await page.keyboard.press("Escape");
    await page.mouse.up();
    known(286);
    await expect.poll(() => a.read("Frame")).toBe("30");
  });
});
