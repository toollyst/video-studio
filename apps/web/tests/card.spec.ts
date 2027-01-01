import { cpSync, readFileSync } from "node:fs";
import { type Browser, type BrowserContext, expect, type Page, test } from "@playwright/test";
import { cardBack } from "./help/again.ts";
import { downloads, FIVE_SECONDS, made, on, SMALL, start, wears } from "./help/film.ts";
import { call } from "./help/kept.ts";
import { plainly } from "./help/looks.ts";
import { still } from "./help/still.ts";

const BRICKS = "tests/pictures/bricks-color.png";
const BOX = "en_01kdvdna05e008000000000005";
const LONG = !!process.env.KINO_LONG;

let errors: string[] = [];
test.beforeEach(({ page }) => {
  [errors, downloads.length] = [[], 0];
  page.on("pageerror", (error) => errors.push(error.message));
  page.on("download", (file) => downloads.push(file));
});
test.afterEach(() => expect(errors).toEqual([]));

const crash = async (browser: Browser) =>
  (await browser.newBrowserCDPSession()).send("Browser.crashGpuProcess");
const canvas = (page: Page) => page.locator("[data-panel=view] canvas");
const notice = (page: Page) => page.locator("[data-card=often]");
const engine = (page: Page) => page.workers().filter((one) => one.url().includes("/worker-"));

/** Opens the two shots. What is `before` runs in the worker before anything else does. */
async function open(page: Page, before: string, project = "tests/projects/two-shots") {
  await page.route("**/worker-*.js", async (route) => {
    const response = await route.fetch();
    await route.fulfill({ response, body: `${before};${await response.text()}` });
  });
  await page.goto("/");
  const choose = page.getByLabel("Open a project folder");
  await expect(choose).toBeEnabled();
  await choose.setInputFiles(project);
  await expect(page.locator("[data-shot]").first()).toBeVisible();
  await page.getByRole("slider", { name: "Time" }).fill("40");
}

/** There is no card for as long as `self.none` is set. */
const NONE = `
  const ask = navigator.gpu.requestAdapter.bind(navigator.gpu);
  navigator.gpu.requestAdapter = async (how) => (self.none ? null : ask(how));`;
/** Every card was there for more than a minute when `self.later` is called before it goes away. */
const LATER = `
  const now = performance.now.bind(performance);
  let ahead = 0;
  performance.now = () => now() + ahead;
  self.later = () => { ahead += 61_000; };`;
/** The next picture of the screen never comes any more once `self.deaf` is set. */
const DEAF = `
  const next = requestAnimationFrame.bind(self);
  self.requestAnimationFrame = (then) => (self.deaf ? 1 : next(then));`;
/** Knows how much memory the engine has. */
const MEMORY = `
  for (const way of ["instantiateStreaming", "instantiate"]) {
    const load = WebAssembly[way];
    WebAssembly[way] = async (...all) => {
      const made = await load(...all);
      self.memory ??= (made.instance ?? made).exports.memory;
      return made;
    };
  }`;

