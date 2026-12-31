import { expect, type Page, test } from "@playwright/test";
import { call } from "./help/kept.ts";

const BOX = "pl_01kdvdna0ae00800000000000a";
const FILM = "fi_01kdvdna01e008000000000001";
const CAMERA_B = "pl_01kdvdna0de00800000000000d";
const FIRST = "sh_01kdvdna0pe00800000000000p";
const FLICKS = 705_600_000;

const id = (kind: string, n: number) => `${kind}_${String(n).padStart(26, "0")}`;
const list = (page: Page) => page.getByRole("list", { name: "What moves" });
const mark = (page: Page, at: string) =>
  list(page).getByRole("button", { name: `Is there at ${at}` });
const ruler = (page: Page) => page.locator('.ruler[data-do="play.seek"]');
const wide = (page: Page) => page.locator(".wide").filter({ has: ruler(page) });
const code = (page: Page) => page.getByLabel("Timecode", { exact: true });

/** Where the middle of something is on the page. */
async function middle(of: ReturnType<typeof mark>) {
  await of.scrollIntoViewIfNeeded();
  const box = await of.boundingBox();
  if (!box) throw new Error("it is not there");
  return [box.x + box.width / 2, box.y + box.height / 2] as const;
}
/** How many times as wide it is, once nothing changes any more. */
const times = async (page: Page) => Number((await wide(page).getAttribute("data-times")) ?? 1);

async function open(page: Page) {
  await page.goto("/");
  await expect(page.getByLabel("Open a project folder")).toBeEnabled();
  await page.getByLabel("Open a project folder").setInputFiles("tests/projects/two-shots");
  await expect(page.locator('[data-now-shot^="sh_"]')).toBeVisible();
  await expect(mark(page, "00:00:02:00")).toBeVisible();
}

test("the wheel makes the timeline wider around the mouse, down to one frame", async ({
  page,
}, info) => {
  test.setTimeout(60_000);
  await open(page);
  const [x, y] = await middle(mark(page, "00:00:02:00"));
  await page.mouse.move(x, y);
  await page.keyboard.down("Control");
  let before = 1;
  for (let step = 0; step < 12; step++) {
    await page.mouse.wheel(0, -100);
    await expect.poll(() => times(page)).toBeGreaterThan(before);
    before = await times(page);
    const [now] = await middle(mark(page, "00:00:02:00"));
    expect(Math.abs(now - x)).toBeLessThanOrEqual(1);
  }
  await page.screenshot({ path: info.outputPath("wide.png") });
  // All of it goes along: the shots, the ruler and what moves.
  const lefts = await page.locator(".wide").evaluateAll((all) => all.map((one) => one.scrollLeft));
  expect(new Set(lefts.map(Math.round)).size).toBe(1);
  await expect(page.locator(".ruler span").getByText("00:00:02:00")).toBeVisible();
  for (let step = 0; step < 12; step++) await page.mouse.wheel(0, -100);
  await page.keyboard.up("Control");
  // One frame of 96 is all that is seen then.
  await expect.poll(() => times(page)).toBeCloseTo(96, 3);

  // A wheel alone goes along the time, and Shift+Z shows all of it.
  const left = () => wide(page).evaluate((box) => box.scrollLeft);
  const was = await left();
  const [, up] = await middle(ruler(page));
  await page.mouse.move(x, up);
  await page.mouse.wheel(0, 300);
  await expect.poll(async () => Math.round((await left()) - was)).toBe(300);
  await page.keyboard.press("Shift+Z");
  await expect.poll(() => times(page)).toBe(1);
  await expect(page.getByRole("button", { name: "Full length" })).toBeDisabled();
});

