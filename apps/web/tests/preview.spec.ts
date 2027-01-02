import { expect, type Page, test } from "@playwright/test";
import { hash, howMany, listen } from "./help/film.ts";
import { call } from "./help/kept.ts";
import { LINES, still } from "./help/still.ts";

listen();
test.use({ viewport: { width: 1600, height: 1200 } });

const [A, B] = ["pl_01kdvdna0ce00800000000000c", "pl_01kdvdna0de00800000000000d"];
const [FIRST, SECOND] = ["sh_01kdvdna0pe00800000000000p", "sh_01kdvdna0qe00800000000000q"];
const history = (page: Page) => page.getByRole("list", { name: "History" }).getByRole("listitem");
const field = (page: Page, name: string) => page.getByLabel(name, { exact: true });
const press = (page: Page, name: string) => page.getByRole("button", { name, exact: true }).click();
const line = (page: Page) => page.locator("[data-seeing]");
const cameras = (page: Page) => page.getByRole("list", { name: "Cameras" });
const camera = (page: Page, id: string) =>
  cameras(page).getByRole("button", { name: id === A ? "1 Camera A" : "2 Camera B" });
const big = (page: Page) => page.locator("[data-panel=view] canvas[data-what=filmed]");
/** What the big picture shows, without what lies on it: that can grow when a later part comes. */
const seen = async (page: Page) => hash(await still(big(page), LINES));
const goTo = async (page: Page, frame: string, shot: string) => {
  await field(page, "Frame").fill(frame);
  await page.keyboard.press("Enter");
  await expect(page.locator("[data-now-shot]")).toHaveAttribute("data-now-shot", shot);
};

async function open(page: Page, room: string) {
  await page.goto("/");
  await expect(field(page, "Open a project folder")).toBeEnabled();
  await field(page, "Open a project folder").setInputFiles("tests/projects/two-shots");
  await expect(page.locator('[data-now-shot^="sh_"]')).toBeVisible();
  await page.locator(`[data-room=${room}]`).click();
}

test("another camera shows the same moment of the film, and takes the shot when told to", async ({
  page,
}, info) => {
  test.setTimeout(90_000);
  await open(page, "shoot");
  await goTo(page, "30", FIRST);
  await expect(line(page)).toHaveText("Film · shot 1 · Camera A");
  const own = await seen(page);
  await camera(page, B).click();
  await expect(line(page)).toContainText("Preview of Camera B · shot 1 is taken with Camera A");
  await expect(field(page, "Frame")).toHaveValue("30");
  await expect.poll(() => seen(page)).not.toBe(own);
  const other = await seen(page);
  // Each camera has its own small picture of this moment.
  const small = cameras(page).locator("canvas");
  await expect(small).toHaveCount(2);
  for (const n of [0, 1]) await expect(small.nth(n)).not.toHaveAttribute("data-drawn", "0");
  await page.screenshot({ path: info.outputPath("preview.png") });

  // In the next shot this one is the camera of the film.
  await goTo(page, "70", SECOND);
  await expect(line(page)).toHaveText("Film · shot 2 · Camera B");
  await goTo(page, "30", FIRST);
  await expect(line(page)).toHaveText("Film · shot 1 · Camera A");
  await expect.poll(() => seen(page)).toBe(own);

  await camera(page, B).click();
  await press(page, "Back to the film");
  await expect.poll(() => seen(page)).toBe(own);
  await camera(page, B).click();
  await press(page, "Use it in this shot");
  await expect(line(page)).toHaveText("Film · shot 1 · Camera B");
  await expect.poll(() => seen(page)).toBe(other);
});

test("looking through cameras changes nothing, and what plays is always the film", async ({
  page,
}) => {
  test.setTimeout(120_000);
  await open(page, "shoot");
  await goTo(page, "2", FIRST);
  const steps = await howMany(history(page));
  await page.evaluate(async () => {
    const all = [...document.querySelectorAll<HTMLElement>("[data-panel=cameras] [aria-pressed]")];
    for (let n = 0; n < 1000; n++) {
      all[n % all.length]?.click();
      if (n % 10 === 0) await new Promise((done) => requestAnimationFrame(done));
    }
  });
  await camera(page, A).click();
  await expect(line(page)).toHaveText("Film · shot 1 · Camera A");
  await expect(history(page)).toHaveCount(steps);

  const wrong = await page.evaluate(async () => {
    const of = (css: string) => document.querySelector<HTMLElement>(css);
    const until = async (is: () => boolean) => {
      for (let n = 0; n < 600 && !is(); n++) await new Promise((d) => requestAnimationFrame(d));
      return is();
    };
    const all = () => [...document.querySelectorAll<HTMLElement>("[data-panel=cameras] li button")];
    const says = () => of("[data-seeing]")?.textContent ?? "";
    const play = () => of('[data-do="play.toggle"]');
    let wrong = 0;
    for (let n = 0; n < 100; n++) {
      const [first, second] = all();
      const other = says().includes("Camera A") ? second : first;
      other?.click();
      if (!(await until(() => says().includes("Preview of")))) wrong++;
      play()?.click();
      if (!(await until(() => says().startsWith("Film") && play()?.textContent !== "Play")))
        wrong++;
      const shot = says().includes("shot 1") ? "Camera A" : "Camera B";
      if (!says().endsWith(shot)) wrong++;
      play()?.click();
      if (!(await until(() => play()?.textContent === "Play"))) wrong++;
    }
    return wrong;
  });
  expect(wrong).toBe(0);
  // Pressed while it plays, one press is enough: it stops, and that camera is seen.
  for (const n of [1, 2, 3]) {
    await page.locator('[data-do="play.toggle"]').first().click();
    await expect(line(page)).toHaveText(/^Film/);
    const other = (await line(page).textContent())?.includes("Camera A") ? B : A;
    await camera(page, other).click();
    await expect(line(page), `${n}`).toHaveText(/Preview of/);
  }
  await expect(history(page)).toHaveCount(steps);
});