test(
  "the picture is there again within 5 seconds, time after time, and nothing is left of the cards before",
  {
    tag: "@alone",
  },
  async ({ page, browser, context }, info) => {
    test.setTimeout(180_000);
    await plainly(context);
    // With a picture on the box, which has to be read once more for every card.
    const project = info.outputPath("project");
    cpSync("tests/projects/two-shots", project, { recursive: true });
    wears(project, BOX, "bricks.png", readFileSync(BRICKS));
    // What reads it comes only when somebody saw that it is missing. Otherwise the picture could
    // be taken before anything says so.
    let go = () => {};
    const isSeen = new Promise<void>((done) => {
      go = done;
    });
    await page.route("**/media_bg*", async (route) => {
      await isSeen;
      await route.continue();
    });
    await open(page, MEMORY + LATER, project);
    await expect(page.getByText("Preparing 1 pictures…")).toBeVisible();
    go();
    await expect(page.getByText("Preparing")).toHaveCount(0);
    const before = await still(canvas(page));
    const same = () =>
      expect(async () =>
        expect((await canvas(page).screenshot()).equals(before)).toBe(true),
      ).toPass({
        timeout: 5000,
        intervals: [50],
      });
    await same();
    const [worker, ...others] = engine(page);
    expect(others).toEqual([]);
    await expect(notice(page)).toHaveCount(0);
    const memory = () =>
      worker?.evaluate(
        () => (self as never as { memory: WebAssembly.Memory }).memory.buffer.byteLength,
      );
    let [early, longest] = [0, 0];
    for (let n = 1; n <= (LONG ? 60 : 20); n++) {
      const from = performance.now();
      await worker?.evaluate(() => Reflect.get(self, "later")());
      await cardBack(page, () => crash(browser));
      await same();
      longest = Math.max(longest, performance.now() - from);
      if (n === 5) early = (await memory()) ?? 0;
    }
    expect(longest).toBeLessThan(5000);
    expect((await memory()) ?? Number.POSITIVE_INFINITY).toBeLessThanOrEqual(early * 1.05);
    expect(engine(page)).toEqual([worker]);
    // What is drawn when nothing else is to be done comes as well.
    await expect(page.locator("[data-shot] canvas")).toHaveCount(2, { timeout: 30_000 });
    await expect(page.locator("main")).toHaveAttribute("data-state", "ready");
  },
);

test("all that is done without a graphics card is done, and can be taken back", async ({
  page,
  browser,
}) => {
  test.setTimeout(120_000);
  await open(page, NONE);
  const [worker] = engine(page);
  const none = (is: boolean) =>
    worker?.evaluate((is) => void Object.assign(self, { none: is }), is);
  const box = page.locator('[aria-label="Entities"] [aria-pressed]').nth(1);
  await expect(box).toHaveText("Box (prop)");
  await none(true);
  await cardBack(
    page,
    async () => {
      await crash(browser);
      await expect(page.locator("[data-card=gone]")).toContainText("All you do is kept meanwhile");
      // It asks again and again, and says so when that takes a while.
      await expect(page.getByRole("alert")).toContainText("Trying again in");
      for (let n = 1; n <= 100; n++)
        expect(await call(page, "entity.rename", { entity: BOX, name: `Box ${n}` })).toContain(
          "Done",
        );
      await expect(box).toHaveText("Box 100 (prop)");
      // What needs a picture says why there is none.
      const seen = await call(page, "view.meter", {
        scene: "sc_01kdvdna02e008000000000002",
        t: 0,
        camera: "pl_01kdvdna0ce00800000000000c",
      });
      expect(seen).toContain("graphics card is gone");
      await none(false);
    },
    40_000,
  );
  await expect(page.locator("[data-card=gone]")).toHaveCount(0);
  await expect(box).toHaveText("Box 100 (prop)");
  const undo = page.getByRole("button", { name: "Undo", exact: true });
  for (let n = 99; n >= 0; n--) {
    await undo.click();
    if (n % 20 === 0) await expect(box).toHaveText(n ? `Box ${n} (prop)` : "Box (prop)");
  }
});

test("a card that goes away again and again is asked about once, and then less is drawn", async ({
  page,
  browser,
  context,
}) => {
  await plainly(context);
  await open(page, "");
  for (const n of [1, 2, 3]) {
    await expect(notice(page)).toHaveCount(0);
    await cardBack(page, () => crash(browser));
    if (n < 3) await expect(notice(page)).toHaveCount(0);
  }
  await expect(notice(page)).toBeVisible();
  await notice(page).getByRole("button", { name: "Leave it as it is" }).click();
  await expect(notice(page)).toHaveCount(0);
  // It is only asked about once more after three others. The last of them is the sixth in a
  // minute, and the page waits for eight seconds before it asks for another card.
  for (const n of [1, 2, 3]) {
    await cardBack(page, () => crash(browser), 40_000);
    await expect(notice(page)).toHaveCount(n === 3 ? 1 : 0);
  }
  await notice(page).getByRole("button", { name: "Draw less" }).click();
  await expect(notice(page)).toHaveCount(0);
  await expect(page.locator('[data-do="view.quality"] option:checked')).toHaveText(/fast/i);
});

