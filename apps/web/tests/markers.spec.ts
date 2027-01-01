import { expect, type Page, test } from "@playwright/test";
import { call } from "./help/kept.ts";

const BOX = "pl_01kdvdna0ae00800000000000a";
const FILM = "fi_01kdvdna01e008000000000001";
const SECOND = 705_600_000;

type Marker = { marker: string; name: string; to: string; at: number[]; t: number | null };
type Point = { t: number };

const flag = (page: Page, name: string) => page.locator(".flags").getByRole("button", { name });
const panel = (page: Page) => page.locator("[data-panel=markers]");
const press = (page: Page, name: string) => page.getByRole("button", { name, exact: true }).click();
const undo = (page: Page) => press(page, "Undo");
const list = (page: Page, name: string) => page.getByRole("combobox", { name, exact: true });
const field = (page: Page, name: string) => page.getByLabel(name, { exact: true });

/** What each is called, what it goes along with, and when it is seen, in seconds of the film. */
async function markers(page: Page) {
  const { markers } = JSON.parse(await call(page, "film.markers", { film: FILM }));
  return markers.map(({ name, to, at }: Marker) => [name, to, ...at.map((t) => t / SECOND)]);
}
async function times(page: Page): Promise<number[]> {
  const { points } = JSON.parse(await call(page, "motion.legs", { placement: BOX }));
  return points.map(({ t }: Point) => t / SECOND);
}

async function open(page: Page) {
  await page.goto("/");
  await expect(page.getByLabel("Open a project folder")).toBeEnabled();
  await page.getByLabel("Open a project folder").setInputFiles("tests/projects/two-shots");
  await expect(page.locator('[data-now-shot^="sh_"]')).toBeVisible();
  await page.locator("[data-room=move]").click();
  await expect(page.locator(`[data-moves="${BOX}"] [data-bar]`)).toHaveCount(1);
}
async function toFrame(page: Page, n: number) {
  await field(page, "Frame").fill(String(n));
  await field(page, "Frame").press("Enter");
  await field(page, "Frame").blur();
}
/** Takes something so many seconds of the film to the side. */
async function drag(page: Page, name: string, seconds: number) {
  await flag(page, name).scrollIntoViewIfNeeded();
  const [box, all] = [
    await flag(page, name).boundingBox(),
    await page.locator(".flags").first().boundingBox(),
  ];
  if (!box || !all) throw new Error("it is not there");
  const [x, y, by] = [box.x + 8, box.y + 8, (all.width / 4) * seconds];
  await page.mouse.move(x, y);
  await page.mouse.down();
  await page.mouse.move(x + 5 * Math.sign(by), y);
  await page.mouse.move(x + by, y, { steps: 5 });
  await page.mouse.up();
}

test("a moment gets a name, is taken elsewhere, and goes along with its shot", async ({
  page,
}, info) => {
  test.setTimeout(90_000);
  await open(page);
  await toFrame(page, 72);
  await page.keyboard.press("m");
  await expect(flag(page, "Marker 1")).toHaveAttribute("aria-pressed", "true");
  await expect.poll(() => markers(page)).toEqual([["Marker 1", "film", 3]]);
  await field(page, "Marker name").fill("Boom");
  await field(page, "Marker name").press("Enter");
  await expect(flag(page, "Boom")).toBeVisible();

  // It meets the cut, and one step takes it back.
  await drag(page, "Boom", -0.48);
  await expect.poll(() => markers(page)).toEqual([["Boom", "film", 2.5]]);
  await undo(page);
  await expect.poll(() => markers(page)).toEqual([["Boom", "film", 3]]);

  // The end of a shot meets it too.
  const joint = await page.locator("[data-joint]").boundingBox();
  const strip = await page.locator(".flags").boundingBox();
  if (!joint || !strip) throw new Error("it is not there");
  const [x, y] = [joint.x + joint.width / 2, joint.y + joint.height / 2];
  await page.mouse.move(x, y);
  await page.mouse.down();
  await page.mouse.move(x + 6, y);
  await page.mouse.move(x + strip.width / 8 + 5, y, { steps: 5 });
  await page.mouse.up();
  const starts = async () => {
    const said = JSON.parse(await call(page, "film.frames", { film: FILM }));
    return said.shots.map(({ first }: { first: number }) => first);
  };
  await expect.poll(starts).toEqual([0, 72]);
  await undo(page);
  await expect.poll(starts).toEqual([0, 60]);

  // What belongs to a shot goes where that goes.
  await list(page, "Goes along with").selectOption("shot");
  await expect.poll(() => markers(page)).toEqual([["Boom", "shot", 3]]);
  await page.screenshot({ path: info.outputPath("shot.png") });
  await call(page, "shot.trim", {
    shot: "sh_01kdvdna0pe00800000000000p",
    edge: "end",
    by: -SECOND,
  });
  await expect.poll(() => markers(page)).toEqual([["Boom", "shot", 2]]);
  await call(page, "shot.delete", { shot: "sh_01kdvdna0qe00800000000000q" });
  await expect(panel(page)).toContainText("Lost its place");
  await expect(flag(page, "Boom")).toHaveCount(0);
  await panel(page).getByRole("button", { name: "Boom" }).click();
  // The list says none of them, so that the one from before can be chosen again.
  await expect(list(page, "Goes along with")).toHaveValue("gone");
  await list(page, "Goes along with").selectOption("shot");
  await expect(panel(page)).not.toContainText("Lost its place");

  await panel(page).getByRole("button", { name: "Boom" }).click();
  await page.keyboard.press("Delete");
  await expect(panel(page).getByRole("button", { name: "Boom" })).toHaveCount(0);
  expect(await markers(page)).toEqual([]);
});

test("a point goes along with a marker of its scene", async ({ page }, info) => {
  test.setTimeout(90_000);
  await open(page);
  await toFrame(page, 48);
  await page.locator(`[data-moves="${BOX}"]`).getByText("Box").click();
  await page.keyboard.press("m");
  await expect.poll(() => markers(page)).toEqual([["Marker 1", "scene", 2]]);

  await page.locator(`[data-moves="${BOX}"]`).getByText("Box").click();
  await press(page, "Choose point 2");
  await list(page, "Goes with").selectOption({ label: "Marker 1" });
  await page.screenshot({ path: info.outputPath("goes.png") });
  await drag(page, "Marker 1", -0.75);
  await expect.poll(() => times(page)).toEqual([0, 1.25, 4]);
  await undo(page);
  await expect.poll(() => times(page)).toEqual([0, 2, 4]);
  // As far as the next point lets it, and not to where the hand was heard last.
  await drag(page, "Marker 1", -2.1);
  await expect.poll(async () => (await times(page))[1]).toBeLessThan(0.01);
  await undo(page);
  await expect.poll(() => times(page)).toEqual([0, 2, 4]);

  // Seen alone, the scene has the same one in its own time.
  await press(page, "All of the scene");
  await expect(flag(page, "Marker 1")).toBeVisible();
  await drag(page, "Marker 1", 0.75);
  await expect.poll(() => times(page)).toEqual([0, 2.75, 4]);
  // Without any marker it stays where it is.
  await panel(page).getByRole("button", { name: "Marker 1" }).click();
  await press(page, "Delete the marker");
  await expect(flag(page, "Marker 1")).toHaveCount(0);
  expect(await times(page)).toEqual([0, 2.75, 4]);
});
