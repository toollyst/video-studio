import { expect, type Page, test } from "@playwright/test";

// The picture has room for exactly 960 × 540 then.
test.use({ viewport: { width: 1601, height: 1200 } });

let errors: string[] = [];
test.beforeEach(({ page }) => {
  errors = [];
  page.on("pageerror", (error) => errors.push(error.message));
  page.on("console", (message) => message.type() === "error" && errors.push(message.text()));
});
test.afterEach(() => expect(errors).toEqual([]));

const rows = (page: Page) =>
  page.getByRole("tree", { name: "In this scene" }).locator("[aria-selected]");
const row = (page: Page, name: string) => rows(page).filter({ hasText: name });
const now = (page: Page) => page.locator("[data-now]").first();
const canvas = (page: Page) => page.locator("[data-panel=view] canvas");
const depth = (page: Page, name: string) => row(page, name).getAttribute("aria-level");

/** What is on screen, once nothing changes there any more. */
async function picture(page: Page): Promise<string> {
  let last = "";
  await expect(async () => {
    const before = last;
    last = (await canvas(page).screenshot()).toString("base64");
    expect(last === before).toBe(true);
  }).toPass();
  return last;
}

/** The same without the way of the ball, which is seen as long as it is chosen. */
async function without(page: Page): Promise<string> {
  await row(page, "Floor").click();
  await expect(row(page, "Floor")).toHaveAttribute("aria-selected", "true");
  const is = await picture(page);
  await row(page, "Ball").click();
  await expect(now(page)).toContainText("m/s");
  return is;
}

/** Where it is at the time that is on screen. */
const place = async (page: Page) =>
  (await now(page).textContent())
    ?.match(/-?\d+\.\d\d/g)
    ?.slice(0, 3)
    .map(Number) ?? [];

/** Opens the two shots, and chooses the ball. */
async function open(page: Page) {
  await page.goto("/");
  await expect(page.getByLabel("Open a project folder")).toBeEnabled();
  await page.getByLabel("Open a project folder").setInputFiles("tests/projects/two-shots");
  await expect(page.locator('[data-do="play.toggle"]')).toHaveText("Play");
  await expect(page.locator('[data-now-shot^="sh_"]')).toBeVisible();
  await row(page, "Ball").click();
  await expect(now(page)).toContainText("m/s");
}

test("a ball goes along with the box it was dragged to, and is let go again", async ({
  page,
}, info) => {
  await open(page);
  const [first, stood] = [await without(page), await place(page)];

  // Nothing jumps when it is attached.
  await row(page, "Ball").dragTo(row(page, "Box"));
  await expect.poll(() => depth(page, "Ball")).toBe("3");
  await expect(rows(page)).toHaveText([/Box/, /Ball/, /Camera A/, /Camera B/, /Floor/]);
  await expect(page.getByText("Attached to Box")).toBeVisible();
  await expect(page.getByText("In 001 inside Box")).toBeVisible();
  expect(await place(page)).toEqual(stood);
  expect(await without(page)).toBe(first);

  // A second later both are somewhere else.
  await page.getByLabel("Frame", { exact: true }).fill("24");
  await expect.poll(async () => Math.abs(((await place(page))[0] ?? 0) - 3)).toBeGreaterThan(1);
  await row(page, "Floor").click();
  const seen = await canvas(page).boundingBox();
  if (!seen) throw new Error("there is no picture");
  const at: [number, number] = [seen.x + seen.width * 0.92, seen.y + seen.height * 0.63];
  await page.mouse.click(...at);
  await expect(row(page, "Ball")).toHaveAttribute("aria-selected", "true");
  await page.screenshot({ path: info.outputPath("attached.png") });

  // It goes where the hand lets go of it, although it is inside of something that is turned.
  await page.mouse.move(...at);
  await page.mouse.down();
  const to: [number, number] = [at[0] - 90, at[1] + 12];
  await page.mouse.move(...to, { steps: 5 });
  await expect(page.locator("[data-hand]")).toBeVisible();
  await page.mouse.up();
  await expect(page.locator("[data-hand]")).toHaveCount(0);
  await row(page, "Floor").click();
  await page.mouse.click(...to);
  await expect(row(page, "Ball")).toHaveAttribute("aria-selected", "true");
  const placed = await place(page);

  // The box cannot go along with what goes along with it.
  await row(page, "Box").dragTo(row(page, "Ball"));
  await expect(page.getByText(/Box.*→.*Ball.*→.*Box.* wait for each other/)).toBeVisible();
  expect(await depth(page, "Box")).toBe("2");

  const attached = await without(page);
  const box = await row(page, "Ball").boundingBox();
  await row(page, "Ball").hover();
  await page.mouse.down();
  await page.mouse.move((box?.x ?? 0) + 30, (box?.y ?? 0) - 8, { steps: 3 });
  const out = page.getByText("Drop here to detach");
  await out.hover();
  await page.mouse.up();
  await expect.poll(() => depth(page, "Ball")).toBe("2");
  await expect(page.getByText("Attached to Box")).toHaveCount(0);
  expect(await place(page)).toEqual(placed);
  expect(await without(page)).toBe(attached);
  await page.keyboard.press("Control+z");
  await expect.poll(() => depth(page, "Ball")).toBe("3");
  expect(await place(page)).toEqual(placed);
});

test("what goes along with something that is dragged too goes as far as that", async ({
  page,
}, info) => {
  await open(page);
  await row(page, "Ball").dragTo(row(page, "Box"));
  await expect.poll(() => depth(page, "Ball")).toBe("3");
  await page.getByLabel("Frame", { exact: true }).fill("24");
  const of = async (name: string) => {
    await row(page, name).click();
    await expect(row(page, name)).toHaveAttribute("aria-selected", "true");
    await picture(page);
    return place(page);
  };
  const was = [await of("Ball"), await of("Box")];
  await row(page, "Ball").click({ modifiers: ["Control"] });
  await expect(row(page, "Ball")).toHaveAttribute("aria-selected", "true");
  const seen = await canvas(page).boundingBox();
  if (!seen) throw new Error("there is no picture");
  const at: [number, number] = [seen.x + seen.width * 0.92, seen.y + seen.height * 0.63];
  await page.mouse.move(...at);
  // The whole path of the box, so that this is turned as before.
  await page.keyboard.down("Shift");
  await page.mouse.down();
  await page.mouse.move(at[0] - 80, at[1] + 20, { steps: 5 });
  await expect(page.locator("[data-hand]")).toBeVisible();
  await page.screenshot({ path: info.outputPath("two.png") });
  await page.mouse.up();
  await page.keyboard.up("Shift");
  await expect(page.locator("[data-hand]")).toHaveCount(0);
  const is = [await of("Ball"), await of("Box")];
  const [ball, box] = is.map((p, which) => p.map((x, i) => x - (was[which]?.[i] ?? 0)));
  expect(Math.hypot(...(box ?? []))).toBeGreaterThan(0.5);
  for (const i of [0, 1, 2]) expect(ball?.[i]).toBeCloseTo(box?.[i] ?? 9e9, 1);
});