test("a hand on the ruler goes to the frame that is drawn there", async ({ page }) => {
  test.setTimeout(60_000);
  await open(page);
  for (const [from, to] of [
    [0, 4],
    [1.5, 2.5],
    [1.9, 2.2],
  ] as const) {
    const part = { from: from * FLICKS, to: to * FLICKS };
    await call(page, "view.setTimeline", part);
    await expect.poll(() => times(page)).toBeCloseTo(4 / (to - from), 3);
    const [x] = await middle(mark(page, "00:00:02:00"));
    const [, y] = await middle(wide(page));
    await page.mouse.move(x - 100, y);
    await page.mouse.down();
    await page.mouse.move(x, y, { steps: 3 });
    await page.mouse.up();
    await expect(code(page)).toHaveValue("00:00:02:00");
    // The line of what is on screen is there as well.
    const line = await list(page).locator("xpath=following-sibling::i").boundingBox();
    expect(Math.abs((line?.x ?? 0) - x)).toBeLessThanOrEqual(2);
  }
  // All of a frame is that one, up to where the next one begins.
  await call(page, "view.setTimeline", { from: 1.9 * FLICKS, to: 2.4 * FLICKS });
  await expect.poll(() => times(page)).toBeCloseTo(4 / 0.5, 3);
  const box = await wide(page).boundingBox();
  const [begins] = await middle(mark(page, "00:00:02:00"));
  const [, high] = await middle(wide(page));
  for (const part of [0.9, 0.1, 0.6, 0.4]) {
    await page.mouse.click(begins + (part * (box?.width ?? 0)) / 12, high);
    await expect(code(page)).toHaveValue("00:00:02:00");
  }
  await call(page, "view.setTimeline", { from: 1.9 * FLICKS, to: 2.2 * FLICKS });
  // Whoever goes on goes along with the picture.
  for (let step = 0; step < 8; step++) await page.keyboard.press("ArrowRight");
  await expect(code(page)).toHaveValue("00:00:02:08");
  await expect.poll(() => times(page)).toBeCloseTo(4 / 0.3, 3);
  const line = await list(page).locator("xpath=following-sibling::i").boundingBox();
  const seen = await wide(page).boundingBox();
  if (!line || !seen) throw new Error("nothing is seen");
  expect(line.x).toBeGreaterThanOrEqual(seen.x);
  expect(line.x).toBeLessThanOrEqual(seen.x + seen.width);
});

test("a mark is dragged by one frame where a frame is wide, and the shots are cut there", async ({
  page,
}) => {
  test.setTimeout(60_000);
  await open(page);
  await call(page, "view.setTimeline", { from: 1.9 * FLICKS, to: 2.4 * FLICKS });
  const [x, y] = await middle(mark(page, "00:00:02:00"));
  const frame = ((await wide(page).boundingBox())?.width ?? 0) / 12;
  await page.mouse.move(x, y);
  await page.mouse.down();
  await page.mouse.move(x + 5, y);
  await page.mouse.move(x + 4 + frame, y, { steps: 4 });
  await page.mouse.up();
  await expect(mark(page, "00:00:02:01")).toBeVisible();

  // The end of the first shot is at 2.5 seconds. It goes back by three frames.
  await call(page, "view.setTimeline", { from: 2.2 * FLICKS, to: 2.7 * FLICKS });
  const joint = page.locator(`[data-joint="${FIRST}"]`);
  const [cut, high] = await middle(joint);
  await page.mouse.move(cut, high);
  await page.mouse.down();
  await page.mouse.move(cut - 3 * frame, high, { steps: 6 });
  await page.mouse.up();
  await expect
    .poll(
      async () => JSON.parse(await call(page, "film.frames", { film: FILM })).shots?.[0]?.frames,
    )
    .toBe(57);
  const [now] = await middle(joint);
  expect(Math.abs(now - (cut - 3 * frame))).toBeLessThanOrEqual(2);
});

