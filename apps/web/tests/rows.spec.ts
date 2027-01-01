import { expect, type Page, test } from "@playwright/test";
import { call } from "./help/kept.ts";

const BOX = "pl_01kdvdna0ae00800000000000a";
const CAMERA = "pl_01kdvdna0de00800000000000d";
const [FIRST, SECOND] = ["sh_01kdvdna0pe00800000000000p", "sh_01kdvdna0qe00800000000000q"];
const AGAIN = "sh_01kdvdna0re00800000000000r";
const FLICKS = 705_600_000;
/** Shot 1 shows the scene from 0 to 2.5 seconds, and so does the new one after it. */
const LENGTH = 6.5;

const row = (page: Page) => page.locator(`[data-moves="${BOX}"]`);
const marks = (page: Page) => row(page).locator("button[data-moment]");
/** Which moment of the film or the scene each mark says, from the first one on. */
const says = async (page: Page) => {
  const all = await marks(page).evaluateAll((all) => all.map((one) => one.ariaLabel ?? ""));
  return all.map((one) => one.replace(/^.* at /, "")).sort();
};
const point = (page: Page, n: number) =>
  page
    .getByRole("list", { name: "Points" })
    .getByRole("listitem")
    .nth(n - 1);
const arrives = (page: Page, n: number) => point(page, n).getByLabel("Arrives", { exact: true });
const own = async (page: Page) =>
  JSON.parse(await call(page, "motion.legs", { placement: BOX })).points[1].t / FLICKS;

async function open(page: Page) {
  await page.goto("/");
  await expect(page.getByLabel("Open a project folder")).toBeEnabled();
  await page.getByLabel("Open a project folder").setInputFiles("tests/projects/two-shots");
  await expect(page.locator('[data-now-shot^="sh_"]')).toBeVisible();
  await expect.poll(() => says(page)).toEqual(["00:00:00:00", "00:00:02:00", "00:00:04:00"]);
}
test("the first point of a path is pressed beside the arrow that unfolds its row", async ({
  page,
}) => {
  await open(page);
  const first = marks(page).first();
  await first.click();
  await expect(first).toHaveAttribute("aria-pressed", "true");
  await expect(row(page).locator("[aria-expanded]")).toHaveAttribute("aria-expanded", "false");
});

/** The film shows the beginning of the scene twice then. */
async function twice(page: Page) {
  await call(page, "shot.again", { id: AGAIN, shot: FIRST, camera: CAMERA });
  await expect
    .poll(() => says(page))
    .toEqual(["00:00:00:00", "00:00:02:00", "00:00:02:12", "00:00:04:12", "00:00:06:12"]);
}

test("what moves goes along when the shots change places, and says in which it is", async ({
  page,
}, info) => {
  test.setTimeout(60_000);
  await open(page);
  await twice(page);
  await page.getByRole("button", { name: "Is there at 00:00:04:12" }).click();
  await expect(page.locator("[data-now-shot]")).toHaveAttribute("data-now-shot", AGAIN);
  await expect(arrives(page, 2)).toHaveValue("00:00:04:12");
  await expect(point(page, 2)).toContainText("Shots 1 and 2 show this");
  await page.screenshot({ path: info.outputPath("twice.png") });

  await call(page, "shot.reorder", { shot: SECOND, after: null });
  await expect
    .poll(() => says(page))
    .toEqual(["00:00:01:12", "00:00:01:12", "00:00:03:12", "00:00:04:00", "00:00:06:00"]);
  await expect(point(page, 2)).toContainText("Shots 2 and 3 show this");

  // What no shot shows is said to be so long after the nearest one.
  await call(page, "shot.trim", { shot: SECOND, edge: "end", by: -FLICKS });
  await expect(point(page, 3)).toContainText("Not in the film: 1 s after shot 1");
  await expect.poll(() => says(page)).toHaveLength(4);
});

test("a moment is typed and dragged in the time of the film", async ({ page }, info) => {
  test.setTimeout(60_000);
  await open(page);
  await twice(page);
  await page.getByRole("button", { name: "Is there at 00:00:02:00" }).click();
  await expect(arrives(page, 2)).toHaveValue("00:00:02:00");
  // The last shot shows it then, which begins with 2.5 seconds of the scene.
  await arrives(page, 2).fill("5.25s");
  await page.keyboard.press("Alt+Enter");
  await expect.poll(() => own(page)).toBe(2.75);
  await expect(arrives(page, 2)).toHaveValue("00:00:05:06");
  await page.getByRole("button", { name: "Undo", exact: true }).first().click();
  await expect.poll(() => own(page)).toBe(2);

  // A hand goes over the cut at 2.5 seconds, and the shot in which it began goes on for it.
  const mark = page.getByRole("button", { name: "Is there at 00:00:02:00" });
  const box = await mark.boundingBox();
  const wide = (await row(page).boundingBox())?.width ?? 0;
  if (!box) throw new Error("no mark");
  const [x, y] = [box.x + box.width / 2, box.y + box.height / 2];
  const at = (seconds: number) => x + ((seconds - 2) / LENGTH) * wide;
  await page.mouse.move(x, y);
  await page.mouse.down();
  // It begins after four pixels.
  await page.mouse.move(x + 5, y);
  let before = 2;
  for (const seconds of [2.25, 2.5, 2.75, 3, 3.5, 4]) {
    await page.mouse.move(at(seconds), y, { steps: 5 });
    const moment = async () =>
      Number.parseFloat((await arrives(page, 2).getAttribute("title")) ?? "");
    await expect.poll(moment).toBeGreaterThan(before);
    before = seconds - 0.2;
  }
  await page.screenshot({ path: info.outputPath("held.png") });
  await page.mouse.up();
  await expect(page.locator("[data-unsent]")).toHaveCount(0);
  await expect.poll(async () => Math.abs((await own(page)) - 4)).toBeLessThan(0.1);
  const now = await own(page);
  expect(now * 24).toBeCloseTo(Math.round(now * 24), 9);
  await page.getByRole("button", { name: "Undo", exact: true }).first().click();
  await expect.poll(() => own(page)).toBe(2);
});

test("all of a scene is seen in its own time, with what the film shows of it", async ({
  page,
}, info) => {
  await open(page);
  await twice(page);
  await page.getByRole("button", { name: "All of the scene" }).click();
  await expect.poll(() => says(page)).toEqual(["00:00:00:00", "00:00:02:00", "00:00:04:00"]);
  await expect(page.locator("[data-used] > span")).toHaveText(["1", "2", "3"]);
  await page.getByRole("button", { name: "Is there at 00:00:02:00" }).click();
  await expect(page.getByLabel("Timecode", { exact: true })).toHaveValue("00:00:02:00");
  await expect(arrives(page, 2)).toHaveValue("00:00:02:00");
  await page.screenshot({ path: info.outputPath("scene.png") });
  await page.getByRole("button", { name: "Back to the film" }).click();
  await expect.poll(() => says(page)).toHaveLength(5);
});