test("a camera is put where somebody looks from, and the film stays as it is", async ({
  page,
}, info) => {
  test.setTimeout(90_000);
  await open(page, "shoot");
  await goTo(page, "30", FIRST);
  const box = await big(page).boundingBox();
  if (!box) throw new Error("there is no picture");
  const [x, y] = [box.x + box.width / 3, box.y + box.height / 2];
  await page.mouse.move(x, y);
  await page.mouse.down({ button: "right" });
  await page.mouse.move(x + 90, y + 30, { steps: 4 });
  await page.mouse.up({ button: "right" });
  await expect(line(page)).toContainText("alone, not the film · looking around");
  await page.mouse.move(5, 5);
  let before = "";
  await expect(async () => {
    const [one, two] = [await seen(page), await seen(page)];
    expect(one).toBe(two);
    before = one;
  }).toPass();
  await press(page, "Place a camera here");
  await expect(line(page)).toContainText("Preview of Camera C · shot 1 is taken with Camera A");
  await expect(field(page, "Frame")).toHaveValue("30");
  await expect.poll(() => seen(page)).toBe(before);
  await page.screenshot({ path: info.outputPath("placed.png") });
  await expect(cameras(page).getByRole("listitem").nth(0)).toContainText("in the film");
});

test("in the plan a camera is put down and turned by what it sees", async ({ page }, info) => {
  test.setTimeout(90_000);
  await open(page, "shoot");
  await goTo(page, "30", FIRST);
  const plan = page.locator("canvas[data-what=above]");
  const box = await plan.boundingBox();
  const button = await page
    .getByRole("button", { name: "Place a camera here", exact: true })
    .boundingBox();
  if (!box || !button) throw new Error("there is no plan");
  const before = await howMany(history(page));
  for (const isMade of [false, true]) {
    await page.mouse.move(button.x + 9, button.y + 9);
    await page.mouse.down();
    await page.mouse.move(box.x + box.width / 2, box.y + box.height * 0.8, { steps: 5 });
    if (!isMade) await page.keyboard.press("Escape");
    await page.mouse.up();
    if (isMade) continue;
    await page.waitForTimeout(300);
    expect(await howMany(history(page))).toBe(before);
  }
  await expect(line(page)).toContainText("Preview of Camera C");
  await page.locator("[aria-selected]").filter({ hasText: "Camera C" }).click();
  await expect(field(page, "y")).toHaveValue("1.6");
  await expect(field(page, "turn x")).toHaveValue("0");
  const steps = await howMany(history(page));

  const id = await page.locator("[data-sees]").last().getAttribute("data-sees");
  const end = page.locator(`[data-turns="${id}"]`).first();
  const [is, at] = [await end.boundingBox(), page.locator(`[data-dot-of="${id}"]`)];
  const middle = await at.boundingBox();
  if (!is || !middle) throw new Error("it is not in the plan");
  const [cx, cy] = [middle.x + middle.width / 2, middle.y + middle.height / 2];
  const [dx, dy] = [is.x + is.width / 2 - cx, is.y + is.height / 2 - cy];
  await page.mouse.move(cx + dx, cy + dy);
  await page.mouse.down();
  // A quarter to the left, seen from above.
  await page.mouse.move(cx + (dx + dy) * 0.7, cy + (dy - dx) * 0.7, { steps: 4 });
  await page.mouse.move(cx + dy, cy - dx, { steps: 4 });
  await page.mouse.up();
  await expect
    .poll(async () => Math.abs(Number(await field(page, "turn y").inputValue()) - 90))
    .toBeLessThan(1);
  await expect(history(page)).toHaveCount(steps + 1);
  await page.screenshot({ path: info.outputPath("turned.png") });
  expect(
    JSON.parse(await call(page, "film.frames", { film: "fi_01kdvdna01e008000000000001" })).frames,
  ).toBe(96);
});