test("of five hundred that move only those that are seen are there, and a hand moves them", async ({
  page,
}, info) => {
  test.setTimeout(120_000);
  await open(page);
  const args = { placements: [BOX], times: 499, by: [0, 0, 1], seed: id("sd", 99) };
  const said = await call(page, "placement.duplicate", args);
  expect(said).toContain("changed");
  await expect(page.locator(".rows")).toHaveAttribute("data-moving", /^50\d$/);
  const rows = list(page).getByRole("listitem");
  const box = page.locator(".wide.list");
  expect(await rows.count()).toBeLessThanOrEqual(11 + 4);
  await box.evaluate((box) => box.scrollTo({ top: 300 * 18 }));
  // The first one that is seen is the three hundred and first.
  await expect
    .poll(() => rows.evaluateAll((all) => all.map((one) => (one as HTMLElement).offsetTop / 18)))
    .toContain(300);
  expect(await rows.count()).toBeLessThanOrEqual(11 + 4);
  await page.screenshot({ path: info.outputPath("many.png") });

  // How long the page works for one step of the wheel.
  const [x, y] = await middle(rows.nth(5));
  await page.mouse.move(x, y);
  const took = await page.evaluate(async () => {
    const box = document.querySelector(".wide.list") as HTMLElement;
    const { left, width, top } = box.getBoundingClientRect();
    const all: number[] = [];
    for (let n = 0; n < 40; n++) {
      const [clientX, clientY] = [left + width / 2, top + 20];
      const deltaY = n % 2 ? 60 : -80;
      const how = { deltaY, clientX, clientY, ctrlKey: true, bubbles: true, cancelable: true };
      const before = box.dataset.times;
      const begins = performance.now();
      box.dispatchEvent(new WheelEvent("wheel", how));
      while (box.dataset.times === before) {
        const { port1, port2 } = new MessageChannel();
        await new Promise((done) => {
          port1.onmessage = done;
          port2.postMessage(0);
        });
        if (performance.now() - begins > 1000) throw new Error("it did not get wider");
      }
      box.getBoundingClientRect();
      all.push(performance.now() - begins);
      await new Promise(requestAnimationFrame);
    }
    return all.sort((a, b) => a - b)[20] ?? 0;
  });
  info.annotations.push({ type: "one step of the wheel", description: `${took.toFixed(1)} ms` });

  const names = () =>
    rows.evaluateAll((all) =>
      all
        .toSorted((a, b) => (a as HTMLElement).offsetTop - (b as HTMLElement).offsetTop)
        .map((one) => (one as HTMLElement).dataset.moves),
    );
  await page.keyboard.press("Shift+Z");
  const before = await names();
  const held = rows.nth(4).getByRole("button", { name: /^Choose what moves/ });
  const moves = await rows.nth(4).getAttribute("data-moves");
  const [nameX, nameY] = await middle(held);
  await page.mouse.move(nameX, nameY);
  await page.mouse.down();
  await page.mouse.move(nameX, nameY + 2 * 18 + 9, { steps: 5 });
  await expect(page.locator(".rows [data-drop]")).toBeVisible();
  await page.mouse.up();
  await expect
    .poll(async () => (await names()).indexOf(moves ?? ""))
    .toBe(before.indexOf(moves ?? "") + 2);
});

test("one row says what the camera of each shot does", async ({ page }) => {
  await open(page);
  const cameras = page.getByRole("list", { name: "Cameras" });
  const of = async () =>
    cameras.locator("[data-moment]").evaluateAll((all) => all.map((one) => one.ariaLabel));
  for (const [t, x] of [
    [2.5, 0],
    [3.5, 1],
  ] as const) {
    const ids = {
      take: id("tk", 1),
      layer: id("ly", 1),
      point: id("pt", x + 1),
      start: id("pt", 9),
    };
    const args = { placement: CAMERA_B, t: t * FLICKS, p: [x, 2, 9], ...ids };
    expect(await call(page, "motion.setPointAt", args)).toContain("changed");
  }
  await expect.poll(of).toEqual(["Is there at 00:00:02:12", "Is there at 00:00:03:12"]);
  await call(page, "shot.reorder", { shot: FIRST, after: "sh_01kdvdna0qe00800000000000q" });
  await expect.poll(of).toEqual(["Is there at 00:00:00:00", "Is there at 00:00:01:00"]);
});