test("whoever has the least already is told as well", async ({ page, browser, context }) => {
  await plainly(context);
  await open(page, "");
  await page.locator('[data-do="view.quality"]').first().selectOption({ label: "Fast" });
  for (const n of [1, 2, 3]) {
    await cardBack(page, () => crash(browser));
    await expect(notice(page)).toHaveCount(n === 3 ? 1 : 0);
  }
  await expect(notice(page)).toContainText("Nothing less can be chosen here");
  await expect(notice(page).getByRole("button", { name: "Draw less" })).toHaveCount(0);
  await notice(page).getByRole("button", { name: "Leave it as it is" }).click();
  await expect(notice(page)).toHaveCount(0);
});

test("a film that plays goes on with the next card", async ({ page, browser, context }) => {
  await goesOn(page, browser, context, false);
});

test("the small pictures are there as before", async ({ page, browser, context }) => {
  await plainly(context);
  await open(page, "");
  // One of a shot and one of a thing.
  const small = [page.locator("[data-shot] canvas"), page.locator("[data-panel=library] canvas")];
  const all = async () => {
    const pictures = [];
    for (const one of small) {
      await expect(one.first()).toHaveAttribute("data-drawn", /[1-9]/);
      pictures.push((await one.first().screenshot()).toString("base64"));
    }
    return pictures;
  };
  await expect(async () => expect(await all()).toEqual(await all())).toPass();
  const before = await all();
  await cardBack(page, () => crash(browser));
  await cardBack(page, () => crash(browser));
  await expect.poll(all).toEqual(before);
});

// Now and then Chrome never tells the worker of the next picture of the screen again.
test("a film goes on when the browser does not say when", async ({ page, browser, context }) => {
  await goesOn(page, browser, context, true);
});

async function goesOn(page: Page, browser: Browser, context: BrowserContext, deaf: boolean) {
  await plainly(context);
  await open(page, DEAF);
  const frame = async () => Number(await page.getByLabel("Frame", { exact: true }).inputValue());
  // It has four seconds, and time goes on while there is no card.
  await call(page, "play.loop", { on: true });
  await page.getByRole("button", { name: "Play", exact: true }).click();
  await cardBack(page, async () => {
    if (deaf) await engine(page)[0]?.evaluate(() => Object.assign(self, { deaf: true }));
    await crash(browser);
  });
  const seen = new Set<number>();
  await expect
    .poll(async () => seen.add(await frame()).size, { timeout: 10_000, intervals: [50] })
    .toBeGreaterThan(5);
  await page.getByRole("button", { name: "Stop", exact: true }).click();
  await expect(page.getByRole("alert")).toHaveCount(0);
}

test("a film that is made goes on after the card went away, and is the same", async ({
  page,
  browser,
}, info) => {
  test.setTimeout(180_000);
  await start(page, info, FIVE_SECONDS, undefined, "", SMALL);
  const { make, jobs, says } = on(page);
  const count = async () => Number.parseInt((await says.textContent()) ?? "", 10);
  const files: Buffer[] = [];
  for (const losses of [0, 2]) {
    await make.click();
    for (let n = 1; n <= losses; n++) {
      await expect.poll(count, { timeout: 60_000, intervals: [50] }).toBeGreaterThanOrEqual(n * 25);
      await cardBack(page, () => crash(browser));
      // The other one is that of before.
      await expect(jobs).toHaveCount(2);
    }
    files.push(readFileSync(await made(info, "Two shots.mp4", `film-${losses}.mp4`)));
    await expect(says).toHaveText("120 frames, 5.000 s, H.264");
    downloads.length = 0;
  }
  expect(files[1]?.equals(files[0] as Buffer)).toBe(true);
  await expect(page.locator("main")).toHaveAttribute("data-state", "ready");
});
